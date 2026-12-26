//! What the notch says and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
use platform::access::{Role, State};
use platform::gfx::{Font, Gfx};
use platform::radio::Radio;
use platform::status::{Cover, Media, Status};
use shell_core::notch::News;
use shell_core::shelf::{Shelf, short, window};
use shell_core::track::clock;
use std::collections::HashMap;
use std::sync::Arc;

/// The closed notch, and one with nothing to show.
pub const HIGH: f32 = 38.;
const IDLE: [f32; 2] = [124., 30.];
/// Without the bar the notch would lie on other windows, so only a line stays.
const SLIM: [f32; 2] = [112., 6.];
/// The open notch.
pub const HOME: [f32; 2] = [640., 172.];
/// The buttons for the pages, at the left of each.
const RAIL: f32 = 44.;
const PAD: f32 = 20.;
const COVER: f32 = 24.;
const WAVE: f32 = 16.;
/// The most a title and an artist take on the closed notch.
const TITLE: f32 = 176.;
const ARTIST: f32 = 96.;
/// Half a slider's handle, which reaches past the ends of the track.
pub const HANDLE: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Decoration, which can't be reached.
    None,
    /// Text that is read out but can't be pressed. The number tells them apart.
    Said(u8),
    /// The whole closed notch.
    Open,
    /// The pages.
    Home, Files,
    /// A file, by its place among them.
    File(u8),
    /// All files at once.
    All,
    Clear, Earlier, Later,
    Seek, Previous, Play, Next, Wifi, Bluetooth, Mute, Dark, Battery, Settings,
}
const SINGLE: [Part; 17] = [Part::Home, Part::Files, Part::All, Part::Clear, Part::Earlier, Part::Later, Part::Open, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Wifi, Part::Bluetooth, Part::Mute, Part::Dark, Part::Battery, Part::Settings];
impl Part {
    /// For assistive tools.
    pub fn id(self) -> u64 { match self { Self::Said(i) => 100 + i as u64, Self::File(i) => 200 + i as u64, _ => SINGLE.iter().position(|p| *p == self).map_or(0, |i| i as u64 + 1) } }
}

