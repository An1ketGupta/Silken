//! Backgrounds that all pieces share.
use crate::Theme;
use platform::Result;
use platform::gfx::{Align, Canvas, Font, Rgba};
use platform::status::Cover;
use std::sync::Arc;

pub fn faint(c: Rgba, by: f32) -> Rgba { [c[0], c[1], c[2], c[3] * by] }

/// A thin track with a round handle.
pub fn slider(c: &Canvas, t: &Theme, [x, y, w, h]: [f32; 4], part: f32, (thick, d): (f32, f32), ink: Rgba, s: f32) -> Result<()> {
    let (thick, d, mid) = ((thick * s).round(), d * s, y + h / 2.);
    let top = (mid - thick / 2.).round();
    let at = x + w * part.clamp(0., 1.);
    soft(c, t, [x, top, w, thick], thick / 2., t.fill, s)?;
    if at > x { c.fill([x, top, at - x, thick], thick / 2., ink)? }
    c.fill([at - d / 2., top + thick / 2. - d / 2., d, d], d / 2., ink)
}
/// The picture of what is playing, or a note without one.
pub fn cover(c: &Canvas, t: &Theme, p: &Option<Arc<Cover>>, [x, y, w, h]: [f32; 4], r: f32, s: f32) -> Result<()> {
    match p {
        Some(p) => c.picture(&p.pixels, p.size, [x, y, w, h], r),
        None => { soft(c, t, [x, y, w, h], r, t.fill, s)?; c.text("\u{E8D6}", Font::Icon, w * 0.36, [x, y, w, h], Align::Center, t.text2) }
    }
}

/// An area in a quiet colour. High contrast has no quiet colours, so it gets an outline.
pub fn soft(c: &Canvas, t: &Theme, area: [f32; 4], radius: f32, colour: Rgba, s: f32) -> Result<()> {
    if t.contrast { outline(c, area, radius, s, t.edge) } else { c.fill(area, radius, colour) }
}
/// A line just inside an area.
pub fn outline(c: &Canvas, [x, y, w, h]: [f32; 4], radius: f32, wide: f32, colour: Rgba) -> Result<()> {
    c.stroke([x + wide / 2., y + wide / 2., w - wide, h - wide], radius - wide / 2., wide, colour)
}
/// Something under the pointer, or being pressed.
pub fn lit(c: &Canvas, t: &Theme, area: [f32; 4], radius: f32, pressed: bool, s: f32) -> Result<()> {
    if t.contrast { outline(c, area, radius, if pressed { 3. } else { 2. } * s, t.accent) } else { c.fill(area, radius, if pressed { t.press } else { t.fill }) }
}
/// How far outside a button filled with the colour of the text its ring lies.
pub const AROUND: f32 = 4.;
/// Where the keyboard is.
pub fn ring(c: &Canvas, t: &Theme, area: [f32; 4], radius: f32, s: f32) -> Result<()> { outline(c, area, radius, 2. * s, t.text) }

/// The selected row: a soft accent colour and a small marker at its left. The text on it is `on_pick`.
pub fn picked(c: &Canvas, t: &Theme, area: [f32; 4], pressed: bool, s: f32) -> Result<()> {
    let ([x, y, _, h], r) = (area, t.radius.small * s);
    if t.contrast { return c.fill(area, r, t.pick) }
    c.fill(area, r, [t.pick[0], t.pick[1], t.pick[2], t.pick[3] * if pressed { 1.5 } else { 1. }])?;
    let high = (h * 0.5).round();
    c.fill([x, y + (h - high) / 2., 3. * s, high], 1.5 * s, t.accent)
}
