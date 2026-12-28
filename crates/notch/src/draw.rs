//! How each thing on the notch looks.
use crate::content::{ASKED_ROOM, ASKED_TEXT, FIELD, HANDLE, Ink, Item, Look, MINUTE, NOTE_ROOM, THUMB, Thumb, letters, wide};
use platform::{Interface, Result};
use platform::comp::CompositionBrush;
use shell_core::clips::{Kind, colour as parse};
use shell_core::edit::Line;
use shell_core::note::Kind as RowKind;
use shell_core::pixels::shrink;
use shell_core::timer::MOST as LONGEST;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba};
use ui::Theme;
use ui::paint::{AROUND, cover, faint, outline, slider, soft};
use ui::player::{self, toned};
use ui::theme::{blend, contrast};

/// Corners of the cards.
pub const TILE: f32 = 16.;

/// The theme as the notch has it: nearly black in dark mode, with tiles that are a little lighter than what they lie on.
pub fn own(t: &Theme) -> Theme {
    if t.contrast { return t.clone() }
    let solid = if t.dark { blend([0., 0., 0., 1.], 0.72, t.solid) } else { t.solid };
    let mut own = Theme { solid, card: blend(t.text, if t.dark { 0.085 } else { 0.05 }, solid), ..t.clone() };
    // What is quiet still has to be readable on a tile.
    own.text2 = stands_out(own.text2, own.card, own.text);
    own.accent = stands_out(own.accent, own.card, own.text);
    own.alert = stands_out(own.alert, own.card, own.text);
    own
}
/// A colour, moved towards another one until it can be read on `on`.
fn stands_out(c: Rgba, on: Rgba, to: Rgba) -> Rgba { (0..=20).map(|i| blend(to, i as f32 * 0.05, c)).find(|c| contrast(*c, on) >= 4.5).unwrap_or(to) }

/// A picture in the middle of an area, made smaller if it has to be.
fn fitted(c: &Canvas, pixels: &[u8], size: (u32, u32), [x, y, w, h]: [f32; 4], r: f32) -> Result<()> {
    let (pw, ph) = (size.0 as f32, size.1 as f32);
    let by = (w / pw).min(h / ph).min(1.);
    let (nw, nh) = ((pw * by).round().max(1.), (ph * by).round().max(1.));
    let own;
    let pixels = if by == 1. { pixels } else { own = shrink(pixels, size, (nw as u32, nh as u32)); &own };
    c.photo(pixels, (nw as u32, nh as u32), [(x + (w - nw) / 2.).round(), (y + (h - nh) / 2.).round()], r)
}
/// The same for a file. Without one, a sign.
fn thumb(c: &Canvas, t: &Theme, p: &Option<std::sync::Arc<Thumb>>, area: [f32; 4], sign: &str, px: f32, s: f32) -> Result<()> {
    match p { Some(p) => fitted(c, &p.pixels, p.size, area, 5. * s), None => c.text(sign, Font::Icon, px * s, area, Align::Center, t.text2) }
}

/// How far long text in a field of this width moves to the left, so its cursor can be seen, in pixels.
pub fn shift(g: &Gfx, t: &Theme, l: &Line, wide: f32, s: f32) -> f32 { (g.text_at(l.text(), Font::Text, t.size.body * s, l.cursor()) - (wide - FIELD[0] - FIELD[1] - 3.) * s).max(0.) }

