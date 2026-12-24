use crate::motion::{follow, v2, v3};
use crate::theme::Theme;
use platform::comp::*;
use platform::gfx::Gfx;
use platform::{Interface, Result};

/// A rounded panel: blurred backdrop, tint, thin border and soft shadow.
/// Its parts follow the size of `root`, which may itself be animated.
pub struct Glass { pub root: ContainerVisual }

impl Glass {
    pub fn new(g: &Gfx, t: &Theme, radius: f32, scale: f32) -> Result<Self> {
        let c = &g.comp;
        let root = c.CreateContainerVisual()?;
        let me: CompositionObject = root.cast()?;

        // Shadow and border: one small stretched surface, transparent in the middle.
        let m = 20. * scale;
        let side = (m + radius).ceil() * 2. + 4.;
        let img = g.draw(side, side, |d| {
            let inner = side - 2. * m;
            for i in 0..m as i32 {
                let (o, f) = (i as f32 + 0.5, 1. - i as f32 / m);
                d.stroke([m - o, m - o, inner + 2. * o, inner + 2. * o], radius + o, 1.2, [0., 0.05, 0.08, t.shadow * f * f * 0.6])?;
            }
            d.stroke([m + 0.5, m + 0.5, inner - 1., inner - 1.], radius - 0.5, 1., t.edge)
        })?;
        img.SetStretch(CompositionStretch::Fill)?;
        let nine = c.CreateNineGridBrush()?;
        nine.SetSource(&img)?;
        nine.SetInsets((m + radius).ceil())?;
        nine.SetIsCenterHollow(true)?;
        let frame = c.CreateSpriteVisual()?;
        frame.SetBrush(&nine)?;
        frame.SetOffset(v3(-m, -m))?;
        follow(c, &frame, "Size", "Vector2(v.Size.X + 2 * m, v.Size.Y + 2 * m)", &[("v", &me)], &[("m", m)])?;

        let body = c.CreateContainerVisual()?;
        body.SetRelativeSizeAdjustment(v2(1., 1.))?;
        let clip = c.CreateRectangleClip()?;
        let r = v2(radius, radius);
        clip.SetTopLeftRadius(r)?;
        clip.SetTopRightRadius(r)?;
        clip.SetBottomLeftRadius(r)?;
        clip.SetBottomRightRadius(r)?;
        follow(c, &clip, "Right", "v.Size.X", &[("v", &me)], &[])?;
        follow(c, &clip, "Bottom", "v.Size.Y", &[("v", &me)], &[])?;
        body.SetClip(&clip)?;
        fill(g, t, &body)?;
        root.Children()?.InsertAtTop(&body)?;
        root.Children()?.InsertAtTop(&frame)?;
        Ok(Self { root })
    }
    pub fn place(&self, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        self.root.SetOffset(v3(x, y))?;
        self.root.SetSize(v2(w, h))
    }
}

/// Covers everything behind: blurred and tinted, or in one colour when transparency is off.
pub fn backdrop(g: &Gfx, t: &Theme) -> Result<ContainerVisual> {
    let v = g.comp.CreateContainerVisual()?;
    v.SetRelativeSizeAdjustment(v2(1., 1.))?;
    fill(g, t, &v)?;
    Ok(v)
}

fn fill(g: &Gfx, t: &Theme, on: &ContainerVisual) -> Result<()> {
    let layer = |brush: &CompositionBrush| -> Result<()> {
        let s = g.comp.CreateSpriteVisual()?;
        s.SetRelativeSizeAdjustment(v2(1., 1.))?;
        s.SetBrush(brush)?;
        on.Children()?.InsertAtTop(&s)
    };
    if !t.glass { return layer(&g.solid(t.solid)?.cast()?) }
    layer(&g.comp.CreateHostBackdropBrush()?.cast()?)?;
    layer(&g.solid(t.tint)?.cast()?)
}
