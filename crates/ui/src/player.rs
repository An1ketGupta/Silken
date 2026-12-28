//! What is playing, in the colours of its cover: a tall card for the Control Center, and a wide one for the notch.
use crate::Theme;
use crate::paint::{self, faint, slider, soft};
use crate::theme::blend;
use platform::Result;
use platform::access::State;
use platform::gfx::{Align, Canvas, Font, Gfx};
use platform::status::{Cover, Media, Repeat};
use shell_core::tint::{main_colour, poster};
use shell_core::track::clock;
use std::sync::Arc;

/// Of the tall card, at 100% scaling.
pub const SIZE: [f32; 2] = [372., 452.];
/// And of the wide one. The notch's other pages are as large, so it keeps its shape between them.
pub const WIDE: [f32; 2] = [596., 172.];
/// The cover of a video on the wide card is this wide.
const WIDEST: f32 = 192.;
/// Corners of the cover on the wide card.
pub const ART: f32 = 16.;
/// Half a slider's handle, which reaches past the ends of the track.
pub const HANDLE: f32 = 8.;

/// Paper and ink of a card in the colour of a cover.
pub type Tone = [[u8; 3]; 2];

/// What a control on the card is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does { Previous, Play, Next, Seek, Shuffle, /** Apps' volume and the speakers. */ Sound, Repeat }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// The card itself, in the colour of the cover.
    Paper,
    /// `sizes` are those of a title that fits in one line, of one that just doesn't, of one in two lines, and of the artist.
    /// `middle` puts both halfway down their area instead of at its top.
    Headline { title: String, artist: String, sizes: [f32; 4], middle: bool },
    /// The whole cover.
    Art(Option<Arc<Cover>>),
    /// The cover, which runs off the right edge.
    Side(Option<Arc<Cover>>),
    /// The large main button, filled.
    Main(&'static str),
    Soft(&'static str),
    /// `handle` says that the track can be moved.
    Progress { part: f32, past: String, left: String, handle: bool },
    /// The same without the times, which stand beside it.
    Track { part: f32, handle: bool },
    /// One of them, at the outer end of its area.
    Time { text: String, right: bool },
    /// Something that is on or off.
    Flag(&'static str, bool),
    Icon(&'static str),
}

/// One thing on the card. Without a name it is only decoration, and without `does` only text.
pub struct Piece { pub does: Option<Does>, pub area: [f32; 4], pub look: Look, pub label: String, pub state: State, pub disabled: bool }

/// The colours for this cover. None if it has none of its own.
pub fn tone(cover: Option<&Cover>) -> Option<Tone> { cover.and_then(|c| main_colour(&c.pixels)).map(poster) }

/// The theme with the colours of a cover. High contrast keeps its own.
pub fn toned(t: &Theme, tone: Option<Tone>) -> Option<Theme> {
    let [paper, ink] = tone.filter(|_| !t.contrast)?.map(|c| { let [r, g, b] = c.map(|v| v as f32 / 255.); [r, g, b, 1.] });
    Some(Theme { text: ink, text2: blend(ink, 0.75, paper), accent: ink, on_accent: paper, solid: paper, card: paper, fill: faint(ink, 0.13), press: faint(ink, 0.22), line: faint(ink, 0.2), ..t.clone() })
}

/// The mode after this one.
pub fn after(r: Repeat) -> Repeat { match r { Repeat::Off => Repeat::All, Repeat::All => Repeat::One, Repeat::One => Repeat::Off } }

fn piece(does: impl Into<Option<Does>>, area: [f32; 4], look: Look, label: &str) -> Piece { Piece { does: does.into(), area, look, label: label.into(), state: State::None, disabled: false } }
fn headline(m: &Media, area: [f32; 4], sizes: [f32; 4], middle: bool) -> Piece {
    let named = if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) };
    piece(None, area, Look::Headline { title: m.title.clone(), artist: m.artist.clone(), sizes, middle }, &named)
}
/// Previous, play and next.
fn buttons(m: &Media, [previous, play, next]: [[f32; 4]; 3]) -> [Piece; 3] {
    let (icon, label) = if m.playing { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Play") };
    [
        Piece { disabled: !m.previous, ..piece(Does::Previous, previous, Look::Soft("\u{E892}"), "Previous track") },
        piece(Does::Play, play, Look::Main(icon), label),
        Piece { disabled: !m.next, ..piece(Does::Next, next, Look::Soft("\u{E893}"), "Next track") },
    ]
}
/// Where a track is: the part that is over, that time and the time left, and both in words.
fn position(m: &Media, held: Option<u8>, now: i64) -> Option<(f32, [String; 2], String)> {
    let t = m.time?;
    let part = held.map_or_else(|| t.part(m.playing, now), |h| h as f32 / 100.);
    let at = (t.length as f32 * part) as i64;
    Some((part, [clock(at), format!("-{}", clock((t.length / 1000 - at / 1000) * 1000))], format!("{} of {}", clock(at), clock(t.length))))
}
/// The track, which only some players let the user move.
fn seek(m: &Media, area: [f32; 4], look: Look, part: f32, shown: String) -> Piece {
    if m.seek { Piece { state: State::Range { now: (part * 100.) as f64, min: 0., max: 100., step: 2., shown }, ..piece(Does::Seek, area, look, "Position") } } else { piece(None, area, look, &shown) }
}
fn shuffle(on: bool, area: [f32; 4]) -> Piece { Piece { state: State::On(on), ..piece(Does::Shuffle, area, Look::Flag("\u{E8B1}", on), "Shuffle") } }
fn sound(area: [f32; 4]) -> Piece { piece(Does::Sound, area, Look::Icon("\u{E767}"), "Sound, apps and speakers") }
fn repeat(r: Repeat, area: [f32; 4]) -> Piece {
    let (icon, label) = match r { Repeat::Off => ("\u{E8EE}", "Repeat, off"), Repeat::All => ("\u{E8EE}", "Repeat, all"), Repeat::One => ("\u{E8ED}", "Repeat, this track") };
    piece(Does::Repeat, area, Look::Flag(icon, r != Repeat::Off), label)
}

/// Everything on the tall card. `held` is where the user just went in the track, in percent, and `now` milliseconds since 1970.
pub fn pieces(m: &Media, held: Option<u8>, now: i64) -> Vec<Piece> {
    let mut v = vec![
        piece(None, [0., 0., SIZE[0], SIZE[1]], Look::Paper, ""),
        headline(m, [24., 20., 324., 128.], [40., 30., 26., 16.], false),
        piece(None, [196., 158., 176., 176.], Look::Side(m.cover.clone()), ""),
    ];
    v.extend(buttons(m, [[24., 280., 50., 50.], [24., 158., 106., 106.], [80., 280., 50., 50.]]));
    if let Some((part, [past, left], shown)) = position(m, held, now) {
        v.push(seek(m, [24. - HANDLE, 346., 324. + 2. * HANDLE, 48.], Look::Progress { part, past, left, handle: m.seek }, part, shown));
    }
    if let Some(on) = m.shuffle { v.push(shuffle(on, [16., 402., 38., 38.])) }
    v.push(sound([167., 402., 38., 38.]));
    if let Some(r) = m.repeat { v.push(repeat(r, [318., 402., 38., 38.])) }
    v
}

/// The same on the wide card: the cover at the left, and beside it the title, the track and one row of buttons.
pub fn wide(m: &Media, held: Option<u8>, now: i64) -> Vec<Piece> {
    const PAD: f32 = 20.;
    const TOP: f32 = 4.;
    /// A square cover is as high as everything beside it.
    const COVER: f32 = WIDE[1] - TOP - PAD;
    /// The buttons end where that does.
    const HIGH: f32 = 44.;
    const ROW: f32 = TOP + COVER - HIGH;
    // Browsers only give small pictures of videos. Whole, and not much enlarged, they are the sharpest.
    let shape = m.cover.as_ref().map_or(1., |c| c.size.0 as f32 / c.size.1 as f32);
    let art = (COVER * shape).clamp(COVER, WIDEST);
    let tall = (art / shape).min(COVER);
    let x = PAD + art + 24.;
    let long = WIDE[0] - PAD - x;
    let at = position(m, held, now);
    // Without a position, a long title gets its room.
    let (high, sizes) = if at.is_some() { (66., [24., 20., 16., 14.]) } else { (92., [28., 24., 22., 15.]) };
    let mut v = vec![
        piece(None, [0., 0., WIDE[0], WIDE[1]], Look::Paper, ""),
        piece(None, [PAD, TOP + (COVER - tall) / 2., art, tall], Look::Art(m.cover.clone()), ""),
        headline(m, [x, TOP, long, high], sizes, true),
    ];
    if let Some((part, [past, left], shown)) = at {
        // Hours take more room. By the length, so nothing moves while it plays.
        let side = if m.time.is_some_and(|t| t.length >= 3_600_000) { 58. } else { 42. };
        const Y: f32 = 72.;
        v.push(piece(None, [x, Y, side, 26.], Look::Time { text: past, right: false }, ""));
        v.push(seek(m, [x + side - HANDLE, Y, long - 2. * side + 2. * HANDLE, 26.], Look::Track { part, handle: m.seek }, part, shown));
        v.push(piece(None, [x + long - side, Y, side, 26.], Look::Time { text: left, right: true }, ""));
    }
    v.extend(buttons(m, [[x, ROW, HIGH, HIGH], [x + HIGH + 8., ROW, 76., HIGH], [x + HIGH + 92., ROW, HIGH, HIGH]]));
    // From the right, so what a player doesn't have leaves no hole. The signs, not their areas, end where the track does.
    let side = |n: f32| [x + long + 11. - 38. - n * 42., ROW + 3., 38., 38.];
    if let Some(on) = m.shuffle { v.push(shuffle(on, side(if m.repeat.is_some() { 2. } else { 1. }))) }
    if let Some(r) = m.repeat { v.push(repeat(r, side(1.))) }
    v.push(sound(side(0.)));
    v
}

/// Draws one of them into an area of `w` by `h` pixels. `t` already has the colours of the cover.
pub fn paint(g: &Gfx, t: &Theme, look: &Look, disabled: bool, (w, h): (f32, f32), s: f32, c: &Canvas) -> Result<()> {
    let all = [0., 0., w, h];
    let (ink, ink2) = if disabled { (faint(t.text, 0.4), faint(t.text2, 0.5)) } else { (t.text, t.text2) };
    let icon = |what: &str, px: f32, ink| c.text(what, Font::Icon, px * s, all, Align::Center, ink);
    match look {
        Look::Paper => Ok(()),
        Look::Headline { title, artist, sizes: [large, small, two, by], middle } => {
            // A long title gets two smaller lines.
            let fits = |px: f32| g.text_width(title, Font::Title, px * s) <= w;
            let (px, rows) = if fits(*large) { (*large, 1.) } else if fits(*small) { (*small, 1.) } else { (*two, 2.) };
            let tall = px * 1.36 * rows;
            let below = if artist.is_empty() { 0. } else { by * 1.5 };
            let (top, gap) = if *middle { (((h / s - tall - below) / 2.).max(0.), 0.) } else { (0., 2.) };
            c.paragraph(title, Font::Title, px * s, [0., top * s, w, tall * s], ink)?;
            c.text(artist, Font::Bold, by * s, [0., (top + tall + gap) * s, w, below * s], Align::Left, ink2)
        }
        Look::Art(p) => paint::cover(c, t, p, all, ART * s, s),
        Look::Side(p) => {
            // Its right corners lie past the edge of the card, which cuts it off.
            let (r, more) = (24. * s, 24. * s);
            match p {
                Some(p) => c.part(&p.pixels, p.size, [0., -more / 2., h + more, h + more], [0., 0., w + more, h], r),
                None => { c.fill([0., 0., w + more, h], r, t.fill)?; icon("\u{E8D6}", 48., ink2) }
            }
        }
        Look::Main(what) => { c.fill(all, h / 2., ink)?; icon(what, (h / s * 0.36).max(20.), t.solid) }
        Look::Soft(what) => { soft(c, t, all, h / 2., t.fill, s)?; icon(what, 16., ink) }
        Look::Progress { part, past, left, handle } => {
            let inner = w - 2. * HANDLE * s;
            slider(c, t, [HANDLE * s, 0., inner, 26. * s], *part, (7., if *handle { 13. } else { 7. }), ink, s)?;
            let row = [HANDLE * s, 26. * s, inner, 18. * s];
            c.text(past, Font::Bold, t.size.small * s, row, Align::Left, ink)?;
            c.text(left, Font::Bold, t.size.small * s, row, Align::Right, ink)
        }
        Look::Track { part, handle } => slider(c, t, [HANDLE * s, 0., w - 2. * HANDLE * s, h], *part, (6., if *handle { 14. } else { 6. }), ink, s),
        Look::Time { text, right } => c.text(text, Font::Bold, t.size.small * s, all, if *right { Align::Right } else { Align::Left }, ink2),
        Look::Flag(what, on) => {
            icon(what, 16., if *on { ink } else { ink2 })?;
            // Not only the shade says that it is on.
            if *on { let d = 4. * s; c.fill([(w - d) / 2., h - d - 2. * s, d, d], d / 2., t.accent)? }
            Ok(())
        }
        Look::Icon(what) => icon(what, 16., ink),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast;
    use platform::theme::System;
    use shell_core::settings::Settings;

    #[test]
    fn a_card_in_the_colour_of_a_cover_is_readable() {
        let sys = System { dark: true, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None };
        for t in [true, false].map(|dark| Theme::new(&System { dark, ..sys.clone() }, &Settings::default())) {
            for c in [[214, 46, 46], [240, 170, 30], [40, 160, 60], [30, 90, 200], [150, 60, 190]] {
                let own = toned(&t, Some(poster(c))).unwrap();
                for (ink, back) in [(own.text, own.solid), (own.text2, own.solid), (own.on_accent, own.accent), (own.text, blend(own.fill, own.fill[3], own.solid))] { assert!(contrast(ink, back) >= 4.5, "{c:?}: {}", contrast(ink, back)) }
            }
        }
        let high = Theme::new(&System { contrast: Some([[0; 3], [255; 3], [26, 235, 255], [0; 3]]), ..sys }, &Settings::default());
        assert!(toned(&high, Some([[200; 3], [0; 3]])).is_none());
    }
    #[test]
    fn repeat_goes_around() { assert_eq!([Repeat::Off, Repeat::All, Repeat::One].map(after), [Repeat::All, Repeat::One, Repeat::Off]) }
}
