//! How each thing on the notch looks.
use crate::content::{HANDLE, Ink, Item, Look, Part, THUMB, Thumb};
use platform::Result;
use platform::comp::CompositionSurfaceBrush;
use shell_core::pixels::shrink;
use std::sync::Arc;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba};
use ui::Theme;
use ui::paint::{AROUND, cover, faint, outline, slider, soft};
use ui::theme::{blend, contrast};

/// Corners of the switches.
pub const TILE: f32 = 14.;
/// And of the buttons for the pages.
const TAB: f32 = 11.;

/// A picture in the middle of an area, made smaller if it has to be. Without one, a sign.
fn thumb(c: &Canvas, t: &Theme, p: &Option<Arc<Thumb>>, [x, y, w, h]: [f32; 4], sign: &str, px: f32, s: f32) -> Result<()> {
    let Some(p) = p else { return c.text(sign, Font::Icon, px * s, [x, y, w, h], Align::Center, t.text2) };
    let (pw, ph) = (p.size.0 as f32, p.size.1 as f32);
    let by = (w / pw).min(h / ph).min(1.);
    let (nw, nh) = ((pw * by).round().max(1.), (ph * by).round().max(1.));
    let own;
    let pixels = if by == 1. { &p.pixels } else { own = shrink(&p.pixels, p.size, (nw as u32, nh as u32)); &own };
    c.photo(pixels, (nw as u32, nh as u32), [(x + (w - nw) / 2.).round(), (y + (h - nh) / 2.).round()], 5. * s)
}

pub fn item(g: &Gfx, t: &Theme, i: &Item, s: f32) -> Result<CompositionSurfaceBrush> {
    let [w, h] = [i.area[2], i.area[3]].map(|n| (n * s).round());
    g.draw(w, h, |c| paint(g, t, i, s, c))
}
fn colour(t: &Theme, i: Ink) -> Rgba { match i { Ink::Strong => t.text, Ink::Quiet => t.text2, Ink::Accent => t.accent, Ink::Alert => t.alert } }
/// A colour of a cover, made lighter until it stands out from the notch.
fn bright(t: &Theme, c: Option<[u8; 3]>) -> Rgba {
    let Some([r, g, b]) = c.filter(|_| !t.contrast).map(|c| c.map(|v| v as f32 / 255.)) else { return t.accent };
    (0..=20).map(|i| blend([1.; 4], i as f32 * 0.05, [r, g, b, 1.])).find(|c| contrast(*c, t.solid) >= 5.5).unwrap_or(t.text)
}