pub fn item(g: &Gfx, t: &Theme, i: &Item, s: f32) -> Result<CompositionBrush> {
    let own = toned(t, i.tone);
    let t = own.as_ref().unwrap_or(t);
    // One colour needs no picture of its own.
    if i.look == Look::Player(player::Look::Paper) { return g.solid(if own.is_some() { t.solid } else { [0.; 4] })?.cast() }
    let [w, h] = [i.area[2], i.area[3]].map(|n| (n * s).round());
    g.draw(w, h, |c| paint(g, t, i, s, c))?.cast()
}
fn colour(t: &Theme, i: Ink) -> Rgba {
    let own = |dark: [f32; 3], light: [f32; 3]| if t.contrast { t.accent } else { let [r, g, b] = if t.dark { dark } else { light }; [r, g, b, 1.] };
    match i {
        Ink::Strong => t.text, Ink::Quiet => t.text2, Ink::Accent => t.accent, Ink::Alert => t.alert,
        Ink::Warm => own([1., 0.624, 0.04], [0.62, 0.265, 0.01]), Ink::Good => own([0.19, 0.82, 0.345], [0.05, 0.43, 0.19]), Ink::Bad => own([1., 0.45, 0.42], [0.72, 0.08, 0.08]),
    }
}
/// A colour of a cover, made lighter or darker until it stands out from the notch.
fn bright(t: &Theme, c: Option<[u8; 3]>) -> Rgba {
    let Some([r, g, b]) = c.filter(|_| !t.contrast).map(|c| c.map(|v| v as f32 / 255.)) else { return t.accent };
    stands_out([r, g, b, 1.], t.solid, if t.dark { [1.; 4] } else { [0., 0., 0., 1.] })
}
/// What things lie on.
fn card(c: &Canvas, t: &Theme, all: [f32; 4], r: f32, s: f32) -> Result<()> { soft(c, t, all, r, t.card, s) }
/// A round sign in front of a row.
fn badge(c: &Canvas, t: &Theme, icon: &str, [x, y, d]: [f32; 3], tone: Rgba, s: f32) -> Result<()> {
    // In high contrast, a tint would be a colour nobody chose.
    if t.contrast { outline(c, [x, y, d, d], d / 2., s.round().max(1.), t.edge)? } else { c.fill([x, y, d, d], d / 2., blend(tone, 0.16, t.card))? }
    c.text(icon, Font::Icon, d * 0.48, [x, y, d, d], Align::Center, tone)
}
/// A box to tick, `d` pixels large.
fn tick(c: &Canvas, t: &Theme, on: bool, [x, y, d]: [f32; 3], r: f32, s: f32) -> Result<()> {
    if !on { return outline(c, [x, y, d, d], r, (1.4 * s).round().max(1.), t.text2) }
    c.fill([x, y, d, d], r, t.accent)?;
    c.text("\u{E73E}", Font::Icon, d * 0.62, [x, y, d, d], Align::Center, t.on_accent)
}

