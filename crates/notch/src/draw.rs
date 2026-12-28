//! How each thing on the notch looks.
use crate::content::{ASKED_ROOM, ASKED_TEXT, FIELD_TEXT, FIELD_WIDE, HANDLE, Ink, Item, Look, THUMB, Thumb};
use platform::{Interface, Result};
use platform::comp::CompositionBrush;
use shell_core::edit::Line;
use shell_core::pixels::shrink;
use std::sync::Arc;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba};
use ui::Theme;
use ui::paint::{AROUND, cover, faint, outline, slider, soft};
use ui::player::{self, toned};
use ui::theme::{blend, contrast};

/// Corners of the cards.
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

/// How far long text in the field moves to the left, so its cursor can be seen, in pixels.
pub fn shift(g: &Gfx, t: &Theme, l: &Line, s: f32) -> f32 { (g.text_at(l.text(), Font::Text, t.size.body * s, l.cursor()) - (FIELD_WIDE - 3.) * s).max(0.) }

pub fn item(g: &Gfx, t: &Theme, i: &Item, s: f32) -> Result<CompositionBrush> {
    let own = toned(t, i.tone);
    let t = own.as_ref().unwrap_or(t);
    // One colour needs no picture of its own.
    if i.look == Look::Player(player::Look::Paper) { return g.solid(if own.is_some() { t.solid } else { [0.; 4] })?.cast() }
    let [w, h] = [i.area[2], i.area[3]].map(|n| (n * s).round());
    g.draw(w, h, |c| paint(g, t, i, s, c))?.cast()
}
fn colour(t: &Theme, i: Ink) -> Rgba { match i { Ink::Strong => t.text, Ink::Quiet => t.text2, Ink::Accent => t.accent, Ink::Alert => t.alert } }
/// A colour of a cover, made lighter or darker until it stands out from the notch.
fn bright(t: &Theme, c: Option<[u8; 3]>) -> Rgba {
    let Some([r, g, b]) = c.filter(|_| !t.contrast).map(|c| c.map(|v| v as f32 / 255.)) else { return t.accent };
    let to = if t.dark { [1.; 4] } else { [0., 0., 0., 1.] };
    (0..=20).map(|i| blend(to, i as f32 * 0.05, [r, g, b, 1.])).find(|c| contrast(*c, t.solid) >= 4.5).unwrap_or(t.text)
}
/// A quiet card. White on nearly white needs an edge.
fn card(c: &Canvas, t: &Theme, all: [f32; 4], r: f32, s: f32) -> Result<()> {
    soft(c, t, all, r, t.card, s)?;
    if t.contrast || t.dark { Ok(()) } else { outline(c, all, r, s.round().max(1.), faint(t.line, 0.6)) }
}

