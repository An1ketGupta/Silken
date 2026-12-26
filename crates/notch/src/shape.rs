//! The black shape itself. It hangs from the top edge of the screen or floats just below it, and springs from one size to another.
use platform::comp::*;
use platform::gfx::Gfx;
use platform::{Interface, Result, h};
use shell_core::pixels::cover;
use std::cell::Cell;
use ui::glass::{around, rounded};
use ui::motion::{follow, jump, spring, v2};
use ui::Theme;

/// Width, height, corner radius and distance from the top edge, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form { pub w: f32, pub h: f32, pub r: f32, pub top: f32 }

/// How far the shape flares out where it meets the edge of the screen, at 100% scaling.
pub const EAR: f32 = 9.;
/// The shadow comes in between these heights. A closed notch lies flat.
const SHADOW: [f32; 2] = [56., 150.];
/// The width and height of a notch that was sent away. Below nothing, so it can swing without coming into sight.
pub const GONE: [f32; 2] = [124., -24.];
/// The flares and the outline have a size of their own, and fade out below this height.
const FADE: f32 = 5.;

pub struct Shape {
    /// Its corner is the middle of the top edge.
    pub root: ContainerVisual,
    /// As large as the shape, which cuts off what is on it.
    body: ContainerVisual,
    /// The size now as `w`, `h`, `r` and `top`.
    p: CompositionPropertySet,
    form: Cell<Option<Form>>,
    /// It has been animated, and may still be moving.
    moved: Cell<bool>,
}

impl Shape {
    pub fn new(g: &Gfx, t: &Theme, floating: bool, s: f32) -> Result<Self> {
        let c = &g.comp;
        let p = c.CreatePropertySet()?;
        for n in [h!("w"), h!("h"), h!("r"), h!("top")] { p.InsertScalar(n, 0.)? }
        let props: CompositionObject = p.cast()?;
        let o = [("p", &props)];
        let root = c.CreateContainerVisual()?;

        // The same amount on both sides of the middle, and on whole pixels.
        let body = c.CreateContainerVisual()?;
        follow(c, &body, "Offset", "Vector3(-Round(p.w / 2), Round(p.top), 0)", &o, &[])?;
        follow(c, &body, "Size", "Vector2(2 * Round(p.w / 2), Max(Round(p.h), 0))", &o, &[])?;
        let clip = rounded(c, &body.cast()?, 0.)?;
        // Corners can't be larger than the shape is at this moment.
        let most = if floating { "0.5" } else { "1" };
        let radius = format!("Max(Min(p.r, p.h * {most}), 0)");
        // Windows animates the two numbers of a radius, but not both at once.
        for corner in ["BottomLeft", "BottomRight", "TopLeft", "TopRight"].into_iter().take(if floating { 4 } else { 2 }) {
            for way in ["X", "Y"] { follow(c, &clip, &format!("{corner}Radius{way}"), &radius, &o, &[])? }
        }
        body.SetClip(&clip)?;
        let fill = c.CreateSpriteVisual()?;
        fill.SetRelativeSizeAdjustment(v2(1., 1.))?;
        fill.SetBrush(&g.solid(t.solid)?)?;
        body.Children()?.InsertAtTop(&fill)?;

        // Hanging, the picture of the shadow begins above the screen, so there is none along the edge.
        let (brush, m) = around(g, t, if t.contrast { CLOSED_ROUND } else { t.radius.panel } * s, s)?;
        let shadow = c.CreateSpriteVisual()?;
        shadow.SetBrush(&brush)?;
        let up = if floating { 0. } else { (2. * t.radius.panel * s).round() };
        follow(c, &shadow, "Offset", "Vector3(-Round(p.w / 2) - m, Round(p.top) - m - up, 0)", &o, &[("m", m), ("up", up)])?;
        follow(c, &shadow, "Size", "Vector2(2 * Round(p.w / 2) + 2 * m, Max(Round(p.h), 0) + 2 * m + up)", &o, &[("m", m), ("up", up)])?;
        // In high contrast this is the outline, which is always there.
        if !t.contrast { follow(c, &shadow, "Opacity", "Clamp((p.h - lo) / (hi - lo), 0, 1)", &o, &[("lo", SHADOW[0] * s), ("hi", SHADOW[1] * s)])? } else { follow(c, &shadow, "Opacity", "Clamp(p.h / lo, 0, 1)", &o, &[("lo", FADE * s)])? }

        let all = root.Children()?;
        all.InsertAtTop(&shadow)?;
        if !floating && !t.contrast {
            let n = (EAR * s).round().max(1.);
            for right in [false, true] {
                let ear = c.CreateSpriteVisual()?;
                ear.SetSize(v2(n, n))?;
                ear.SetBrush(&g.image(n as u32, &flare(n as u32, right, t.solid))?)?;
                follow(c, &ear, "Offset", if right { "Vector3(Round(p.w / 2), 0, 0)" } else { "Vector3(-Round(p.w / 2) - n, 0, 0)" }, &o, &[("n", n)])?;
                follow(c, &ear, "Opacity", "Clamp(p.h / lo, 0, 1)", &o, &[("lo", FADE * s)])?;
                all.InsertAtTop(&ear)?;
            }
        }
        all.InsertAtTop(&body)?;
        // The outline lies on the fill, and is empty inside.
        if t.contrast { all.Remove(&shadow)?; all.InsertAtTop(&shadow)? }
        Ok(Self { root, body, p, form: Cell::new(None), moved: Cell::new(false) })
    }