/// `t` already has the colours of the item.
pub fn paint(g: &Gfx, t: &Theme, i: &Item, s: f32, c: &Canvas) -> Result<()> {
    let [w, h] = [i.area[2], i.area[3]].map(|n| (n * s).round());
    let all = [0., 0., w, h];
    let ink = |i2: Ink| if i.disabled { faint(colour(t, i2), 0.35) } else { colour(t, i2) };
    let chosen = |on: bool| if !on { ink(Ink::Strong) } else if t.contrast { t.on_pick } else { t.on_accent };
    match &i.look {
        Look::Area => Ok(()),
        Look::Rail => { c.fill(all, h / 2., t.solid)?; if t.contrast { outline(c, all, h / 2., s.round().max(1.), t.edge) } else { Ok(()) } }
        Look::Tile => card(c, t, all, TILE * s, s),
        Look::Cover(p) => cover(c, t, p, all, if i.area[2] > 60. { 16. } else { 7. } * s, s),
        Look::Text { text, font, px, ink: i2, right } => c.text(text, *font, px * s, all, if *right { Align::Right } else { Align::Left }, ink(*i2)),
        Look::Lines(text) => c.paragraph(text, Font::Text, 12.5 * s, all, t.text2),
        Look::Wave { on, colour } => {
            if !on { return c.text("\u{F8AE}", Font::Icon, 13. * s, all, Align::Center, t.text2) }
            let (ink, wide, gap) = (bright(t, *colour), (2.5 * s).round().max(2.), (2. * s).round().max(1.));
            let from = ((w - 4. * wide - 3. * gap) / 2.).round();
            for (n, part) in [0.45, 0.95, 0.65, 0.3].into_iter().enumerate() { let tall = (h * part).round(); c.fill([from + n as f32 * (wide + gap), ((h - tall) / 2.).round(), wide, tall], wide / 2., ink)? }
            Ok(())
        }
        Look::Icon(what, px, i2) => c.text(what, Font::Icon, px * s, all, Align::Center, ink(*i2)),
        Look::Letter(what, i2) => c.text(what, Font::Title, 16. * s, all, Align::Center, ink(*i2)),
        Look::Round(what) => { c.fill(all, h / 2., t.text)?; c.text(what, Font::Icon, h * 0.4, all, Align::Center, t.solid) }
        Look::Player(look) => player::paint(g, t, look, i.disabled, (w, h), s, c),
        Look::Battery { percent, ink: i2 } => {
            let (long, tall) = ((25. * s).round(), (12. * s).round());
            let number = format!("{percent}%");
            let px = t.size.body * s;
            let wide = g.text_width(&number, Font::Bold, px) + 1.;
            let from = w - wide - long - 10. * s;
            c.text(&number, Font::Bold, px, [from, 0., wide, h], Align::Left, t.text)?;
            let (x, y) = ((from + wide + 7. * s).round(), ((h - tall) / 2.).round());
            let line = (1.2 * s).round().max(1.);
            outline(c, [x, y, long, tall], 4. * s, line, t.text2)?;
            c.fill([x + long + 1. * s, y + tall * 0.32, 1.8 * s, tall * 0.36], 0.9 * s, t.text2)?;
            let gap = line + (1.2 * s).round().max(1.);
            let inner = long - 2. * gap;
            c.fill([x + gap, y + gap, (inner * *percent as f32 / 100.).max(2. * s), tall - 2. * gap], 2. * s, colour(t, *i2))
        }
        Look::Progress { part, of } => {
            let inner = w - 2. * HANDLE * s;
            slider(c, t, [HANDLE * s, 0., inner, 20. * s], *part, (6., 6.), colour(t, Ink::Warm), s)?;
            c.text(of, Font::Text, 11. * s, [HANDLE * s, 21. * s, inner, 16. * s], Align::Right, t.text2)
        }
        Look::Bar { part, ink: i2 } => {
            c.fill(all, h / 2., blend(t.text, 0.18, t.solid))?;
            let long = (w * part.clamp(0., 1.)).round();
            if long < 1. { Ok(()) } else { c.fill([0., 0., long.max(h), h], h / 2., colour(t, *i2)) }
        }
        Look::Ruler(at) => {
            let (mid, warm, top) = (w / 2., colour(t, Ink::Warm), 8. * s);
            let far = (w / 2. / (MINUTE * s)) as i64 + 1;
            for n in (at - far).max(0)..=(at + far).min(LONGEST) {
                let x = mid + (n - at) as f32 * MINUTE * s;
                // The ends fade, so the ruler seems to go on.
                let near = (1. - ((x - mid).abs() / (w / 2.)).powi(3)).clamp(0., 1.);
                let (tall, line) = if n % 5 == 0 { (20. * s, 1.6 * s) } else { (11. * s, 1.2 * s) };
                if n != *at { c.fill([(x - line / 2.).round(), top, line.round().max(1.), tall], 0., faint(if n % 5 == 0 { t.text } else { t.text2 }, near * 0.85))? }
                // The number in the middle would lie under the marker's own.
                if n % 5 == 0 { c.text(&n.to_string(), if n == *at { Font::Bold } else { Font::Text }, 11. * s, [x - 20. * s, top + 23. * s, 40. * s, 16. * s], Align::Center, if n == *at { t.text } else { faint(t.text2, near) })? }
            }
            c.fill([(mid - 1.5 * s).round(), 2. * s, (3. * s).round(), 28. * s], 1.5 * s, warm)
        }
        Look::Tab { icon, name, count } => {
            let one = (34. * s).round();
            let on = name.is_some();
            if on { c.fill(all, h / 2., if t.contrast { t.pick } else { blend(t.text, 0.15, t.solid) })? }
            let tone = if !on { t.text2 } else if t.contrast { t.on_pick } else { t.text };
            c.text(icon, Font::Icon, 15. * s, [if on { 3. * s } else { 0. }, 0., one, h], Align::Center, tone)?;
            if let Some(name) = name { c.text(name, Font::Bold, 12. * s, [one + 1. * s, 0., w - one, h], Align::Left, tone)? }
            if *count == 0 { return Ok(()) }
            // Beside the sign, and on the open one at the end.
            let (says, d) = (if *count > 99 { "99".to_string() } else { count.to_string() }, (13. * s).round());
            let long = (g.text_width(&says, Font::Bold, 9. * s) + 6. * s).max(d).round();
            let x = if on { w - long - 7. * s } else { (one - 2. * s - long).min(one / 2. + 3. * s) };
            let y = if on { (h - d) / 2. } else { 1. * s };
            c.fill([x, y, long, d], d / 2., t.accent)?;
            c.text(&says, Font::Bold, 9. * s, [x, y, long, d], Align::Center, t.on_accent)
        }
        Look::Playing { cover: p, title, artist } => {
            let d = (44. * s).round();
            let (x, left) = ((12. * s).round(), 12. * s + d + 11. * s);
            cover(c, t, p, [x, x, d, d], 9. * s, s)?;
            let (top, tall) = if artist.is_empty() { (x + (d - 20. * s) / 2., 0.) } else { (x + 3. * s, 18. * s) };
            c.text(title, Font::Bold, 13.5 * s, [left, top, w - left - 12. * s, 20. * s], Align::Left, t.text)?;
            c.text(artist, Font::Text, 12. * s, [left, top + 20. * s, w - left - 12. * s, tall], Align::Left, t.text2)
        }
        Look::Month { names, weeks, today, dots } => {
            let (one, head) = (w / 7., 16. * s);
            let row = ((h - head) / 6.).min(18. * s);
            for (n, name) in names.iter().enumerate() { c.text(name, Font::Text, 10. * s, [n as f32 * one, 0., one, head], Align::Center, t.text2)? }
            for (n, day) in weeks.iter().enumerate().filter_map(|(n, d)| d.map(|d| (n, d))) {
                let a = [(n % 7) as f32 * one, head + (n / 7) as f32 * row, one, row];
                let now = *today == Some(day);
                if now { let long = 24. * s; c.fill([a[0] + (one - long) / 2., a[1] + 0.5 * s, long, row - s], (row - s) / 2., t.accent)? }
                c.text(&day.to_string(), if now { Font::Bold } else { Font::Text }, 11. * s, a, Align::Center, if now { t.on_accent } else { t.text })?;
                // Beside the number, as there is no room below it.
                if dots.contains(&day) { let d = (4. * s).round(); c.fill([(a[0] + one / 2. + if now { 15. } else { 10. } * s).round(), (a[1] + (row - d) / 2.).round(), d, d], d / 2., t.accent)? }
            }
            Ok(())
        }
        Look::File { thumb: p, name, picked } => {
            card(c, t, all, TILE * s, s)?;
            if *picked == Some(true) { outline(c, all, TILE * s, 2. * s, t.accent)? }
            thumb(c, t, p, [(w - THUMB * s) / 2., 11. * s, THUMB * s, THUMB * s], "\u{E8A5}", 32., s)?;
            c.text(name, Font::Text, 11. * s, [6. * s, h - 27. * s, w - 12. * s, 18. * s], Align::Center, t.text)?;
            let Some(on) = *picked else { return Ok(()) };
            let d = (20. * s).round();
            let at = [w - d - 7. * s, 7. * s, d];
            c.fill([at[0], at[1], d, d], d / 2., t.solid)?;
            tick(c, t, on, at, d / 2., s)
        }
        Look::Small(p) => thumb(c, t, p, all, "\u{E8A5}", 15., s),
        Look::Chip(what, on) => {
            if *on { c.fill(all, h / 2., if t.contrast { t.pick } else { t.accent })? } else { card(c, t, all, h / 2., s)? }
            c.text(what, if *on { Font::Bold } else { Font::Text }, 12. * s, all, Align::Center, chosen(*on))
        }
        Look::Field { icon, line: l, hint, typing } => {
            // On a tile it has to be told from it.
            soft(c, t, all, h / 2., blend(t.text, if t.dark { 0.13 } else { 0.08 }, t.solid), s)?;
            if *typing { outline(c, all, h / 2., 1.5 * s, t.accent)? }
            c.text(icon, Font::Icon, 12. * s, [9. * s, 0., 16. * s, h], Align::Center, t.text2)?;
            let (px, from, wide) = (t.size.body * s, FIELD[0] * s, w - (FIELD[0] + FIELD[1]) * s);
            let left = from - shift(g, t, l, i.area[2], s);
            let along = |byte| left + g.text_at(l.text(), Font::Text, px, byte);
            let (top, tall) = ((h - 18. * s) / 2., 18. * s);
            c.within([from - 1., 0., wide + 2., h], |c| {
                let (a, b) = l.selection();
                if a != b && *typing { c.fill([along(a), top, along(b) - along(a), tall], 3. * s, faint(t.accent, 0.45))? }
                if l.is_empty() { c.text(hint, Font::Text, 12.5 * s, [from + 2. * s, 0., wide, h], Align::Left, t.text2)? } else { c.text(l.text(), Font::Text, px, [left, 0., 100_000., h], Align::Left, t.text)? }
                // It doesn't blink, because each blink would mean drawing it all again.
                if *typing { c.fill([along(l.cursor()).round(), top + s, (1.5 * s).max(1.).round(), tall - 2. * s], 0., t.text)? }
                Ok(())
            })
        }
        Look::Clip { kind, text, picture, says, ago, pinned } => {
            card(c, t, all, TILE * s, s)?;
            let (x, foot) = (12. * s, h - 28. * s);
            let sign = match kind { Kind::Text => "\u{E8E9}", Kind::Link => "\u{E71B}", Kind::Colour => "\u{E790}", Kind::File => "\u{E8A5}", Kind::Picture => "\u{E91B}" };
            let first = text.lines().next().unwrap_or_default();
            match (kind, picture, parse(text)) {
                (_, Some(p), _) => fitted(c, &p.pixels, p.small, [x, 9. * s, w - 2. * x, foot - 10. * s], 6. * s)?,
                (Kind::Colour, _, Some(rgb)) => {
                    let [r, g, b] = rgb.map(|v| v as f32 / 255.);
                    let a = [x, 11. * s, w - 2. * x, foot - 36. * s];
                    c.fill(a, 8. * s, [r, g, b, 1.])?;
                    // One in the colour of the tile would otherwise be no swatch.
                    outline(c, a, 8. * s, s.round().max(1.), faint(t.text, 0.25))?;
                    c.text(text, Font::Code, 12. * s, [x, foot - 22. * s, w - 2. * x, 20. * s], Align::Left, t.text)?;
                }
                (Kind::Link | Kind::File, ..) => {
                    c.text(first, Font::Bold, 12. * s, [x, 9. * s, w - 2. * x, 18. * s], Align::Left, if *kind == Kind::Link { t.accent } else { t.text })?;
                    let more = &text[(first.len() + 1).min(text.len())..];
                    c.within([x, 0., w - 2. * x, foot], |c| c.paragraph(more, Font::Text, 11. * s, [x, 28. * s, w - 2. * x, foot - 28. * s], t.text2))?;
                }
                _ => c.within([x, 0., w - 2. * x, foot], |c| c.paragraph(text, Font::Text, 11.5 * s, [x, 9. * s, w - 2. * x, foot - 9. * s], t.text))?,
            }
            c.text(sign, Font::Icon, 11. * s, [x, foot, 13. * s, 24. * s], Align::Center, t.text2)?;
            c.text(&format!("{says} · {ago}"), Font::Text, 11. * s, [x + 19. * s, foot, w - x - 50. * s, 24. * s], Align::Left, t.text2)?;
            c.text(if *pinned { "\u{E841}" } else { "\u{E718}" }, Font::Icon, 12. * s, [w - 30. * s, foot, 26. * s, 24. * s], Align::Center, if *pinned { t.accent } else { t.text2 })
        }
        Look::Drop { over, icon, title, more } => {
            card(c, t, all, TILE * s, s)?;
            if *over { outline(c, all, TILE * s, 2. * s, t.accent)? }
            let mid = h / 2.;
            c.text(icon, Font::Icon, 24. * s, [0., mid - 48. * s, w, 30. * s], Align::Center, if *over { t.accent } else { t.text2 })?;
            c.text(title, Font::Title, 16. * s, [0., mid - 10. * s, w, 24. * s], Align::Center, t.text)?;
            c.text(more, Font::Text, 12. * s, [8. * s, mid + 16. * s, w - 16. * s, 20. * s], Align::Center, t.text2)
        }
        Look::Asked(text) => {
            card(c, t, all, TILE * s, s)?;
            let [x, y] = ASKED_ROOM.map(|n| n * s);
            c.within([x, y, w - 2. * x, h - 2. * y], |c| c.paragraph(text, Font::Text, ASKED_TEXT * s, [x, y, w - 2. * x, h - 2. * y], t.text))
        }
        Look::Session { icon, name, more, says, ink: i2 } => {
            card(c, t, all, TILE * s, s)?;
            let (tone, mid, d) = (colour(t, *i2), h / 2., (33. * s).round());
            let (x, y) = ((12. * s).round(), (mid - d / 2.).round());
            badge(c, t, icon, [x, y, d], tone, s)?;
            let (left, right, line, px) = (x + d + 11. * s, w - 14. * s, 19. * s, 12. * s);
            let (top, wide, dot) = (mid - line - 0.5 * s, g.text_width(says, Font::Text, px) + 2., (7. * s).round());
            c.text(says, Font::Text, px, [right - wide, top, wide, line], Align::Right, t.text)?;
            let from = (right - wide - dot - 6. * s).round();
            c.fill([from, (top + (line - dot) / 2.).round(), dot, dot], dot / 2., tone)?;
            c.text(name, Font::Bold, t.size.body * s, [left, top, from - left - 8. * s, line], Align::Left, t.text)?;
            c.text(more, Font::Text, px, [left, mid + 1.5 * s, right - left, 18. * s], Align::Left, t.text2)
        }
        Look::Alert { icon, name, more, ago, ink: i2 } => {
            card(c, t, all, 12. * s, s)?;
            let d = (24. * s).round();
            badge(c, t, icon, [(9. * s).round(), ((h - d) / 2.).round(), d], colour(t, *i2), s)?;
            let (left, px, end) = (42. * s, 12.5 * s, w - 14. * s);
            let (aside, long) = (g.text_width(ago, Font::Text, 11.5 * s) + 2., (g.text_width(name, Font::Bold, px) + 2.).min(w * 0.4));
            c.text(name, Font::Bold, px, [left, 0., long, h], Align::Left, t.text)?;
            c.text(more, Font::Text, px, [left + long + 8. * s, 0., end - aside - left - long - 18. * s, h], Align::Left, t.text2)?;
            c.text(ago, Font::Text, 11.5 * s, [end - aside, 0., aside, h], Align::Right, t.text2)
        }
        Look::Dial { used, ink: i2 } => {
            let line = 7. * s;
            c.ring(all, line, 1., blend(t.text, 0.14, t.solid))?;
            if *used > 0 { c.ring(all, line, *used as f32 / 100., colour(t, *i2))? }
            c.text(&format!("{used}%"), Font::Title, 18. * s, all, Align::Center, t.text)
        }
        Look::Task { title, due, ink: i2, plan, done, small } => {
            if !small { card(c, t, all, 12. * s, s)? }
            let (left, px) = (if *small { 29. } else { 42. } * s, if *small { 12. } else { 13. } * s);
            let mut end = w - if *small { 4. } else { 82. } * s;
            for (what, tone) in [(due, colour(t, *i2)), (plan, t.text2)] {
                if what.is_empty() { continue }
                let long = g.text_width(what, Font::Text, 11.5 * s) + 2.;
                c.text(what, Font::Text, 11.5 * s, [end - long, 0., long, h], Align::Right, tone)?;
                end -= long + 14. * s;
            }
            let long = g.text_width(title, Font::Text, px).min(end - left);
            c.text(title, Font::Text, px, [left, 0., end - left, h], Align::Left, if *done { t.text2 } else { t.text })?;
            if *done { c.fill([left, (h / 2. + s).round(), long, s.round().max(1.)], 0., t.text2)? }
            Ok(())
        }
        Look::Box(on) => { let d = (if i.area[3] < 26. { 15. } else { 18. } * s).round(); tick(c, t, *on, [((w - d) / 2.).round(), ((h - d) / 2.).round(), d], d / 2., s) }
        Look::Note { title, more, pinned, on } => {
            if *on { if t.contrast { c.fill(all, 12. * s, t.pick)? } else { c.fill(all, 12. * s, blend(t.text, if t.dark { 0.17 } else { 0.11 }, t.solid))? } } else { card(c, t, all, 12. * s, s)? }
            let (x, tone, quiet) = (11. * s, if *on && t.contrast { t.on_pick } else { t.text }, if *on && t.contrast { t.on_pick } else { t.text2 });
            let end = w - if *pinned { 28. } else { 11. } * s;
            c.text(title, Font::Bold, 12.5 * s, [x, h / 2. - 17. * s, end - x, 17. * s], Align::Left, tone)?;
            c.text(more, Font::Text, 11. * s, [x, h / 2. + 0.5 * s, w - 2. * x, 15. * s], Align::Left, quiet)?;
            if *pinned { c.text("\u{E841}", Font::Icon, 10. * s, [w - 25. * s, h / 2. - 17. * s, 16. * s, 17. * s], Align::Center, if *on && t.contrast { tone } else { t.accent })? }
            Ok(())
        }
        Look::Pad(sheet) => {
            card(c, t, all, TILE * s, s)?;
            let [x, y] = NOTE_ROOM.map(|n| n * s);
            c.within([x - 2. * s, y - 2. * s, w - 2. * x + 4. * s, h - 2. * y + 4. * s], |c| {
                for r in &sheet.rows {
                    let ((font, px, left), text) = (letters(r.kind), r.line.text());
                    let (px, wide, top, left) = (px * s, wide(r.kind) * s, (y + r.top * s).round(), x + left * s);
                    let line = g.para_at(text, font, px, wide, 0)[2];
                    match r.kind {
                        RowKind::Box(on) => { let d = (15. * s).round(); tick(c, t, on, [x.round(), (top + (line - d) / 2.).round(), d], 4. * s, s)? }
                        RowKind::Bullet => { let d = (5. * s).round(); c.fill([(x + 3. * s).round(), (top + (line - d) / 2.).round(), d, d], d / 2., t.text2)? }
                        _ => {}
                    }
                    let (a, b) = r.line.selection();
                    if a != b && r.typing { for [sx, sy, sw, sh] in g.para_part(text, font, px, wide, (a, b)) { c.fill([left + sx, top + sy, sw, sh], 3. * s, faint(t.accent, 0.45))? } }
                    let done = r.kind == RowKind::Box(true);
                    c.paragraph(text, font, px, [left, top, wide, r.high * s + 2.], if done { t.text2 } else { t.text })?;
                    if r.typing { let [cx, cy, ch] = g.para_at(text, font, px, wide, r.line.cursor()); c.fill([(left + cx).round(), (top + cy).round(), (1.5 * s).max(1.).round(), ch], 0., t.text)? }
                }
                if !sheet.hint.is_empty() { c.text(sheet.hint, Font::Text, 13. * s, [x + 4. * s, y, w - 2. * x, 18. * s], Align::Left, t.text2)? }
                Ok(())
            })
        }
        Look::Count { icon, text, ink: i2 } => {
            let (px, sign, gap) = (t.size.body * s, 14. * s, 5. * s);
            let wide = g.text_width(text, Font::Bold, px) + 1.;
            let from = ((w - sign - gap - wide) / 2.).max(0.).round();
            c.text(icon, Font::Icon, sign, [from, 0., sign, h], Align::Center, t.text2)?;
            c.text(text, if *i2 == Ink::Quiet { Font::Text } else { Font::Bold }, px, [from + sign + gap, 0., wide, h], Align::Left, ink(*i2))
        }
    }
}

