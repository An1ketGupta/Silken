//! The card with what is playing, in the colours of its cover. The Control Center and the notch both show it.
use crate::Theme;
use crate::paint::{faint, slider, soft};
use crate::theme::blend;
use platform::Result;
use platform::access::State;
use platform::gfx::{Align, Canvas, Font, Gfx};
use platform::status::{Cover, Media, Repeat};
use shell_core::tint::{main_colour, poster};
use shell_core::track::clock;
use std::sync::Arc;

/// Of the whole card, at 100% scaling.
pub const SIZE: [f32; 2] = [372., 452.];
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
    Headline { title: String, artist: String },
    /// The cover, which runs off the right edge.
    Side(Option<Arc<Cover>>),
    /// The large main button, filled.
    Main(&'static str),
    Soft(&'static str),
    /// `handle` says that the track can be moved.
    Progress { part: f32, past: String, left: String, handle: bool },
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

/// Everything on the card. `held` is where the user just went in the track, in percent, and `now` milliseconds since 1970.
pub fn pieces(m: &Media, held: Option<u8>, now: i64) -> Vec<Piece> {
    let piece = |does, area, look, label: &str| Piece { does, area, look, label: label.into(), state: State::None, disabled: false };
    let play = if m.playing { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Play") };
    let named = if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) };
    let mut v = vec![
        piece(None, [0., 0., SIZE[0], SIZE[1]], Look::Paper, ""),
        piece(None, [24., 20., 324., 128.], Look::Headline { title: m.title.clone(), artist: m.artist.clone() }, &named),
        piece(None, [196., 158., 176., 176.], Look::Side(m.cover.clone()), ""),
        Piece { disabled: !m.previous, ..piece(Some(Does::Previous), [24., 280., 50., 50.], Look::Soft("\u{E892}"), "Previous track") },
        piece(Some(Does::Play), [24., 158., 106., 106.], Look::Main(play.0), play.1),
        Piece { disabled: !m.next, ..piece(Some(Does::Next), [80., 280., 50., 50.], Look::Soft("\u{E893}"), "Next track") },
    ];
    if let Some(t) = m.time {
        let part = held.map_or_else(|| t.part(m.playing, now), |h| h as f32 / 100.);
        let at = (t.length as f32 * part) as i64;
        let look = Look::Progress { part, past: clock(at), left: format!("-{}", clock((t.length / 1000 - at / 1000) * 1000)), handle: m.seek };
        let area = [24. - HANDLE, 346., 324. + 2. * HANDLE, 48.];
        let shown = format!("{} of {}", clock(at), clock(t.length));
        v.push(if m.seek { Piece { state: State::Range { now: (part * 100.) as f64, min: 0., max: 100., step: 2., shown }, ..piece(Some(Does::Seek), area, look, "Position") } } else { piece(None, area, look, &shown) });
    }
    if let Some(on) = m.shuffle { v.push(Piece { state: State::On(on), ..piece(Some(Does::Shuffle), [16., 402., 38., 38.], Look::Flag("\u{E8B1}", on), "Shuffle") }) }
    v.push(piece(Some(Does::Sound), [167., 402., 38., 38.], Look::Icon("\u{E767}"), "Sound, apps and speakers"));
    if let Some(r) = m.repeat {
        let (icon, label) = match r { Repeat::Off => ("\u{E8EE}", "Repeat, off"), Repeat::All => ("\u{E8EE}", "Repeat, all"), Repeat::One => ("\u{E8ED}", "Repeat, this track") };
        v.push(piece(Some(Does::Repeat), [318., 402., 38., 38.], Look::Flag(icon, r != Repeat::Off), label));
    }
    v
}

/// Draws one of them into an area of `w` by `h` pixels. `t` already has the colours of the cover.
pub fn paint(g: &Gfx, t: &Theme, look: &Look, disabled: bool, (w, h): (f32, f32), s: f32, c: &Canvas) -> Result<()> {
    let all = [0., 0., w, h];
    let (ink, ink2) = if disabled { (faint(t.text, 0.4), faint(t.text2, 0.5)) } else { (t.text, t.text2) };
    let icon = |what: &str, px: f32, ink| c.text(what, Font::Icon, px * s, all, Align::Center, ink);
    match look {
        Look::Paper => Ok(()),
        Look::Headline { title, artist } => {
            // A long title gets two smaller lines.
            let fits = |px: f32| g.text_width(title, Font::Title, px * s) <= w;
            let (px, rows) = if fits(40.) { (40., 1.) } else if fits(30.) { (30., 1.) } else { (26., 2.) };
            let tall = px * 1.36 * rows;
            c.paragraph(title, Font::Title, px * s, [0., 0., w, tall * s], ink)?;
            c.text(artist, Font::Bold, 16. * s, [0., (tall + 2.) * s, w, 24. * s], Align::Left, ink2)
        }
        Look::Side(p) => {
            // Its right corners lie past the edge of the card, which cuts it off.
            let (r, more) = (24. * s, 24. * s);
            match p {
                Some(p) => c.part(&p.pixels, p.size, [0., -more / 2., h + more], [0., 0., w + more, h], r),
                None => { c.fill([0., 0., w + more, h], r, t.fill)?; icon("\u{E8D6}", 48., ink2) }
            }
        }
        Look::Main(what) => { c.fill(all, h / 2., ink)?; icon(what, 38., t.solid) }
        Look::Soft(what) => { soft(c, t, all, h / 2., t.fill, s)?; icon(what, 16., ink) }
        Look::Progress { part, past, left, handle } => {
            let inner = w - 2. * HANDLE * s;
            slider(c, t, [HANDLE * s, 0., inner, 26. * s], *part, (7., if *handle { 13. } else { 7. }), ink, s)?;
            let row = [HANDLE * s, 26. * s, inner, 18. * s];
            c.text(past, Font::Bold, t.size.small * s, row, Align::Left, ink)?;
            c.text(left, Font::Bold, t.size.small * s, row, Align::Right, ink)
        }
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