    /// Puts something on the shape that is `wide` pixels wide. It stays in the middle while the shape moves.
    pub fn hold(&self, g: &Gfx, v: &ContainerVisual, wide: f32) -> Result<()> {
        if v.Parent().is_err() { self.body.Children()?.InsertAtTop(v)? }
        follow(&g.comp, v, "Offset", "Vector3(Round(p.w / 2) - half, 0, 0)", &[("p", &self.p.cast()?)], &[("half", (wide / 2.).round())])
    }

    /// Changes from whatever it is now, or is there at once if it wasn't anywhere yet.
    pub fn go(&self, g: &Gfx, t: &Theme, f: Form) -> Result<()> {
        let was = self.form.replace(Some(f));
        if was == Some(f) { return Ok(()) }
        let animate = t.animate && was.is_some();
        let moved = self.moved.replace(self.moved.get() || animate);
        for (n, to) in [("w", f.w), ("h", f.h), ("r", f.r), ("top", f.top)] {
            if moved && !animate { jump(&g.comp, &self.p, n, to)? } else { spring(&g.comp, &self.p, n, to, t.springs.notch, animate)? }
        }
        Ok(())
    }
}

pub const CLOSED_ROUND: f32 = 13.;

/// The piece between the edge of the screen and the side of the notch, whose lower edge is a quarter of a circle.
fn flare(n: u32, right: bool, colour: [f32; 4]) -> Vec<u8> {
    let r = n as f32;
    (0..n * n).flat_map(|i| {
        let (x, y) = ((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
        let x = if right { r - x } else { x };
        // The circle's middle is the corner furthest from both.
        let a = cover(r - (x * x + (r - y) * (r - y)).sqrt());
        [colour[2], colour[1], colour[0], 1.].map(|c| (c * a * 255.).round() as u8)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_flare_joins_the_edge_and_the_side() {
        for right in [false, true] {
            let n = 12;
            let px = flare(n, right, [0., 0., 0., 1.]);
            let alpha = |x: u32, y: u32| px[((y * n + if right { n - 1 - x } else { x }) * 4 + 3) as usize];
            assert_eq!(alpha(n - 1, 0), 255, "full in the corner of the notch and the edge");
            assert_eq!(alpha(0, n - 1), 0, "empty in the opposite one");
            assert!((1..n).all(|i| alpha(i, 0) >= alpha(i - 1, 0) && alpha(n - 1, i) <= alpha(n - 1, i - 1)));
        }
    }
}
