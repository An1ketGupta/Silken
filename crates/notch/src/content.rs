//! What the notch says and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
use platform::access::{Role, State};
use platform::gfx::{Font, Gfx};
use platform::radio::Radio;
use platform::status::{Cover, Media, Status};
use shell_core::agents::{Agents, Link, State as Doing};
use shell_core::calendar::{ago, long_ago};
use shell_core::clips::{Clips, preview};
use shell_core::edit::Line;
use shell_core::notch::News;
use shell_core::shelf::{Shelf, short, window};
use shell_core::timer::{LENGTHS, Times, down};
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
    Home, Files, Clips, Timer, Agents,
    /// A file, by its place among them.
    File(u8),
    /// All files at once.
    All,
    Clear, Earlier, Later,
    /// The field that finds copied texts.
    Search,
    /// A copied text and its pin, by its place among them.
    Clip(u16), Pin(u16),
    /// Starts keeping what is copied.
    TurnOn,
    /// The focus timer, and how many minutes it takes.
    Focus, FocusReset, Minutes(u8), Shorter, Longer,
    /// The stopwatch.
    Watch, WatchReset,
    /// Tells Claude Code about us. Then the answers to what it asks, and the window it runs in.
    Connect, Allow, Deny, Show,
    /// One of its sessions, by its place among them.
    Session(u8),
    Seek, Previous, Play, Next, Wifi, Bluetooth, Mute, Dark, Battery, Settings,
}
const SINGLE: [Part; 32] = [Part::Agents, Part::Connect, Part::Allow, Part::Deny, Part::Show, Part::Clips, Part::Timer, Part::Search, Part::TurnOn, Part::Focus, Part::FocusReset, Part::Shorter, Part::Longer, Part::Watch, Part::WatchReset, Part::Home, Part::Files, Part::All, Part::Clear, Part::Earlier, Part::Later, Part::Open, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Wifi, Part::Bluetooth, Part::Mute, Part::Dark, Part::Battery, Part::Settings];
impl Part {
    /// For assistive tools.
    pub fn id(self) -> u64 { match self { Self::Said(i) => 100 + i as u64, Self::File(i) => 200 + i as u64, Self::Session(i) => 700 + i as u64, Self::Minutes(i) => 500 + i as u64, Self::Clip(i) => 1000 + (i as u64).min(3999), Self::Pin(i) => 5000 + (i as u64).min(3999), _ => SINGLE.iter().position(|p| *p == self).map_or(0, |i| i as u64 + 1) } }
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
    /// A button with words, filled if it is chosen or the main one.
    Chip(&'static str, bool),
    /// Finds copied texts. `typing` says that it has the keyboard.
    Search { line: Line, typing: bool },
    /// The beginning of a copied text, and how long ago that was. Its pin is part of it.
    Clip { text: String, ago: String, pinned: bool },
    /// A place for files, and whether some are being dragged over it.
    Drop { over: bool, icon: &'static str, title: &'static str, more: &'static str },
    /// What Claude Code asks for, on a card.
    Asked(String),
    /// One of its sessions: its project, and what it does.
    Session { name: String, says: String, ink: Ink },
    /// A sign and a few letters in the middle.
    Count { icon: &'static str, text: String, ink: Ink },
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
        match (self.part, &self.state) { (Part::Said(_), _) => Role::Label, (Part::Seek, _) => Role::Slider, (Part::Search, _) => Role::SearchInput, (_, State::On(_)) => Role::Switch, (_, State::Chosen(_)) => Role::Tab, _ => Role::Button }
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

/// What a running timer says on the closed notch: a few letters, the same in words, and whether it is moving.
pub type Clock = Option<(String, String, bool)>;
const WATCH: &str = "\u{E916}";
const AGENT: &str = "\u{E99A}";
const WAITS: &str = "Claude waits";

/// The closed notch. `room` is the most width that the bar leaves for it, and `slim` says that there is no bar.
/// Before the time come the number of files and of things that Claude Code waits for.
pub fn closed(g: &Gfx, body: f32, s: &Status, [files, waits]: [usize; 2], time: &Clock, room: f32, slim: bool) -> Page {
    // Someone who waits matters more than the time.
    let asked = (waits > 0).then(|| (WAITS.to_string(), "Claude Code waits for you".to_string(), true));
    let (time, sign) = if asked.is_some() { (&asked, AGENT) } else { (time, WATCH) };
    let whole = |w, h, label: String| Item { help: "Opens the notch", ..Item::new(Part::Open, [0., 0., w, h], Look::Area, label) };
    let Some(m) = s.media.as_ref().filter(|_| !slim) else {
        let [w, h] = if slim { SLIM } else { IDLE };
        let w = if slim { w } else { w.min(room.max(60.)) };
        let label = match files { 0 => "Notch".into(), 1 => "Notch, 1 file".into(), n => format!("Notch, {n} files") };
        let label = match time { Some(t) => format!("{label}, {}", t.1), None => label };
        let mut v = vec![whole(w, h, label)];
        // Time doesn't wait, but files do.
        let count = match time { Some((text, _, runs)) => Some((sign, text.clone(), if *runs { Ink::Strong } else { Ink::Quiet })), None => (files > 0).then(|| ("\u{E8B7}", files.to_string(), Ink::Strong)) };
        if let Some((icon, text, ink)) = count.filter(|_| !slim) { v.insert(0, Item::plain([0., 0., w, h], Look::Count { icon, text, ink })) }
        return (v, w, h);
    };
    const LEFT: f32 = 8.;
    const RIGHT: f32 = 14.;
    let of = |t: &str, f| if t.is_empty() { 0. } else { g.text_width(t, f, body) + 1. };
    let (from, end) = (LEFT + COVER + 8., 14. + WAVE + RIGHT);
    // The time takes the place of the artist. In steps, so the notch doesn't move with each digit.
    let clock = time.as_ref().map(|t| (t, (g.text_width(&t.0, Font::Bold, body) / 8.).ceil() * 8.)).filter(|c| from + c.1 + 10. + end <= room);
    let after = end + clock.map_or(0., |c| c.1 + 10.);
    let space = (room - from - after).max(0.);
    let mut title = of(&m.title, Font::Bold).min(TITLE).min(space);
    let mut artist = of(&m.artist, Font::Text).min(ARTIST).min((space - title - 7.).max(0.));
    // A few letters say nothing.
    if clock.is_some() || artist < 34. && artist < of(&m.artist, Font::Text) { artist = 0. }
    if title < 34. && title < of(&m.title, Font::Bold) { (title, artist) = (0., 0.) }
    let words = title + if artist > 0. { artist + 7. } else { 0. };
    let w = ((from + words + after) / 2.).ceil() * 2.;
    let label = format!("{} {}{}", if m.playing { "Playing" } else { "Paused" }, named(m), time.as_ref().map_or(String::new(), |t| format!(". {}", t.1)));
    let mut v = vec![Item::plain([LEFT, (HIGH - COVER) / 2., COVER, COVER], Look::Cover(m.cover.clone()))];
    if title > 0. { v.push(Item::plain([from, 0., title, HIGH], text(&m.title, Font::Bold, body, Ink::Strong))) }
    if artist > 0. { v.push(Item::plain([from + title + 7., 0., artist, HIGH], text(&m.artist, Font::Text, body, Ink::Quiet))) }
    if let Some(((text, _, runs), wide)) = clock { v.push(Item::plain([w - end - wide, 0., wide, HIGH], Look::Text { text: text.clone(), font: Font::Bold, px: body, ink: if *runs { Ink::Accent } else { Ink::Quiet }, right: true })) }
    let colour = m.cover.as_ref().and_then(|c| shell_core::tint::main_colour(&c.pixels));
    v.push(Item::plain([w - RIGHT - WAVE, (HIGH - WAVE) / 2., WAVE, WAVE], Look::Wave { on: m.playing, colour }));
    v.push(whole(w, HIGH, label));
    (v, w, HIGH)
}

const DRAG: &str = "Drag or click";
const FINISHED: &str = "Claude is done";
fn minutes(n: i64) -> String { format!("{n} minute{}", if n == 1 { "" } else { "s" }) }

/// Something that just happened. `shot` is the picture of a new screenshot.
pub fn news(g: &Gfx, body: f32, n: &News, shot: Option<Arc<Thumb>>) -> Page {
    let (icon, ink, what, aside) = match n {
        News::Charging(p) => ("\u{E945}", Ink::Accent, "Charging".to_string(), Look::Battery { percent: *p, plugged_in: true, ink: Ink::Accent }),
        News::Low(p) => ("\u{E7BA}", Ink::Alert, "Battery low".into(), Look::Battery { percent: *p, plugged_in: false, ink: Ink::Alert }),
        News::Headphones(name) => ("\u{E7F6}", Ink::Accent, name.clone(), Look::Text { text: "Connected".into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Time(n) => (WATCH, Ink::Accent, "Time's up".into(), Look::Text { text: format!("{n} min"), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Waits(p) => (AGENT, Ink::Accent, p.clone(), Look::Text { text: WAITS.into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Finished(p) => (AGENT, Ink::Accent, p.clone(), Look::Text { text: FINISHED.into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Copied => ("\u{E73E}", Ink::Accent, "Copied".into(), Look::Area),
        News::Shot => ("", Ink::Accent, "Screenshot".into(), Look::Text { text: DRAG.into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
    };
    let said = match n { News::Charging(p) => format!("Charging, {p}%"), News::Low(p) => format!("Battery low, {p}%"), News::Headphones(name) => format!("{name} connected"), News::Shot => "New screenshot".into(), News::Time(n) => format!("Time's up after {}", minutes(*n)), News::Copied => "Copied".into(), News::Waits(p) => format!("Claude Code waits for you in {p}"), News::Finished(p) => format!("Claude Code is done in {p}") };
    let name = (g.text_width(&what, Font::Bold, body) + 2.).min(190.);
    let end = match n { News::Headphones(_) => g.text_width("Connected", Font::Text, body) + 2., News::Shot => g.text_width(DRAG, Font::Text, body) + 2., News::Copied => 1., News::Waits(_) => g.text_width(WAITS, Font::Text, body) + 2., News::Finished(_) => g.text_width(FINISHED, Font::Text, body) + 2., News::Time(n) => g.text_width(&format!("{n} min"), Font::Text, body) + 2., _ => 74. };
    let w = ((40. + name + 34. + end + 16.) / 2.).ceil().max(if *n == News::Copied { 62. } else { 118. }) * 2.;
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
    for (n, (part, icon, name)) in [(Part::Home, "\u{E80F}", "Home"), (Part::Files, "\u{E8B7}", "Files"), (Part::Clips, "\u{E77F}", "Clipboard"), (Part::Timer, WATCH, "Timer"), (Part::Agents, AGENT, "Claude Code")].into_iter().enumerate() {
        v.insert(n, Item { state: State::Chosen(part == on), ..Item::new(part, [14., 11. + n as f32 * 30., 34., 30.], Look::Tab { icon, on: part == on }, name) });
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
            return beside_rail(vec![Item { state: if self.over { State::Live } else { State::None }, ..Item::new(Part::Said(0), [PAD, PAD, WIDE, HOME[1] - 2. * PAD], Look::Drop { over: self.over, icon: "\u{E896}", title, more }, format!("{title}. {more}")) }], Part::Files);
        }
        let count = if n == 1 { "1 file".into() } else { format!("{n} files") };
        let mut v = vec![Item::new(Part::Said(0), [PAD, 14., 180., 26.], text(&count, Font::Title, 15., Ink::Strong), count.clone())];
        let right = PAD + WIDE;
        if n > 1 { v.push(Item { help: "Copies all files. Drag it to use them all somewhere else", ..Item::new(Part::All, [right - 64. - 8. - 124., 14., 124., 26.], Look::Chip("Drag or copy all", false), "Copy all") }) }
        v.push(Item { help: "The files stay where they are on this PC", ..Item::new(Part::Clear, [right - 64., 14., 64., 26.], Look::Chip("Clear", false), "Clear") });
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

/// Texts that were copied.
pub struct Copied<'a> {
    pub clips: &'a Clips,
    /// Which of them fit what is typed, in the order they are shown.
    pub found: &'a [usize],
    /// The first one that is shown.
    pub first: usize,
    pub line: &'a Line,
    /// The field has the keyboard.
    pub typing: bool,
    /// The user wants copied texts to be kept.
    pub on: bool,
    /// Milliseconds since 1970.
    pub now: i64,
}
pub const CLIPS: usize = 4;
const FIND: &str = "Find a copied text";
/// The field's area without the rail, and where its text begins and ends inside.
const FIELD: [f32; 4] = [PAD, 14., 300., 28.];
pub const FIELD_TEXT: [f32; 2] = [32., 12.];
pub const FIELD_WIDE: f32 = FIELD[2] - FIELD_TEXT[0] - FIELD_TEXT[1];

impl Copied<'_> {
    pub fn page(&self) -> Page {
        const WIDE: f32 = HOME[0] - RAIL - 2. * PAD;
        const GAP: f32 = 8.;
        const HIGH: f32 = 104.;
        let right = PAD + WIDE;
        if !self.on {
            let (title, more) = ("Keep what you copy", "The last texts you copied, to find and copy again. They stay in this PC's memory until you exit, and are never saved or sent. What apps mark as private, as most password managers do, is left out.");
            return beside_rail(vec![
                Item::new(Part::Said(0), [PAD, 20., WIDE, 26.], text(title, Font::Title, 17., Ink::Strong), title),
                Item::new(Part::Said(1), [PAD, 50., 470., 56.], Look::Lines(more.into()), more),
                Item { help: "Keeps the texts you copy from now on", ..Item::new(Part::TurnOn, [PAD, 118., 92., 30.], Look::Chip("Turn on", true), "Turn on") },
            ], Part::Clips);
        }
        if self.clips.is_empty() {
            let (title, more) = ("Copy some text", "The last 50 texts show up here, except those that apps mark as private.");
            return beside_rail(vec![Item::new(Part::Said(0), [PAD, PAD, WIDE, HOME[1] - 2. * PAD], Look::Drop { over: false, icon: "\u{E77F}", title, more }, format!("{title}. {more}"))], Part::Clips);
        }
        let n = self.found.len();
        let mut v = vec![Item { state: State::Text { line: self.line.clone(), hint: FIND.into() }, ..Item::new(Part::Search, FIELD, Look::Search { line: self.line.clone(), typing: self.typing }, FIND) }];
        let count = if self.line.is_empty() { format!("{n} text{}", if n == 1 { "" } else { "s" }) } else if n == 0 { "Nothing found".into() } else { format!("{n} found") };
        v.push(Item { state: if self.line.is_empty() { State::None } else { State::Live }, ..Item::new(Part::Said(0), [PAD + 314., 14., 100., 28.], text(&count, Font::Text, 12., Ink::Quiet), count.clone()) });
        let shown = window(self.first, n, CLIPS);
        if n > CLIPS {
            for (part, icon, x, off, name) in [(Part::Earlier, "\u{E76B}", 136., shown.start == 0, "Newer texts"), (Part::Later, "\u{E76C}", 104., shown.end == n, "Older texts")] {
                v.push(Item { disabled: off, ..Item::new(part, [right - x, 14., 28., 28.], Look::Icon(icon, 12., Ink::Strong), name) });
            }
        }
        // While only some are shown, it wouldn't be clear which ones it means.
        if self.line.is_empty() { v.push(Item { disabled: !self.clips.can_clear(), help: "Forgets them, except pinned ones", ..Item::new(Part::Clear, [right - 64., 15., 64., 26.], Look::Chip("Clear", false), "Clear") }) }
        let wide = (WIDE - GAP * (CLIPS - 1) as f32) / CLIPS as f32;
        for (at, i) in shown.enumerate() {
            let Some(c) = self.clips.get(self.found[i]) else { continue };
            let (x, y) = (PAD + at as f32 * (wide + GAP), 52.);
            let (text, ago) = (preview(&c.text), ago((self.now - c.at) / 1000));
            let label = format!("{}, {ago}", text.replace('\n', " "));
            v.push(Item { help: "Copies it again", ..Item::new(Part::Clip(i as u16), [x, y, wide, HIGH], Look::Clip { text, ago, pinned: c.pinned }, label) });
            // The card shows it already.
            v.push(Item { state: State::On(c.pinned), help: "Pinned texts stay when others go", ..Item::new(Part::Pin(i as u16), [x + wide - 30., y + HIGH - 28., 26., 24.], Look::Area, "Pin") });
        }
        beside_rail(v, Part::Clips)
    }
}

/// The focus timer at the left, and the stopwatch at the right.
pub struct Clocks<'a> { pub times: &'a Times, /** The clock that the times use. */ pub now: i64 }

impl Clocks<'_> {
    pub fn page(&self) -> Page {
        const WIDE: f32 = 256.;
        const X: [f32; 2] = [PAD, 320.];
        let (f, w) = (&self.times.focus, &self.times.watch);
        let mut v = vec![];
        let mut half = |x: f32, name: &'static str, over: bool, time: String, said: String, runs: bool, reset: bool, parts: [Part; 2]| {
            let title = if over { "Time's up" } else { name };
            v.push(Item { state: if over { State::Live } else { State::None }, ..Item::new(Part::Said(if x == PAD { 0 } else { 2 }), [x, 16., 150., 20.], text(title, Font::Text, 13., if over { Ink::Accent } else { Ink::Quiet }), title) });
            v.push(Item::new(Part::Said(if x == PAD { 1 } else { 3 }), [x, 38., 156., 52.], text(&time, Font::Title, if time.len() > 5 { 32. } else { 40. }, Ink::Strong), said));
            let (icon, does) = if runs { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Start") };
            v.push(Item::new(parts[0], [x + WIDE - 40., 44., 40., 40.], Look::Round(icon), format!("{does} {}", name.to_lowercase())));
            if reset { v.push(Item::new(parts[1], [x + WIDE - 88., 46., 36., 36.], Look::Icon("\u{E72C}", 16., Ink::Strong), format!("Reset {}", name.to_lowercase()))) }
        };
        let left = f.left(self.now);
        half(X[0], "Focus timer", f.over(), down(left), format!("{} left", down(left)), f.runs(), f.started() && !f.over(), [Part::Focus, Part::FocusReset]);
        let time = w.time(self.now);
        half(X[1], "Stopwatch", false, clock(time), clock(time), w.runs(), w.started(), [Part::Watch, Part::WatchReset]);
        // Its length can only be chosen while it isn't on its way.
        let at = v.iter().position(|i| i.part == Part::Said(2)).unwrap_or(v.len());
        let more: Vec<Item> = if f.started() && !f.over() {
            let part = f.part(self.now);
            let look = Look::Progress { part, past: String::new(), left: format!("of {} min", f.length()), handle: false };
            vec![Item::new(Part::Said(4), [X[0] - HANDLE, 112., WIDE + 2. * HANDLE, 38.], look, format!("{}% done", (part * 100.) as i32))]
        } else {
            let mut m = vec![Item::new(Part::Shorter, [X[0], 118., 30., 28.], Look::Icon("\u{E738}", 12., Ink::Strong), "Shorter")];
            for (i, (n, name)) in LENGTHS.into_iter().zip(["5", "15", "25", "50"]).enumerate() {
                let on = f.length() == n;
                m.push(Item { state: State::Chosen(on), ..Item::new(Part::Minutes(n as u8), [X[0] + 36. + i as f32 * 47., 118., 43., 28.], Look::Chip(name, on), minutes(n)) });
            }
            m.push(Item::new(Part::Longer, [X[0] + WIDE - 30., 118., 30., 28.], Look::Icon("\u{E710}", 12., Ink::Strong), "Longer"));
            m
        };
        v.splice(at..at, more);
        let hint = "Both keep going while the notch is closed.";
        v.push(Item::new(Part::Said(5), [X[1], 122., WIDE, 20.], text(hint, Font::Text, 12., Ink::Quiet), hint));
        v.push(Item::plain([298., PAD, 1., HOME[1] - 2. * PAD], Look::Line));
        beside_rail(v, Part::Timer)
    }
}

/// What Claude Code does, and what it waits for.
pub struct Helpers<'a> {
    pub agents: &'a Agents,
    pub link: Link,
    /// What is asked has been in sight for a moment, so a click is meant for it.
    pub ready: bool,
    /// Milliseconds since 1970.
    pub now: i64,
}
/// The most sessions that are shown.
const ROWS: usize = 4;
/// What is asked, without the rail, and the space around the text inside.
const ASKED: [f32; 4] = [PAD, 44., HOME[0] - RAIL - 2. * PAD, 80.];
pub const ASKED_ROOM: [f32; 2] = [12., 8.];
pub const ASKED_TEXT: f32 = 12.;
/// All of it can be read, so it may be allowed.
fn legible(g: &Gfx, text: &str) -> bool { g.fits(text, Font::Text, ASKED_TEXT, ASKED[2] - 2. * ASKED_ROOM[0], ASKED[3] - 2. * ASKED_ROOM[1]) }

impl Helpers<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        const WIDE: f32 = HOME[0] - RAIL - 2. * PAD;
        let right = PAD + WIDE;
        let empty = |title: &'static str, more: &'static str| beside_rail(vec![Item::new(Part::Said(0), [PAD, PAD, WIDE, HOME[1] - 2. * PAD], Look::Drop { over: false, icon: AGENT, title, more }, format!("{title}. {more}"))], Part::Agents);
        if self.link != Link::On {
            let title = "Know when Claude Code waits";
            let wrong = matches!(self.link, Link::Failed | Link::Missing);
            let (more, button) = if self.link == Link::Missing { ("Claude Code wasn't found on this PC. Use it once, then connect it here.", "Try again") }
                else if self.link == Link::Failed { ("That didn't work. Claude Code's settings file can't be changed, or has something in it that isn't expected. It was left as it is.", "Try again") }
                else { ("When it asks for permission, you can answer here instead of going to its window. Connecting adds hooks to Claude Code's settings file. You can take them out again in our settings. Nothing leaves this PC.", "Connect") };
            return beside_rail(vec![
                Item::new(Part::Said(0), [PAD, 20., WIDE, 26.], text(title, Font::Title, 17., Ink::Strong), title),
                Item { state: if wrong { State::Live } else { State::None }, ..Item::new(Part::Said(1), [PAD, 50., 480., 56.], Look::Lines(more.into()), more) },
                Item { help: "Adds hooks to Claude Code's settings file", ..Item::new(Part::Connect, [PAD, 118., 92., 30.], Look::Chip(button, true), button) },
            ], Part::Agents);
        }
        let all = self.agents.waiting();
        if let Some(w) = all.first() {
            let (a, mut v) = (&w.ask, vec![]);
            let who = if all.len() > 1 { format!("{}, 1 of {}", w.project, all.len()) } else { w.project.clone() };
            v.push(Item { state: State::Live, ..Item::new(Part::Said(0), [PAD, 12., 330., 26.], text(&a.title, Font::Title, 16., Ink::Strong), a.title.clone()) });
            v.push(Item::new(Part::Said(1), [right - 210., 12., 210., 26.], Look::Text { text: who.clone(), font: Font::Text, px: 12., ink: Ink::Quiet, right: true }, format!("In {who}")));
            v.push(Item::new(Part::Said(2), ASKED, Look::Asked(a.text.clone()), if a.text.is_empty() { "No details".into() } else { a.text.clone() }));
            let mut x = PAD;
            let mut chip = |part, wide: f32, name, on, off, help| { v.push(Item { disabled: off, help, ..Item::new(part, [x, 132., wide, 28.], Look::Chip(name, on), name) }); x += wide + 8.; };
            let whole = a.yes_or_no && a.whole && legible(g, &a.text);
            if whole { chip(Part::Allow, 84., "Allow", true, !self.ready, "Only this once") }
            if a.yes_or_no { chip(Part::Deny, 84., "Deny", false, !self.ready, "Claude Code asks what to do instead") }
            if w.window != 0 { chip(Part::Show, 128., "Go to its window", false, false, "Answer there") }
            let hint = if !a.yes_or_no { "Answer this in Claude Code." } else if !whole { "It can't all be shown here, so allow it in Claude Code." } else { "" };
            if !hint.is_empty() { v.push(Item::new(Part::Said(3), [x + 4., 132., right - x - 4., 28.], text(hint, Font::Text, 12., Ink::Quiet), hint)) }
            return beside_rail(v, Part::Agents);
        }
        let all = self.agents.sessions();
        if all.is_empty() { return empty("Nothing is running", "Claude Code shows up here as soon as you send it something.") }
        let v = all.iter().take(ROWS).enumerate().map(|(i, s)| {
            let gone = (self.now - s.since) / 1000;
            let (says, ink) = match s.state { Doing::Works => ("Working".to_string(), Ink::Quiet), Doing::Needs => ("Waits for you in its window".into(), Ink::Accent), Doing::Done => (format!("Done, {}", long_ago(gone).to_lowercase()), Ink::Strong) };
            let label = format!("{}, {}", s.project, says);
            Item { disabled: s.window == 0, help: "Goes to its window", ..Item::new(Part::Session(i as u8), [PAD, 14. + i as f32 * 36., WIDE, 32.], Look::Session { name: s.project.clone(), says, ink }, label) }
        }).collect();
        beside_rail(v, Part::Agents)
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
            let mut clips = Clips::default();
            for i in 0..n { clips.add(format!("text {i}"), i) }
            for line in ["", "1", "none"] { fits(Copied { clips: &clips, found: &clips.find(line), first, line: &Line::new(line), typing: true, on: true, now: 0 }.page()) }
            for over in [false, true] { fits(Waiting { shelf: &shelf, thumbs: &Thumbs::new(), first, over, shots: over }.page()) }
        }
        let mut kept = Clips::default();
        kept.add("kept".into(), 0);
        kept.pin(0);
        assert!(Copied { clips: &kept, found: &[0], first: 0, line: &Line::default(), typing: false, on: true, now: 0 }.page().0.iter().any(|i| i.part == Part::Clear && i.disabled));
        fits(Copied { clips: &Clips::default(), found: &[], first: 0, line: &Line::default(), typing: false, on: false, now: 0 }.page());
        let mut t = Times::default();
        fits(Clocks { times: &t, now: 0 }.page());
        t.focus.toggle(0);
        t.watch.toggle(0);
        // Nothing that can be pressed may lie on a time of many digits.
        for now in [1000, 36_000_000] { fits(Clocks { times: &t, now }.page()) }
        t.focus.ring(i64::MAX / 2);
        fits(Clocks { times: &t, now: 0 }.page());
    }
    fn fits((v, w, h): Page) {
        {
            for (n, i) in v.iter().enumerate() {
                let [x, y, iw, ih] = i.area;
                assert!(x >= 0. && y >= 0. && x + iw <= w && y + ih <= h && iw > 0. && ih > 0., "{:?} {:?}", i.part, i.area);
                assert!(i.part == Part::None || !i.label.is_empty(), "{:?} has no name", i.part);
                // A pin lies on its card, and goes first under the pointer.
                for o in v[n + 1..].iter().filter(|o| !matches!(o.part, Part::Pin(_))) { assert!(!(i.active() && o.active() && overlap(i.area, o.area)), "{:?} and {:?}", i.part, o.part) }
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
        assert_eq!(v.iter().filter(|i| i.active()).map(|i| i.part).collect::<Vec<_>>(), [Part::Home, Part::Files, Part::Clips, Part::Timer, Part::Agents, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Battery, Part::Settings, Part::Wifi, Part::Bluetooth, Part::Mute, Part::Dark]);
    }
    pub fn hook(event: &str, session: &str, folder: &str, tool: &str, input: &str) -> shell_core::agents::Said {
        let s = shell_core::agents::read(&format!(r#"{{"session_id":"{session}","cwd":"C:/work/{folder}","hook_event_name":"{event}","tool_name":"{tool}","tool_input":{input}}}"#)).unwrap();
        shell_core::agents::Said { window: 1, ..s }
    }
    /// Part of a test that has graphics.
    pub fn only_what_shows_whole_can_be_allowed(g: &Gfx) {
        let ask = |tool: &str, input: &str| { let mut a = Agents::default(); a.hear(1, hook("PermissionRequest", "a", "garden", tool, input), 0); a };
        let page = |a: &Agents, ready| Helpers { agents: a, link: Link::On, ready, now: 0 }.page(g);
        let can = |a: &Agents, p: Part| page(a, true).0.iter().any(|i| i.part == p && i.active());
        let short = ask("Bash", r#"{"command":"npm test"}"#);
        assert!(can(&short, Part::Allow) && can(&short, Part::Deny) && can(&short, Part::Show));
        assert!(page(&short, false).0.iter().all(|i| !i.active() || !matches!(i.part, Part::Allow | Part::Deny)));
        for long in [format!(r#"{{"command":"{}"}}"#, "echo one two three; ".repeat(40)), format!(r#"{{"command":"{}"}}"#, "x".repeat(900)), format!(r#"{{"command":"ls{}rm x"}}"#, r"\n;".repeat(9))] {
            let a = ask("Bash", &long);
            assert!(!can(&a, Part::Allow) && can(&a, Part::Deny), "{long}");
        }
        let plan = ask("ExitPlanMode", "{}");
        assert!(!can(&plan, Part::Allow) && !can(&plan, Part::Deny) && can(&plan, Part::Show));
        for a in [&short, &plan, &ask("Bash", &format!(r#"{{"command":"{}"}}"#, "x".repeat(900)))] { for ready in [false, true] { fits(page(a, ready)) } }
        let mut many = Agents::default();
        fits(page(&many, true));
        for i in 0..7 { many.hear(i, hook(["UserPromptSubmit", "Stop", "Notification"][i as usize % 3], &i.to_string(), "garden", "", "0"), 0); }
        assert_eq!(page(&many, true).0.iter().filter(|i| matches!(i.part, Part::Session(_))).count(), ROWS);
        fits(page(&many, true));
        for link in [Link::Off, Link::Missing, Link::Failed] { fits(Helpers { agents: &many, link, ready: true, now: 0 }.page(g)) }
    }
    /// Part of a test that has graphics.
    pub fn the_closed_notch_keeps_to_its_room(g: &Gfx) {
        let mut s = laptop();
        s.media.as_mut().unwrap().title = "A Very Long Title That Goes On And On Until The End".into();
        for (room, time, waits) in [1000., 300., 200., 120.].into_iter().flat_map(|r| [(r, None, 0), (r, Some(("24 min".into(), "24 minutes left".into(), true)), 0), (r, None, 2)]) {
            let (v, w, h) = closed(g, 13., &s, [0, waits], &time, room, false);
            // The cover and the sign beside it are the least there can be.
            assert!(w <= room.max(86.) + 1. && h == HIGH, "{room}: {w}");
            assert!(v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01));
            assert_eq!(v.iter().filter(|i| i.active()).count(), 1);
        }
        assert_eq!(closed(g, 13., &s, [3, 1], &None, 1000., true).2, SLIM[1]);
        assert_eq!(closed(g, 13., &Status::default(), [3, 1], &None, 1000., false).2, IDLE[1]);
    }
}