/// `t` already has the colours of the item.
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
            slider(c, t, [HANDLE * s, 0., inner, 20. * s], *part, (5., 5.), t.text, s)?;
            c.text(of, Font::Text, 11. * s, [HANDLE * s, 21. * s, inner, 16. * s], Align::Right, t.text2)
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
        Look::Chip(what, on) => {
            if *on { c.fill(all, h / 2., if t.contrast { t.pick } else { t.accent })? } else { card(c, t, all, h / 2., s)? }
            c.text(what, if *on { Font::Bold } else { Font::Text }, 12. * s, all, Align::Center, if !on { ink(Ink::Strong) } else if t.contrast { t.on_pick } else { t.on_accent })
        }
        Look::Search { line: l, typing } => {
            card(c, t, all, h / 2., s)?;
            if *typing { outline(c, all, h / 2., 2. * s, t.accent)? }
            c.text("\u{E721}", Font::Icon, 13. * s, [10. * s, 0., 16. * s, h], Align::Center, t.text2)?;
            let (px, from, wide) = (t.size.body * s, FIELD_TEXT[0] * s, FIELD_WIDE * s);
            let left = from - shift(g, t, l, s);
            let along = |byte| left + g.text_at(l.text(), Font::Text, px, byte);
            c.within([from - 1., 0., wide + 2., h], |c| {
                let (a, b) = l.selection();
                if a != b && *typing { c.fill([along(a), 6. * s, along(b) - along(a), h - 12. * s], 3. * s, faint(t.accent, 0.45))? }
                if l.is_empty() { c.text("Find a copied text", Font::Text, px, [from + 2. * s, 0., wide, h], Align::Left, t.text2)? } else { c.text(l.text(), Font::Text, px, [left, 0., 100_000., h], Align::Left, t.text)? }
                // It doesn't blink, because each blink would mean drawing it all again.
                if *typing { c.fill([along(l.cursor()).round(), 7. * s, (1.5 * s).max(1.).round(), h - 14. * s], 0., t.text)? }
                Ok(())
            })
        }
        Look::Clip { text, ago, pinned } => {
            card(c, t, all, TILE * s, s)?;
            let (x, foot) = (10. * s, h - 28. * s);
            c.within([x, 0., w - 2. * x, foot], |c| c.paragraph(text, Font::Text, 11. * s, [x, 8. * s, w - 2. * x, foot - 8. * s], t.text))?;
            c.text(ago, Font::Text, 11. * s, [x, foot, w - 46. * s, 24. * s], Align::Left, t.text2)?;
            c.text(if *pinned { "\u{E841}" } else { "\u{E718}" }, Font::Icon, 13. * s, [w - 30. * s, foot, 26. * s, 24. * s], Align::Center, if *pinned { t.accent } else { t.text2 })
        }
        Look::Drop { over, icon, title, more } => {
            card(c, t, all, TILE * s, s)?;
            if *over { outline(c, all, TILE * s, 2. * s, t.accent)? }
            let mid = h / 2.;
            c.text(icon, Font::Icon, 22. * s, [0., mid - 46. * s, w, 28. * s], Align::Center, if *over { t.accent } else { t.text2 })?;
            c.text(title, Font::Title, 16. * s, [0., mid - 12. * s, w, 24. * s], Align::Center, t.text)?;
            c.text(more, Font::Text, 12. * s, [8. * s, mid + 14. * s, w - 16. * s, 20. * s], Align::Center, t.text2)
        }
        Look::Asked(text) => {
            soft(c, t, all, TILE * s, t.card, s)?;
            let [x, y] = ASKED_ROOM.map(|n| n * s);
            c.within([x, y, w - 2. * x, h - 2. * y], |c| c.paragraph(text, Font::Text, ASKED_TEXT * s, [x, y, w - 2. * x, h - 2. * y], t.text))
        }
        Look::Session { icon, name, more, says, ink: i2 } => {
            card(c, t, all, TILE * s, s)?;
            let (tone, mid, d) = (colour(t, *i2), h / 2., (33. * s).round());
            let (x, y) = ((11. * s).round(), (mid - d / 2.).round());
            // In high contrast, a tint would be a colour nobody chose.
            if t.contrast { outline(c, [x, y, d, d], d / 2., s.round().max(1.), t.edge)? } else { c.fill([x, y, d, d], d / 2., blend(tone, 0.16, t.card))? }
            c.text(icon, Font::Icon, 16. * s, [x, y, d, d], Align::Center, if *i2 == Ink::Quiet { t.text2 } else { tone })?;
            let (left, right, line, px) = (x + d + 11. * s, w - 14. * s, 19. * s, 12. * s);
            let (top, wide, dot) = (mid - line - 0.5 * s, g.text_width(says, Font::Text, px) + 2., (7. * s).round());
            c.text(says, Font::Text, px, [right - wide, top, wide, line], Align::Right, t.text)?;
            let from = (right - wide - dot - 6. * s).round();
            c.fill([from, (top + (line - dot) / 2.).round(), dot, dot], dot / 2., tone)?;
            c.text(name, Font::Bold, t.size.body * s, [left, top, from - left - 8. * s, line], Align::Left, t.text)?;
            c.text(more, Font::Text, px, [left, mid + 1.5 * s, right - left, 18. * s], Align::Left, t.text2)
        }
        Look::Count { icon, text, ink: i2 } => {
            let (px, sign, gap) = (t.size.body * s, 14. * s, 7. * s);
            let wide = g.text_width(text, Font::Bold, px) + 1.;
            let from = ((w - sign - gap - wide) / 2.).max(0.).round();
            c.text(icon, Font::Icon, sign, [from, 0., sign, h], Align::Center, t.text2)?;
            c.text(text, Font::Bold, px, [from + sign + gap, 0., wide, h], Align::Left, ink(*i2))
        }
    }
}