/// Where the highlight goes and how round it is, in pixels. A ring for the keyboard lies around a filled button,
/// because on one it couldn't be told from it.
pub fn glow(i: &Item, keyboard: bool, s: f32) -> ([f32; 4], f32) {
    let out = if keyboard && matches!(i.look, Look::Round(_) | Look::Player(player::Look::Main(_)) | Look::Chip(_, true)) { AROUND } else { 0. };
    let [x, y, w, h] = i.area;
    let area = [x - out, y - out, w + 2. * out, h + 2. * out].map(|n| (n * s).round());
    (area, match i.look { Look::File { .. } | Look::Clip { .. } | Look::Session { .. } | Look::Playing { .. } => TILE * s, Look::Note { .. } | Look::Alert { .. } | Look::Ruler(_) => 12. * s, Look::Player(player::Look::Art(_)) => (player::ART + out) * s, Look::Area => 8. * s, _ => area[2].min(area[3]) / 2. })
}
/// The cover under the pointer says that it leads somewhere.
pub fn leads(c: &Canvas, t: &Theme, [x, y, w, h]: [f32; 4], pressed: bool, s: f32) -> Result<()> {
    c.fill([x, y, w, h], player::ART * s, faint(t.solid, if pressed { 0.85 } else { 0.7 }))?;
    c.text("\u{E8A7}", Font::Icon, 34. * s, [x, y, w, h], Align::Center, t.text)
}

#[cfg(test)]
mod pictures;