pub fn paint(g: &Gfx, t: &Theme, i: &Item, s: f32, c: &Canvas) -> Result<()> {
    let [w, h] = [i.area[2], i.area[3]].map(|n| (n * s).round());
    let all = [0., 0., w, h];
    let ink = |i2: Ink| if i.disabled { faint(colour(t, i2), 0.35) } else { colour(t, i2) };
    match &i.look {
        Look::Area => Ok(()),
        Look::Cover(p) => cover(c, t, p, all, if i.area[2] > 60. { 16. } else { 7. } * s, s),
        Look::Text { text, font, px, ink: i2, right } => c.text(text, *font, px * s, all, if *right { Align::Right } else { Align::Left }, ink(*i2)),
        Look::Lines(text) => c.paragraph(text, Font::Text, t.size.small * s, all, t.text2),
        Look::Wave { on, colour } => {
            if !on { return c.text("\u{F8AE}", Font::Icon, 13. * s, all, Align::Center, t.text2) }
            let (ink, wide, gap) = (bright(t, *colour), (2.5 * s).round().max(2.), (2. * s).round().max(1.));
            let from = ((w - 4. * wide - 3. * gap) / 2.).round();
            for (n, part) in [0.45, 0.95, 0.65, 0.3].into_iter().enumerate() { let tall = (h * part).round(); c.fill([from + n as f32 * (wide + gap), ((h - tall) / 2.).round(), wide, tall], wide / 2., ink)? }
            Ok(())
        }
        Look::Icon(what, px, i2) => c.text(what, Font::Icon, px * s, all, Align::Center, ink(*i2)),
        Look::Round(what) => { c.fill(all, h / 2., t.text)?; c.text(what, Font::Icon, 17. * s, all, Align::Center, t.solid) }
        Look::Tile { icon, name, on } => {
            if *on { c.fill(all, TILE * s, if i.disabled { faint(t.accent, 0.4) } else { t.accent })? } else { soft(c, t, all, TILE * s, t.card, s)? }
            let ink = if *on { t.on_accent } else { ink(Ink::Strong) };
            let mid = h / 2.;
            c.text(icon, Font::Icon, 15. * s, [0., mid - 19. * s, w, 20. * s], Align::Center, ink)?;
            c.text(name, Font::Text, 11. * s, [2. * s, mid + 2. * s, w - 4. * s, 15. * s], Align::Center, ink)
        }
        Look::Battery { percent, plugged_in, ink: i2 } => {
            // The battery is at the right end where it is news, and next to its number elsewhere.
            let (long, tall) = ((25. * s).round(), (12. * s).round());
            let number = format!("{percent}%");
            let px = t.size.body * s;
            let wide = g.text_width(&number, Font::Bold, px) + 1.;
            let from = if i.part == Part::Battery { 8. * s } else { w - wide - long - 10. * s };
            c.text(&number, Font::Bold, px, [from, 0., wide, h], Align::Left, t.text)?;
            let (x, y) = ((from + wide + 7. * s).round(), ((h - tall) / 2.).round());
            let line = (1.2 * s).round().max(1.);
            outline(c, [x, y, long, tall], 4. * s, line, t.text2)?;
            c.fill([x + long + 1. * s, y + tall * 0.32, 1.8 * s, tall * 0.36], 0.9 * s, t.text2)?;
            let gap = line + (1.2 * s).round().max(1.);
            let inner = long - 2. * gap;
            c.fill([x + gap, y + gap, (inner * *percent as f32 / 100.).max(2. * s), tall - 2. * gap], 2. * s, colour(t, *i2))?;
            // Where it is news, a larger bolt says so already.
            if *plugged_in && i.part == Part::Battery { c.text("\u{E945}", Font::Icon, 12. * s, [x + long + 5. * s, 0., 14. * s, h], Align::Center, t.accent)? }
            Ok(())
        }
        Look::Progress { part, past, left, handle } => {
            let inner = w - 2. * HANDLE * s;
            slider(c, t, [HANDLE * s, 0., inner, 20. * s], *part, (5., if *handle { 11. } else { 5. }), t.text, s)?;
            let row = [HANDLE * s, 21. * s, inner, 16. * s];
            c.text(past, Font::Text, 11. * s, row, Align::Left, t.text2)?;
            c.text(left, Font::Text, 11. * s, row, Align::Right, t.text2)
        }
        Look::Line => c.fill(all, 0., t.line),
        Look::Tab { icon, on } => {
            if *on { if t.contrast { c.fill(all, TAB * s, t.pick)? } else { c.fill(all, TAB * s, blend(t.text, 0.16, t.solid))? } }
            c.text(icon, Font::Icon, 16. * s, all, Align::Center, if !on { t.text2 } else if t.contrast { t.on_pick } else { t.text })
        }
        Look::File { thumb: p, name } => {
            thumb(c, t, p, [(w - THUMB * s) / 2., 8. * s, THUMB * s, THUMB * s], "\u{E8A5}", 30., s)?;
            c.text(name, Font::Text, 11. * s, [1. * s, h - 26. * s, w - 2. * s, 18. * s], Align::Center, t.text)
        }
        Look::Small(p) => thumb(c, t, p, all, "\u{E722}", 15., s),
        Look::Chip(what) => { soft(c, t, all, h / 2., t.card, s)?; c.text(what, Font::Text, 12. * s, all, Align::Center, t.text) }
        Look::Drop { over, title, more } => {
            soft(c, t, all, TILE * s, t.card, s)?;
            if *over { outline(c, all, TILE * s, 2. * s, t.accent)? }
            let mid = h / 2.;
            c.text("\u{E896}", Font::Icon, 22. * s, [0., mid - 46. * s, w, 28. * s], Align::Center, if *over { t.accent } else { t.text2 })?;
            c.text(title, Font::Title, 16. * s, [0., mid - 12. * s, w, 24. * s], Align::Center, t.text)?;
            c.text(more, Font::Text, 12. * s, [8. * s, mid + 14. * s, w - 16. * s, 20. * s], Align::Center, t.text2)
        }
        Look::Count(n) => {
            c.text("\u{E8B7}", Font::Icon, 14. * s, [0., 0., w / 2. - 3. * s, h], Align::Right, t.text2)?;
            c.text(&n.to_string(), Font::Bold, t.size.body * s, [w / 2. + 4. * s, 0., w / 2. - 4. * s, h], Align::Left, t.text)
        }
    }
}