/// Where the highlight goes and how round it is, in pixels. A ring for the keyboard lies around a filled button,
/// because on one it couldn't be told from it.
pub fn glow(i: &Item, keyboard: bool, s: f32) -> ([f32; 4], f32) {
    let out = if keyboard && matches!(i.look, Look::Round(_) | Look::Player(player::Look::Main(_)) | Look::Tab { .. } | Look::Chip(_, true)) { AROUND } else { 0. };
    let [x, y, w, h] = i.area;
    let area = [x - out, y - out, w + 2. * out, h + 2. * out].map(|n| (n * s).round());
    (area, match i.look { Look::File { .. } | Look::Clip { .. } | Look::Session { .. } => (TILE + out) * s, Look::Tab { .. } => (TAB + out) * s, Look::Player(player::Look::Art(_)) => (player::ART + out) * s, _ => area[2].min(area[3]) / 2. })
}
/// The cover under the pointer says that it leads somewhere.
pub fn leads(c: &Canvas, t: &Theme, [x, y, w, h]: [f32; 4], pressed: bool, s: f32) -> Result<()> {
    c.fill([x, y, w, h], player::ART * s, faint(t.solid, if pressed { 0.85 } else { 0.7 }))?;
    c.text("\u{E8A7}", Font::Icon, 34. * s, [x, y, w, h], Align::Center, t.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Page, Part, Thumbs, Waiting, closed, music, news, tests::laptop};
    use crate::shape::{CLOSED_ROUND, EAR};
    use platform::status::{Cover, Media};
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
        let st = Media { cover: Some(Arc::new(Cover { size: (n, n), pixels: art })), ..laptop().media.unwrap() };
        // What a browser gives for a video, which is this small. A real one can stand in for it.
        let (vw, vh) = (150, 83);
        let video: Vec<u8> = (0..vw * vh).flat_map(|i| { let (x, y) = (i % vw, i / vw); if (x / 6 + y / 6) % 2 == 0 && y > 50 { [240, 240, 240, 255] } else if x < vw / 2 { [30, 170, 230, 255] } else { [120, 50, 20, 255] } }).collect();
        let video = Media { cover: Some(Arc::new(Cover { size: (vw, vh), pixels: std::env::var("SHELL_COVER").ok().and_then(|f| platform::picture::read(&std::fs::read(f).unwrap(), (vw, vh))).unwrap_or(video) })), title: "A Whole Evening at the Harbour | FULL RECORDING | December 27, 2026".into(), artist: "The Tidelines".into(), previous: false, next: false, shuffle: None, repeat: None, ..st.clone() };
        let plain = Media { cover: None, title: "A Rather Long Title That Needs Two Lines".into(), ..st.clone() };
        let live = Media { time: None, seek: false, shuffle: None, repeat: None, previous: false, ..Media { cover: st.cover.clone(), ..plain.clone() } };
        let long = Media { title: "How We Restored a Hundred-Year-Old Sailing Boat From Nothing, and What It Took in the End".into(), artist: "The Slow Harbour Workshop".into(), shuffle: None, time: Some(shell_core::track::Time { at: 4_210_000, length: 7_930_000, seen: 0, rate: 1000 }), ..st.clone() };
        let paused = Media { playing: false, ..st.clone() };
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
        let clock = Some(("24 min".to_string(), "24 minutes left".to_string(), true));
        let clips = |n: usize, find: &str, typing, on| {
            let texts = ["Meeting moved to Thursday at 3 pm, room 214. Please bring the printed drafts and the budget from last month.", "https://example.com/a/long/path?with=many&parts=in-it", "fn main() {\n    let greeting = \"hello\";\n    println!(\"{greeting}\");\n}\n\n// done", "+44 20 7946 0958", "Meet Größe L, 2×"];
            let mut c = shell_core::clips::Clips::default();
            for i in (0..n).rev() { c.add(format!("{}{}", texts[i % 5], " ".repeat(i / 5)), 1_000_000 - i as i64 * 95_000) }
            if n > 2 { c.pin(2) }
            let line = Line::new(find);
            crate::content::Copied { clips: &c, found: &c.find(find), first: 0, line: &line, typing, on, now: 1_000_000 }.page()
        };
        let agents = |how: u8| {
            use crate::content::{Helpers, tests::hook};
            use shell_core::agents::{Agent, Agents, Link, Links, Said};
            let mut a = Agents::default();
            let mut say = |id, e: &str, who: &str, tool: &str, input: &str, at| { let agent = if who == "holiday-planner" { Agent::Codex } else { Agent::Claude }; a.hear(id, Said { agent, ..hook(e, who, who, tool, input) }, at); };
            if how == 8 { say(1, "UserPromptSubmit", "garden", "", "0", 0); say(2, "PostToolUse", "garden", "Bash", r#"{"command":"cargo test --workspace"}"#, 0); say(3, "Stop", "holiday-planner", "", "0", -500_000) }
            if how == 3 { say(1, "Stop", "shop", "", "0", -9_000_000) }
            if (3..8).contains(&how) { say(1, "Stop", "website", "", "0", -500_000); say(2, "Notification", "holiday-planner", "", "0", 0); say(3, "UserPromptSubmit", "garden", "", "0", 0); say(3, "PostToolUse", "garden", "Edit", r#"{"file_path":"C:/work/garden/src/watering.rs"}"#, 0); }
            match how {
                4 => { say(4, "PermissionRequest", "garden", "Bash", r#"{"command":"git push origin main\nnpm publish --access public"}"#, 0); say(5, "PermissionRequest", "website", "Bash", r#"{"command":"ls"}"#, 0) }
                5 => say(4, "PermissionRequest", "garden", "Edit", r#"{"file_path":"C:\\work\\garden\\src\\plants\\watering.rs","old_string":"a\nb","new_string":"c"}"#, 0),
                6 => say(4, "PermissionRequest", "garden", "PowerShell", &format!(r#"{{"command":"{}"}}"#, "Get-ChildItem C:/work/garden -Recurse | Remove-Item -Force; ".repeat(12)), 0),
                7 => say(4, "PermissionRequest", "garden", "AskUserQuestion", r#"{"questions":[{"question":"Should the watering plan repeat every week or every month?"}]}"#, 0),
                _ => {}
            }
            let on = Link::On;
            let links = match how { 0 => Links::default(), 1 => Links { claude: Link::Failed, codex: Link::Off }, 2 | 8 => Links { claude: on, codex: Link::Off }, _ => Links { claude: on, codex: on } };
            Helpers { agents: &a, links, fresh: how == 9, ready: true, now: 0 }.page(&g)
        };
        let times = |how: u8, now: i64| {
            let mut t = shell_core::timer::Times::default();
            if how > 0 { t.focus.toggle(0); t.watch.toggle(-3_000_000) }
            if how == 2 { t.focus.ring(i64::MAX / 2); t.watch.reset() }
            crate::content::Clocks { times: &t, now }.page()
        };
        let pages: Vec<(&str, Page)> = vec![
            ("named", crate::content::named_after(&g, 13., "Ada", 900.)), ("named-long", crate::content::named_after(&g, 13., "Wolfeschlegelsteinhausenbergerdorff", 900.)),
            ("playing", closed(&g, 13., Some(&st), None, &None, 900.)), ("paused", closed(&g, 13., Some(&paused), None, &None, 180.)),
            ("charging", news(&g, 13., &News::Charging(64), None)), ("low", news(&g, 13., &News::Low(20), None)), ("headphones", news(&g, 13., &News::Headphones("WH-1000XM5".into()), None)),
            ("music", music(Some(&st), None, 0)), ("music-plain", music(Some(&plain), None, 0)), ("music-video", music(Some(&video), None, 0)), ("music-live", music(Some(&live), None, 0)), ("music-long", music(Some(&long), None, 0)), ("music-none", music(None, None, 0)), ("music-keys", music(Some(&st), None, 0)), ("music-source", music(Some(&st), None, 0)), ("shot", news(&g, 13., &News::Shot, Some(wide.clone()))),
            ("counting", closed(&g, 13., None, None, &clock, 900.)), ("playing-timer", closed(&g, 13., Some(&st), None, &clock, 900.)), ("time", news(&g, 13., &News::Time(25), None)), ("copied", news(&g, 13., &News::Copied, None)),
            ("clips-off", clips(0, "", false, false)), ("clips-none", clips(0, "", false, true)), ("clips", clips(23, "", false, true)), ("clips-find", clips(23, "meet", true, true)), ("clips-nothing", clips(23, "xyz", true, true)), ("clips-keys", clips(3, "", false, true)),
            ("timer", times(0, 0)), ("timer-runs", times(1, 754_000)), ("timer-over", times(2, 0)), ("timer-keys", times(1, 754_000)), ("timer-over-keys", times(2, 0)),
            ("agents-off", agents(0)), ("agents-failed", agents(1)), ("agents-none", agents(2)), ("agents", agents(3)), ("agents-asks", agents(4)), ("agents-asks-keys", agents(4)), ("agents-edit", agents(5)), ("agents-long", agents(6)), ("agents-question", agents(7)), ("agents-few", agents(8)), ("agents-fresh", agents(9)), ("agents-keys", agents(3)),
            ("idle-waits", closed(&g, 13., None, Some(shell_core::agents::Agent::Claude), &clock, 900.)), ("playing-waits", closed(&g, 13., Some(&st), Some(shell_core::agents::Agent::Claude), &None, 900.)), ("waits", news(&g, 13., &News::Waits(shell_core::agents::Agent::Codex, "garden".into()), None)), ("finished", news(&g, 13., &News::Finished(shell_core::agents::Agent::Claude, "holiday-planner".into()), None)), ("attention", news(&g, 13., &News::Attention("WhatsApp".into()), None)),
            ("files-none", files(0, false)), ("files-over", files(3, true)), ("files", files(4, false)), ("files-many", files(12, false)), ("files-keys", files(4, false)),
        ];
        let sys = System { dark: true, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None };
        for (mode, sys) in [("-dark", sys.clone()), ("-light", System { dark: false, ..sys.clone() }), ("-contrast", System { contrast: Some([[0; 3], [255; 3], [26, 235, 255], [0; 3]]), ..sys })] {
            let t = Theme::new(&sys, &Settings::default());
            for (name, (items, w, h)) in &pages {
                let (edge, foot) = (40. * s, 30. * s);
                let (w, h) = (w * s, h * s);
                let (pw, ph) = ((w + 2. * edge) as u32, (h + foot) as u32);
                let px = g.pixels(pw, ph, |c| {
                    c.fill([0., 0., pw as f32, ph as f32], 0., [0.45, 0.6, 0.66, 1.])?;
                    let r = if h > 100. * s && !t.contrast { t.radius.panel } else { CLOSED_ROUND } * s;
                    // The flares are drawn as a band with round cut-outs.
                    let e = EAR * s;
                    let paper = items.iter().find(|i| i.look == Look::Player(player::Look::Paper)).and_then(|i| toned(&t, i.tone)).map_or(t.solid, |t| t.solid);
                    if !t.contrast { c.fill([edge - e, 0., w + 2. * e, e], 0., paper)?; for x in [edge - 2. * e, edge + w] { c.fill([x, 0., 2. * e, 2. * e], e, [0.45, 0.6, 0.66, 1.])? } }
                    c.fill([edge, -r, w, h + r], r, t.solid)?;
                    if t.contrast { outline(c, [edge, -r, w, h + r], r, 1., t.edge)? }
                    for i in items {
                        let own = toned(&t, i.tone);
                        let t = own.as_ref().unwrap_or(&t);
                        if i.look == Look::Player(player::Look::Paper) { if own.is_some() { c.fill([edge, -r, w, h + r], r, t.solid)? } continue }
                        c.at([(edge + i.area[0] * s).round(), (i.area[1] * s).round()], |c| paint(&g, t, i, s, c))?
                    }
                    if *name == "music-source" { for i in items.iter().filter(|i| i.part == Part::Source) { let ([x, y, w, h], _) = glow(i, false, s); c.within([edge + x, y, w, h], |c| leads(c, toned(&t, i.tone).as_ref().unwrap_or(&t), [edge + x, y, w, h], false, s))? } }
                    // The keyboard is only ever on one of them.
                    for i in items.iter().filter(|i| name.ends_with("-keys") && i.active()) { let ([x, y, w, h], r) = glow(i, true, s); ui::paint::ring(c, toned(&t, i.tone).as_ref().unwrap_or(&t), [edge + x, y, w, h], r, s)? }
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