/// Which of the theme's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink { Strong, Quiet, Accent, Alert }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Cover(Option<Arc<Cover>>),
    Text { text: String, font: Font, px: f32, ink: Ink, right: bool },
    /// More than one line.
    Lines(String),
    /// Something plays, in the colour of its cover, or it is paused.
    Wave { on: bool, colour: Option<[u8; 3]> },
    Icon(&'static str, f32, Ink),
    /// The main button, filled.
    Round(&'static str),
    Tile { icon: &'static str, name: &'static str, on: bool },
    /// The number, then a small battery.
    Battery { percent: u8, plugged_in: bool, ink: Ink },
    Progress { part: f32, past: String, left: String, handle: bool },
    Line,
    /// One of the pages.
    Tab { icon: &'static str, on: bool },
    /// A picture of a file, and its name.
    File { thumb: Option<Arc<Thumb>>, name: String },
    /// Only the picture.
    Small(Option<Arc<Thumb>>),
    /// A button with words.
    Chip(&'static str),
    /// A place for files, and whether some are being dragged over it.
    Drop { over: bool, title: &'static str, more: &'static str },
    /// How many files wait.
    Count(usize),
    /// Nothing to see, but it can be pressed.
    Area,
}

/// Premultiplied BGRA, in its own shape.
#[derive(Debug, PartialEq)]
pub struct Thumb { pub size: (u32, u32), pub pixels: Vec<u8> }
pub type Thumbs = HashMap<String, Arc<Thumb>>;
/// The most a picture of a file takes, in both directions.
pub const THUMB: f32 = 66.;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub part: Part,
    /// Left, top, width and height.
    pub area: [f32; 4],
    pub look: Look,
    /// What a screen reader says.
    pub label: String,
    pub help: &'static str,
    pub state: State,
    pub disabled: bool,
}
impl Item {
    fn new(part: Part, area: [f32; 4], look: Look, label: impl Into<String>) -> Self { Self { part, area, look, label: label.into(), help: "", state: State::None, disabled: false } }
    fn plain(area: [f32; 4], look: Look) -> Self { Self::new(Part::None, area, look, "") }
    /// Can be pressed, dragged or reached with the keyboard.
    pub fn active(&self) -> bool { !matches!(self.part, Part::None | Part::Said(_)) && !self.disabled }
    pub fn role(&self) -> Role {
        match (self.part, &self.state) { (Part::Said(_), _) => Role::Label, (Part::Seek, _) => Role::Slider, (_, State::On(_)) => Role::Switch, (_, State::Chosen(_)) => Role::Tab, _ => Role::Button }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool { let [l, t, w, h] = self.area; x >= l && x < l + w && y >= t && y < t + h }
    /// Where the parts are the same, only the changed pictures need drawing again.
    pub fn same_place(&self, o: &Self) -> bool { self.part == o.part && self.area == o.area }
    pub fn same_look(&self, o: &Self) -> bool { self.look == o.look && self.disabled == o.disabled }
}

/// Things to show, their width and their height.
pub type Page = (Vec<Item>, f32, f32);

fn text(text: &str, font: Font, px: f32, ink: Ink) -> Look { Look::Text { text: text.into(), font, px, ink, right: false } }
fn named(m: &Media) -> String { if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) } }

/// The closed notch. `room` is the most width that the bar leaves for it, and `slim` says that there is no bar.
pub fn closed(g: &Gfx, body: f32, s: &Status, files: usize, room: f32, slim: bool) -> Page {
    let whole = |w, h, label: String| Item { help: "Opens the notch", ..Item::new(Part::Open, [0., 0., w, h], Look::Area, label) };
    let Some(m) = s.media.as_ref().filter(|_| !slim) else {
        let [w, h] = if slim { SLIM } else { IDLE };
        let w = if slim { w } else { w.min(room.max(60.)) };
        let label = match files { 0 => "Notch".into(), 1 => "Notch, 1 file".into(), n => format!("Notch, {n} files") };
        let mut v = vec![whole(w, h, label)];
        if files > 0 && !slim { v.insert(0, Item::plain([(w - 60.) / 2., 0., 60., h], Look::Count(files))) }
        return (v, w, h);
    };
    const LEFT: f32 = 8.;
    const RIGHT: f32 = 14.;
    let of = |t: &str, f| if t.is_empty() { 0. } else { g.text_width(t, f, body) + 1. };
    let (from, after) = (LEFT + COVER + 8., 14. + WAVE + RIGHT);
    let space = (room - from - after).max(0.);
    let mut title = of(&m.title, Font::Bold).min(TITLE).min(space);
    let mut artist = of(&m.artist, Font::Text).min(ARTIST).min((space - title - 7.).max(0.));
    // A few letters say nothing.
    if artist < 34. && artist < of(&m.artist, Font::Text) { artist = 0. }
    if title < 34. && title < of(&m.title, Font::Bold) { (title, artist) = (0., 0.) }
    let words = title + if artist > 0. { artist + 7. } else { 0. };
    let w = ((from + words + after) / 2.).ceil() * 2.;
    let label = format!("{} {}", if m.playing { "Playing" } else { "Paused" }, named(m));
    let mut v = vec![Item::plain([LEFT, (HIGH - COVER) / 2., COVER, COVER], Look::Cover(m.cover.clone()))];
    if title > 0. { v.push(Item::plain([from, 0., title, HIGH], text(&m.title, Font::Bold, body, Ink::Strong))) }
    if artist > 0. { v.push(Item::plain([from + title + 7., 0., artist, HIGH], text(&m.artist, Font::Text, body, Ink::Quiet))) }
    let colour = m.cover.as_ref().and_then(|c| shell_core::tint::main_colour(&c.pixels));
    v.push(Item::plain([w - RIGHT - WAVE, (HIGH - WAVE) / 2., WAVE, WAVE], Look::Wave { on: m.playing, colour }));
    v.push(whole(w, HIGH, label));
    (v, w, HIGH)
}

const DRAG: &str = "Drag or click";

/// Something that just happened. `shot` is the picture of a new screenshot.
pub fn news(g: &Gfx, body: f32, n: &News, shot: Option<Arc<Thumb>>) -> Page {
    let (icon, ink, what, aside) = match n {
        News::Charging(p) => ("\u{E945}", Ink::Accent, "Charging".to_string(), Look::Battery { percent: *p, plugged_in: true, ink: Ink::Accent }),
        News::Low(p) => ("\u{E7BA}", Ink::Alert, "Battery low".into(), Look::Battery { percent: *p, plugged_in: false, ink: Ink::Alert }),
        News::Headphones(name) => ("\u{E7F6}", Ink::Accent, name.clone(), Look::Text { text: "Connected".into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Shot => ("", Ink::Accent, "Screenshot".into(), Look::Text { text: DRAG.into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
    };
    let said = match n { News::Charging(p) => format!("Charging, {p}%"), News::Low(p) => format!("Battery low, {p}%"), News::Headphones(name) => format!("{name} connected"), News::Shot => "New screenshot".into() };
    let name = (g.text_width(&what, Font::Bold, body) + 2.).min(190.);
    let end = match n { News::Headphones(_) => g.text_width("Connected", Font::Text, body) + 2., News::Shot => g.text_width(DRAG, Font::Text, body) + 2., _ => 74. };
    let w = ((40. + name + 34. + end + 16.) / 2.).ceil().max(118.) * 2.;
    let v = vec![
        if *n == News::Shot { Item::plain([8., 7., 28., 24.], Look::Small(shot)) } else { Item::plain([12., (HIGH - 20.) / 2., 20., 20.], Look::Icon(icon, 15., ink)) },
        Item { state: State::Live, ..Item::new(Part::Said(0), [40., 0., name, HIGH], text(&what, Font::Bold, body, Ink::Strong), said) },
        Item::plain([w - 16. - end, 0., end, HIGH], aside),
        Item { help: "Opens the notch", ..Item::new(Part::Open, [0., 0., w, HIGH], Look::Area, "Notch") },
    ];
    (v, w, HIGH)
}

/// Everything the open notch depends on.
pub struct Facts<'a> {
    pub status: &'a Status,
    /// Where in the track the user just went, in percent, until the player says so too.
    pub held: Option<u8>,
    /// Milliseconds since 1970.
    pub now: i64,
    /// The look of the other pieces.
    pub dark: bool,
}

impl Facts<'_> {
    /// Music at the left, and the battery and switches at the right.
    pub fn home(&self) -> Page {
        const X: f32 = 170.;
        const WIDE: f32 = 214.;
        const LINE: f32 = 405.;
        let ([w, h], s) = ([HOME[0] - RAIL, HOME[1]], self.status);
        let side = h - 2. * PAD;
        let mut v = vec![];
        let cover = [PAD, PAD, side, side];
        match &s.media {
            Some(m) => {
                v.push(Item::plain(cover, Look::Cover(m.cover.clone())));
                v.push(Item::new(Part::Said(0), [X, 18., WIDE, 24.], text(&m.title, Font::Title, 17., Ink::Strong), named(m)));
                v.push(Item::plain([X, 42., WIDE, 20.], text(&m.artist, Font::Text, 13., Ink::Quiet)));
                if let Some(t) = m.time {
                    let part = self.held.map_or_else(|| t.part(m.playing, self.now), |h| h as f32 / 100.);
                    let at = (t.length as f32 * part) as i64;
                    let look = Look::Progress { part, past: clock(at), left: format!("-{}", clock((t.length / 1000 - at / 1000) * 1000)), handle: m.seek };
                    let area = [X - HANDLE, 66., WIDE + 2. * HANDLE, 38.];
                    let shown = format!("{} of {}", clock(at), clock(t.length));
                    v.push(if m.seek { Item { state: State::Range { now: (part * 100.) as f64, min: 0., max: 100., step: 2., shown }, ..Item::new(Part::Seek, area, look, "Position") } } else { Item::new(Part::Said(1), area, look, shown) });
                }
                // Without a position there is more room.
                let y = if m.time.is_some() { 112. } else { 92. };
                let play = if m.playing { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Play") };
                for (part, icon, name, x, can) in [(Part::Previous, "\u{E892}", "Previous track", 35., m.previous), (Part::Next, "\u{E893}", "Next track", WIDE - 35. - 36., m.next)] {
                    v.push(Item { disabled: !can, ..Item::new(part, [X + x, y + 2., 36., 36.], Look::Icon(icon, 17., Ink::Strong), name) });
                }
                v.insert(v.len() - 1, Item::new(Part::Play, [X + WIDE / 2. - 20., y, 40., 40.], Look::Round(play.0), play.1));
            }
            None => {
                v.push(Item::plain(cover, Look::Cover(None)));
                v.push(Item::new(Part::Said(0), [X, 50., WIDE, 24.], text("Nothing is playing", Font::Title, 17., Ink::Strong), "Nothing is playing"));
                let more = "Play music or a video in any app, and it shows up here.";
                v.push(Item::new(Part::Said(1), [X, 78., WIDE, 40.], Look::Lines(more.into()), more));
            }
        }
        v.push(Item::plain([LINE, PAD, 1., side], Look::Line));

        let (x, wide) = (LINE + 20., w - PAD - LINE - 20.);
        if let Some(b) = s.battery {
            let ink = if b.plugged_in { Ink::Accent } else if b.percent <= 20 { Ink::Alert } else { Ink::Strong };
            v.push(Item { help: "Opens Windows settings", ..Item::new(Part::Battery, [x - 8., 14., 108., 28.], Look::Battery { percent: b.percent, plugged_in: b.plugged_in, ink }, format!("Battery {}%{}", b.percent, if b.plugged_in { ", plugged in" } else { "" })) });
        }
        v.push(Item::new(Part::Settings, [x + wide - 28., 14., 32., 28.], Look::Icon("\u{E713}", 15., Ink::Quiet), "Settings"));

        let mut tiles = vec![];
        let radio = |part, icon, name, r: Radio| Item { state: State::On(r.on), disabled: r.locked, ..Item::new(part, [0.; 4], Look::Tile { icon, name, on: r.on }, format!("{name}{}", if r.changing { ", changing" } else if r.locked { ", unavailable" } else { "" })) };
        if let Some(r) = s.wifi { tiles.push(radio(Part::Wifi, "\u{E701}", "Wi-Fi", r)) }
        if let Some(r) = s.bluetooth { tiles.push(radio(Part::Bluetooth, "\u{E702}", "Bluetooth", r)) }
        let mut switch = |part, icon, name, on| tiles.push(Item { state: State::On(on), ..Item::new(part, [0.; 4], Look::Tile { icon, name, on }, name) });
        if let Some(v) = s.volume { switch(Part::Mute, if v.muted { "\u{E74F}" } else { "\u{E767}" }, "Mute", v.muted) }
        switch(Part::Dark, "\u{E708}", "Dark look", self.dark);
        const GAP: f32 = 8.;
        let (n, top) = (tiles.len(), 48.);
        let rows = n.div_ceil(2);
        let tall = (h - PAD - top - GAP * (rows - 1) as f32) / rows as f32;
        for (i, mut t) in tiles.into_iter().enumerate() {
            // An odd one gets the whole row.
            let one = if i + 1 == n && n % 2 == 1 { wide } else { (wide - GAP) / 2. };
            t.area = [x + (i % 2) as f32 * (one + GAP), top + (i / 2) as f32 * (tall + GAP), one, tall];
            v.push(t);
        }
        beside_rail(v, Part::Home)
    }
}

/// The page at the right of the buttons for the pages.
fn beside_rail(mut v: Vec<Item>, on: Part) -> Page {
    for i in &mut v { i.area[0] += RAIL }
    for (n, (part, icon, name)) in [(Part::Home, "\u{E80F}", "Home"), (Part::Files, "\u{E8B7}", "Files")].into_iter().enumerate() {
        v.insert(n, Item { state: State::Chosen(part == on), ..Item::new(part, [14., PAD + n as f32 * 40., 34., 34.], Look::Tab { icon, on: part == on }, name) });
    }
    (v, HOME[0], HOME[1])
}

/// Files that wait to be dragged somewhere.
pub struct Waiting<'a> {
    pub shelf: &'a Shelf,
    pub thumbs: &'a Thumbs,
    /// The first one that is shown.
    pub first: usize,
    /// Files are being dragged over the notch.
    pub over: bool,
    /// New screenshots come by themselves.
    pub shots: bool,
}

/// This many files are shown at once. With more, buttons lead to the others.
const FIT: usize = 6;
pub const FIT_MORE: usize = 5;

impl Waiting<'_> {
    pub fn page(&self) -> Page {
        const WIDE: f32 = HOME[0] - RAIL - 2. * PAD;
        const TILE: [f32; 2] = [86., 108.];
        const GAP: f32 = 8.;
        let n = self.shelf.len();
        if self.over || n == 0 {
            let (title, more) = if self.over { ("Let go to keep them here", "The files stay where they are on your PC.") } else { ("Drop files here", if self.shots { "They wait here until you drag them somewhere else. New screenshots show up by themselves." } else { "They wait here until you drag them somewhere else." }) };
            return beside_rail(vec![Item { state: if self.over { State::Live } else { State::None }, ..Item::new(Part::Said(0), [PAD, PAD, WIDE, HOME[1] - 2. * PAD], Look::Drop { over: self.over, title, more }, format!("{title}. {more}")) }], Part::Files);
        }
        let count = if n == 1 { "1 file".into() } else { format!("{n} files") };
        let mut v = vec![Item::new(Part::Said(0), [PAD, 14., 180., 26.], text(&count, Font::Title, 15., Ink::Strong), count.clone())];
        let right = PAD + WIDE;
        if n > 1 { v.push(Item { help: "Copies all files. Drag it to use them all somewhere else", ..Item::new(Part::All, [right - 64. - 8. - 124., 14., 124., 26.], Look::Chip("Drag or copy all"), "Copy all") }) }
        v.push(Item { help: "The files stay where they are on this PC", ..Item::new(Part::Clear, [right - 64., 14., 64., 26.], Look::Chip("Clear"), "Clear") });
        let fit = if n > FIT { FIT_MORE } else { FIT };
        let shown = window(self.first, n, fit);
        let left = if n > FIT { PAD + (WIDE - fit as f32 * (TILE[0] + GAP) + GAP) / 2. } else { PAD };
        if n > FIT { v.push(Item { disabled: shown.start == 0, ..Item::new(Part::Earlier, [PAD, 80., 32., 32.], Look::Icon("\u{E76B}", 13., Ink::Strong), "Newer files") }) }
        for (at, i) in shown.clone().enumerate() {
            let e = &self.shelf.all()[i];
            v.push(Item { help: "Opens it. Drag it to use it somewhere else", ..Item::new(Part::File(i as u8), [left + at as f32 * (TILE[0] + GAP), 48., TILE[0], TILE[1]], Look::File { thumb: self.thumbs.get(&e.path).cloned(), name: short(e.name()) }, e.name()) });
        }
        if n > FIT { v.push(Item { disabled: shown.end == n, ..Item::new(Part::Later, [right - 32., 80., 32., 32.], Look::Icon("\u{E76C}", 13., Ink::Strong), "Older files") }) }
        beside_rail(v, Part::Files)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use platform::status::{Battery, Volume};
    use shell_core::track::Time;

    pub fn laptop() -> Status {
        let on = Radio { on: true, ..Default::default() };
        let media = Media { title: "Low Water".into(), artist: "The Tidelines".into(), playing: true, previous: true, next: true, seek: true, time: Some(Time { at: 76_000, length: 214_000, seen: 0, rate: 1000 }), ..Default::default() };
        Status { battery: Some(Battery { percent: 79, plugged_in: false }), volume: Some(Volume { percent: 38, muted: false }), wifi: Some(on), bluetooth: Some(Radio { on: false, ..on }), media: Some(media), ..Default::default() }
    }
    fn overlap(a: [f32; 4], b: [f32; 4]) -> bool { a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3] }

    #[test]
    fn everything_fits_on_the_open_notch() {
        let full = laptop();
        let states = [
            full.clone(), Status::default(), Status { media: None, ..full.clone() }, Status { wifi: None, ..full.clone() }, Status { wifi: None, bluetooth: None, volume: None, ..full.clone() },
            Status { media: full.media.clone().map(|m| Media { time: None, seek: false, ..m }), battery: None, ..full.clone() },
        ];
        for s in &states {
            fits(Facts { status: s, held: None, now: 0, dark: true }.home());
        }
        for (n, first) in [(0, 0), (1, 0), (6, 0), (7, 0), (7, 9), (30, 12)] {
            let mut shelf = Shelf::default();
            shelf.add(&(0..n).map(|i| format!(r"C:\a\{i}.txt")).collect::<Vec<_>>());
            for over in [false, true] { fits(Waiting { shelf: &shelf, thumbs: &Thumbs::new(), first, over, shots: over }.page()) }
        }
    }
    fn fits((v, w, h): Page) {
        {
            for (n, i) in v.iter().enumerate() {
                let [x, y, iw, ih] = i.area;
                assert!(x >= 0. && y >= 0. && x + iw <= w && y + ih <= h && iw > 0. && ih > 0., "{:?} {:?}", i.part, i.area);
                assert!(i.part == Part::None || !i.label.is_empty(), "{:?} has no name", i.part);
                for o in &v[n + 1..] { assert!(!(i.active() && o.active() && overlap(i.area, o.area)), "{:?} and {:?}", i.part, o.part) }
            }
            let mut ids: Vec<u64> = v.iter().filter(|i| i.part != Part::None).map(|i| i.part.id()).collect();
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert!(ids.len() == n && ids[0] > 0);
        }
    }
    #[test]
    fn it_follows_the_keyboard_from_left_to_right() {
        let s = laptop();
        let (v, ..) = Facts { status: &s, held: None, now: 0, dark: true }.home();
        assert_eq!(v.iter().filter(|i| i.active()).map(|i| i.part).collect::<Vec<_>>(), [Part::Home, Part::Files, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Battery, Part::Settings, Part::Wifi, Part::Bluetooth, Part::Mute, Part::Dark]);
    }
    /// Part of a test that has graphics.
    pub fn the_closed_notch_keeps_to_its_room(g: &Gfx) {
        let mut s = laptop();
        s.media.as_mut().unwrap().title = "A Very Long Title That Goes On And On Until The End".into();
        for room in [1000., 300., 200., 120.] {
            let (v, w, h) = closed(g, 13., &s, 0, room, false);
            // The cover and the sign beside it are the least there can be.
            assert!(w <= room.max(86.) + 1. && h == HIGH, "{room}: {w}");
            assert!(v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01));
            assert_eq!(v.iter().filter(|i| i.active()).count(), 1);
        }
        assert_eq!(closed(g, 13., &s, 3, 1000., true).2, SLIM[1]);
        assert_eq!(closed(g, 13., &Status::default(), 3, 1000., false).2, IDLE[1]);
    }
}