/// Where the highlight goes and how round it is, in pixels. A ring for the keyboard lies around a filled button,
/// because on one it couldn't be told from it, and clear of the times below the slider.
pub fn glow(i: &Item, keyboard: bool, s: f32) -> ([f32; 4], f32) {
    let out = if keyboard && matches!(i.look, Look::Round(_) | Look::Tile { .. } | Look::Progress { .. } | Look::Tab { .. }) { AROUND } else { 0. };
    let [x, y, w, h] = i.area;
    let area = [x - out, y - out, w + 2. * out, h + 2. * out].map(|n| (n * s).round());
    (area, match i.look { Look::Tile { .. } | Look::Progress { .. } | Look::File { .. } => (TILE + out) * s, Look::Tab { .. } => (TAB + out) * s, _ => area[2].min(area[3]) / 2. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Facts, Page, Thumbs, Waiting, closed, news, tests::laptop};
    use crate::shape::{CLOSED_ROUND, EAR};
    use platform::status::{Cover, Status};
    use platform::theme::System;
    use shell_core::notch::News;
    use shell_core::settings::Settings;
    use std::sync::Arc;

    /// Draws the notch in all its forms into `target/pictures`, without a window: cargo test -p notch pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures() {
        let _session = platform::window::start().unwrap().expect("another copy is running");
        let (g, s) = (Gfx::new().unwrap(), 1.5);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let n = 352;
        let art: Vec<u8> = (0..n * n).flat_map(|i| { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); let sun = (((x - 0.55).powi(2) + (y - 0.42).powi(2)).sqrt() < 0.2) as u8 as f32; let sea = (y > 0.62) as u8 as f32; [40. + 60. * sea, 70. + 110. * sun * (1. - sea), 214. + 40. * sun - 90. * sea, 255.].map(|v: f32| v as u8) }).collect();
        let mut st = laptop();
        st.media.as_mut().unwrap().cover = Some(Arc::new(Cover { size: n, pixels: art }));
        let quiet = Status { media: None, ..st.clone() };
        let paused = { let mut p = st.clone(); p.media.as_mut().unwrap().playing = false; p };
        let plugged = { let mut p = st.clone(); p.battery = Some(platform::status::Battery { percent: 100, plugged_in: true }); p };
        let page = |st| Facts { status: st, held: None, now: 0, dark: true }.home();
        // A wide and a high picture.
        let made = |w: u32, h: u32| Arc::new(Thumb { size: (w, h), pixels: (0..w * h).flat_map(|i| { let y = (i / w * 255 / h) as u8; [200 - y / 2, 90 + y / 3, 60 + y / 2, 255] }).collect() });
        let (wide, high) = (made(99, 56), made(70, 99));
        let files = |n: usize, over| {
            let (mut shelf, mut thumbs) = (shell_core::shelf::Shelf::default(), Thumbs::new());
            let names = ["Screenshot 2026-12-26 101500.png", "Invoice March.pdf", "Holiday.jpg", "notes.txt"];
            shelf.add(&(0..n).map(|i| format!(r"C:\a\{i}\{}", names[i % 4])).collect::<Vec<_>>());
            for (i, p) in shelf.paths().into_iter().enumerate() { if i % 4 != 3 { thumbs.insert(p, if i % 4 == 0 { wide.clone() } else { high.clone() }); } }
            Waiting { shelf: &shelf, thumbs: &thumbs, first: 0, over, shots: true }.page()
        };
        let pages: Vec<(&str, Page)> = vec![
            ("idle", closed(&g, 13., &quiet, 0, 900., false)), ("playing", closed(&g, 13., &st, 0, 900., false)), ("paused", closed(&g, 13., &paused, 0, 180., false)),
            ("charging", news(&g, 13., &News::Charging(64), None)), ("low", news(&g, 13., &News::Low(20), None)), ("headphones", news(&g, 13., &News::Headphones("WH-1000XM5".into()), None)),
            ("home", page(&st)), ("home-plugged", page(&plugged)), ("home-quiet", page(&quiet)), ("home-keys", page(&st)),
            ("idle-files", closed(&g, 13., &quiet, 3, 900., false)), ("shot", news(&g, 13., &News::Shot, Some(wide.clone()))),
            ("files-none", files(0, false)), ("files-over", files(3, true)), ("files", files(4, false)), ("files-many", files(12, false)), ("files-keys", files(4, false)),
        ];
        let sys = System { dark: true, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None };
        for (mode, sys) in [("", sys.clone()), ("-contrast", System { contrast: Some([[0; 3], [255; 3], [26, 235, 255], [0; 3]]), ..sys })] {
            let t = Theme::black(&sys, &Settings::default());
            for (name, (items, w, h)) in &pages {
                let (edge, foot) = (40. * s, 30. * s);
                let (w, h) = (w * s, h * s);
                let (pw, ph) = ((w + 2. * edge) as u32, (h + foot) as u32);
                let px = g.pixels(pw, ph, |c| {
                    c.fill([0., 0., pw as f32, ph as f32], 0., [0.45, 0.6, 0.66, 1.])?;
                    let r = if h > 100. * s && !t.contrast { t.radius.panel } else { CLOSED_ROUND } * s;
                    // The flares are drawn as a band with round cut-outs.
                    let e = EAR * s;
                    if !t.contrast { c.fill([edge - e, 0., w + 2. * e, e], 0., t.solid)?; for x in [edge - 2. * e, edge + w] { c.fill([x, 0., 2. * e, 2. * e], e, [0.45, 0.6, 0.66, 1.])? } }
                    c.fill([edge, -r, w, h + r], r, t.solid)?;
                    if t.contrast { outline(c, [edge, -r, w, h + r], r, 1., t.edge)? }
                    for i in items { c.at([(edge + i.area[0] * s).round(), (i.area[1] * s).round()], |c| paint(&g, &t, i, s, c))? }
                    // The keyboard is only ever on one of them.
                    for i in items.iter().filter(|i| name.ends_with("-keys") && i.active()) { let ([x, y, w, h], r) = glow(i, true, s); ui::paint::ring(c, &t, [edge + x, y, w, h], r, s)? }
                    Ok(())
                }).unwrap();
                let mut f = b"BM".to_vec();
                for v in [54 + px.len() as u32, 0, 54, 40, pw, (ph as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
                f.extend(px);
                std::fs::write(dir.join(format!("Notch-{name}{mode}.bmp")), f).unwrap();
            }
        }
    }
}
