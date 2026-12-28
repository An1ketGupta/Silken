//! What the notch says and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
use platform::access::{Role, State};
use platform::gfx::{Font, Gfx};
use platform::status::{Cover, Media};
use shell_core::agents::{Agent, Agents, Link, Links, State as Doing};
use shell_core::calendar::{ago, long_ago};
use shell_core::clips::{Clips, preview};
use shell_core::edit::Line;
use shell_core::notch::News;
use shell_core::shelf::{Shelf, short, window};
use shell_core::timer::{LENGTHS, Times, down};
use shell_core::track::clock;
use ui::player::{self, Does};
pub use ui::player::HANDLE;
use std::collections::HashMap;
use std::sync::Arc;

/// The closed notch.
pub const HIGH: f32 = 38.;
/// One with nothing to show is hidden. This much of the top edge still feels the pointer.
pub const AWAY: f32 = 124.;
/// What is below the buttons for the pages, on each of them.
const BODY: [f32; 2] = player::WIDE;
/// The buttons for the pages.
pub const TOP: f32 = 36.;
/// The open notch, whatever it shows.
pub const MOST: [f32; 2] = [BODY[0], BODY[1] + TOP];
const PAD: f32 = 20.;
const COVER: f32 = 24.;
const WAVE: f32 = 16.;
/// The most a title and an artist take on the closed notch.
const TITLE: f32 = 176.;
const ARTIST: f32 = 96.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Decoration, which can't be reached.
    None,
    /// Text that is read out but can't be pressed. The number tells them apart.
    Said(u8),
    /// The whole closed notch, or the edge where it is hidden.
    Open,
    /// The pages.
    Music, Files, Clips, Timer, Agents,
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
    /// Tells Claude Code or Codex about us. Then the answers to what they ask, and the window they run in.
    Connect, ConnectCodex, Allow, Deny, Show,
    /// One of its sessions, by its place among them.
    Session(u8),
    /// Goes to the window or tab that plays.
    Source,
    /// Sends the notch away while this plays.
    Hide,
    Seek, Previous, Play, Next, Shuffle, Sound, Repeat,
}
const SINGLE: [Part; 32] = [Part::ConnectCodex, Part::Agents, Part::Connect, Part::Allow, Part::Deny, Part::Show, Part::Clips, Part::Timer, Part::Search, Part::TurnOn, Part::Focus, Part::FocusReset, Part::Shorter, Part::Longer, Part::Watch, Part::WatchReset, Part::Music, Part::Files, Part::All, Part::Clear, Part::Earlier, Part::Later, Part::Open, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Shuffle, Part::Sound, Part::Repeat, Part::Source, Part::Hide];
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
    /// Something on the card with what is playing.
    Player(player::Look),
    /// The number, then a small battery.
    Battery { percent: u8, ink: Ink },
    /// How much of the time is over, and how long it is.
    Progress { part: f32, of: String },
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
    /// What an agent asks for, on a card.
    Asked(String),
    /// One of the sessions: who it is, its project, what it did last or since when, and how things stand.
    Session { icon: &'static str, name: String, more: String, says: &'static str, ink: Ink },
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
    /// Paper and ink, on a card in the colours of a cover.
    pub tone: Option<player::Tone>,
}
impl Item {
    fn new(part: Part, area: [f32; 4], look: Look, label: impl Into<String>) -> Self { Self { part, area, look, label: label.into(), help: "", state: State::None, disabled: false, tone: None } }
    fn plain(area: [f32; 4], look: Look) -> Self { Self::new(Part::None, area, look, "") }
    /// Can be pressed, dragged or reached with the keyboard.
    pub fn active(&self) -> bool { !matches!(self.part, Part::None | Part::Said(_)) && !self.disabled }
    pub fn role(&self) -> Role {
        match (self.part, &self.state) { (Part::Said(_), _) => Role::Label, (Part::Seek, _) => Role::Slider, (Part::Search, _) => Role::SearchInput, (_, State::On(_)) => Role::Switch, (_, State::Chosen(_)) => Role::Tab, _ => Role::Button }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool { let [l, t, w, h] = self.area; x >= l && x < l + w && y >= t && y < t + h }
    /// Where the parts are the same, only the changed pictures need drawing again.
    pub fn same_place(&self, o: &Self) -> bool { self.part == o.part && self.area == o.area }
    pub fn same_look(&self, o: &Self) -> bool { self.look == o.look && self.disabled == o.disabled && self.tone == o.tone }
}

/// Things to show, their width and their height.
pub type Page = (Vec<Item>, f32, f32);

fn text(text: &str, font: Font, px: f32, ink: Ink) -> Look { Look::Text { text: text.into(), font, px, ink, right: false } }
fn named(m: &Media) -> String { if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) } }

/// What a running timer says on the closed notch: a few letters, the same in words, and whether it is moving.
pub type Clock = Option<(String, String, bool)>;
const WATCH: &str = "\u{E916}";
const AGENT: &str = "\u{E99A}";
/// Tells them apart. Their own logos aren't ours to use.
fn sign(a: Agent) -> &'static str { match a { Agent::Claude => AGENT, Agent::Codex => "\u{E943}" } }
fn waits(a: Agent) -> String { format!("{} waits", a.short()) }

fn whole(w: f32, h: f32, label: String) -> Item { Item { help: "Opens the notch", ..Item::new(Part::Open, [0., 0., w, h], Look::Area, label) } }

/// The hidden notch. Nothing can be seen, but the edge of the screen can still be pressed.
pub fn away(files: usize) -> Page { (vec![whole(AWAY, HIGH, match files { 0 => "Notch".into(), 1 => "Notch, 1 file".into(), n => format!("Notch, {n} files") })], AWAY, HIGH) }

/// The notch with nothing to show but who it belongs to. `room` is the most width that the bar leaves for it.
pub fn named_after(g: &Gfx, body: f32, name: &str, room: f32) -> Page {
    let wide = (g.text_width(name, Font::Bold, body) + 2.).min(TITLE).min((room - 2. * PAD).max(20.)).ceil();
    let w = ((wide + 2. * PAD) / 2.).ceil().max(AWAY.min(room.max(60.)) / 2.) * 2.;
    (vec![Item::plain([((w - wide) / 2.).round(), 0., wide, HIGH], text(name, Font::Bold, body, Ink::Strong)), whole(w, HIGH, format!("Notch, {name}"))], w, HIGH)
}

/// The closed notch with what is playing, or else with the time that runs. `asks` is who waits for an answer, and `room` the most width that the bar leaves for it.
pub fn closed(g: &Gfx, body: f32, media: Option<&Media>, asks: Option<Agent>, time: &Clock, room: f32) -> Page {
    // Someone who waits matters more than the time.
    let asked = asks.map(|a| (waits(a), format!("{} waits for you", a.name()), true));
    let (time, sign) = if let Some(a) = asks { (&asked, sign(a)) } else { (time, WATCH) };
    let Some(m) = media else {
        let (text, said, runs) = time.clone().unwrap_or_default();
        let w = AWAY.min(room.max(60.));
        return (vec![Item::plain([0., 0., w, HIGH], Look::Count { icon: sign, text, ink: if runs { Ink::Strong } else { Ink::Quiet } }), whole(w, HIGH, format!("Notch, {said}"))], w, HIGH);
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
const ATTENTION: &str = "Wants attention";
fn minutes(n: i64) -> String { format!("{n} minute{}", if n == 1 { "" } else { "s" }) }

/// Something that just happened. `shot` is the picture of a new screenshot.
pub fn news(g: &Gfx, body: f32, n: &News, shot: Option<Arc<Thumb>>) -> Page {
    let quiet = |s: String| Look::Text { text: s, font: Font::Text, px: body, ink: Ink::Quiet, right: true };
    let (icon, ink, what, aside) = match n {
        News::Charging(p) => ("\u{E945}", Ink::Accent, "Charging".to_string(), Look::Battery { percent: *p, ink: Ink::Accent }),
        News::Low(p) => ("\u{E7BA}", Ink::Alert, "Battery low".into(), Look::Battery { percent: *p, ink: Ink::Alert }),
        News::Headphones(name) => ("\u{E7F6}", Ink::Accent, name.clone(), Look::Text { text: "Connected".into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Time(n) => (WATCH, Ink::Accent, "Time's up".into(), Look::Text { text: format!("{n} min"), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
        News::Waits(a, p) => (sign(*a), Ink::Accent, p.clone(), quiet(waits(*a))),
        News::Finished(a, p) => (sign(*a), Ink::Accent, p.clone(), quiet(format!("{} is done", a.short()))),
        News::Attention(app) => ("\u{EA8F}", Ink::Alert, app.clone(), quiet(ATTENTION.into())),
        News::Copied => ("\u{E73E}", Ink::Accent, "Copied".into(), Look::Area),
        News::Shot => ("", Ink::Accent, "Screenshot".into(), Look::Text { text: DRAG.into(), font: Font::Text, px: body, ink: Ink::Quiet, right: true }),
    };
    let said = match n { News::Charging(p) => format!("Charging, {p}%"), News::Low(p) => format!("Battery low, {p}%"), News::Headphones(name) => format!("{name} connected"), News::Shot => "New screenshot".into(), News::Time(n) => format!("Time's up after {}", minutes(*n)), News::Copied => "Copied".into(), News::Waits(a, p) => format!("{} waits for you in {p}", a.name()), News::Finished(a, p) => format!("{} is done in {p}", a.name()), News::Attention(app) => format!("{app} wants your attention") };
    let name = (g.text_width(&what, Font::Bold, body) + 2.).min(190.);
    let end = match &aside { Look::Text { text, .. } => g.text_width(text, Font::Text, body) + 2., Look::Area => 1., _ => 74. };
    let w = ((40. + name + 34. + end + 16.) / 2.).ceil().max(if *n == News::Copied { 62. } else { 118. }) * 2.;
    let v = vec![
        if *n == News::Shot { Item::plain([8., 7., 28., 24.], Look::Small(shot)) } else { Item::plain([12., (HIGH - 20.) / 2., 20., 20.], Look::Icon(icon, 15., ink)) },
        Item { state: State::Live, ..Item::new(Part::Said(0), [40., 0., name, HIGH], text(&what, Font::Bold, body, Ink::Strong), said) },
        Item::plain([w - 16. - end, 0., end, HIGH], aside),
        Item { help: if matches!(n, News::Attention(_)) { "Goes to its window" } else { "Opens the notch" }, ..Item::new(Part::Open, [0., 0., w, HIGH], Look::Area, "Notch") },
    ];
    (v, w, HIGH)
}

/// What is playing: a wide card in the colours of the cover. `held` is where in the track the
/// user just went, in percent, until the player says so too, and `now` milliseconds since 1970.
pub fn music(m: Option<&Media>, held: Option<u8>, now: i64) -> Page {
    let Some(m) = m else {
        let (title, more) = ("Nothing is playing", "Play music or a video in any app, and it shows up here.");
        return below_tabs(vec![Item::new(Part::Said(0), [PAD, PAD, BODY[0] - 2. * PAD, BODY[1] - 2. * PAD], Look::Drop { over: false, icon: "\u{E8D6}", title, more }, format!("{title}. {more}"))], BODY, Part::Music);
    };
    let mut said = 0;
    let v = player::wide(m, held, now).into_iter().map(|p| {
        let part = match p.does {
            Some(Does::Previous) => Part::Previous, Some(Does::Play) => Part::Play, Some(Does::Next) => Part::Next, Some(Does::Seek) => Part::Seek,
            Some(Does::Shuffle) => Part::Shuffle, Some(Does::Sound) => Part::Sound, Some(Does::Repeat) => Part::Repeat,
            None if p.label.is_empty() => Part::None,
            None => { said += 1; Part::Said(said - 1) }
        };
        if matches!(p.look, player::Look::Art(_)) && !m.app.is_empty() { return Item { help: "Opens the window or tab that plays it", ..Item::new(Part::Source, p.area, Look::Player(p.look), format!("Go to {}", named(m))) } }
        Item { state: p.state, disabled: p.disabled, ..Item::new(part, p.area, Look::Player(p.look), p.label) }
    }).collect();
    let (mut v, w, h) = below_tabs(v, BODY, Part::Music);
    // In the corner, where windows have theirs, and beside the buttons for the pages.
    let after = v.iter().position(|i| i.part == Part::Agents).map_or(0, |i| i + 1);
    v.insert(after, Item { help: "Hides the notch while this plays. The pointer at the top edge brings it back", ..Item::new(Part::Hide, [w - 14. - 32., 9., 32., 28.], Look::Icon("\u{E711}", 12., Ink::Quiet), "Hide the notch") });
    let tone = player::tone(m.cover.as_deref());
    for i in &mut v {
        // The colour goes all the way up, behind the buttons for the pages.
        if i.look == Look::Player(player::Look::Paper) { i.area = [0., 0., w, h] }
        i.tone = tone;
    }
    // Under everything else.
    if let Some(at) = v.iter().position(|i| i.look == Look::Player(player::Look::Paper)) { v[..=at].rotate_right(1) }
    (v, w, h)
}

/// A page below the buttons for the pages. They are in the middle, so they stay under the pointer when a page is wider than the last.
fn below_tabs(mut v: Vec<Item>, [w, h]: [f32; 2], on: Part) -> Page {
    const TAB: [f32; 2] = [42., 28.];
    const GAP: f32 = 4.;
    for i in &mut v { i.area[1] += TOP }
    let all = [(Part::Music, "\u{E8D6}", "Music"), (Part::Files, "\u{E8B7}", "Files"), (Part::Clips, "\u{E77F}", "Clipboard"), (Part::Timer, WATCH, "Timer"), (Part::Agents, AGENT, "Coding agents")];
    let left = (w - all.len() as f32 * (TAB[0] + GAP) + GAP) / 2.;
    for (n, (part, icon, name)) in all.into_iter().enumerate() {
        v.insert(n, Item { state: State::Chosen(part == on), ..Item::new(part, [left + n as f32 * (TAB[0] + GAP), 9., TAB[0], TAB[1]], Look::Tab { icon, on: part == on }, name) });
    }
    (v, w, h + TOP)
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
        const WIDE: f32 = BODY[0] - 2. * PAD;
        const TILE: [f32; 2] = [86., 108.];
        const GAP: f32 = 8.;
        let n = self.shelf.len();
        if self.over || n == 0 {
            let (title, more) = if self.over { ("Let go to keep them here", "The files stay where they are on your PC.") } else { ("Drop files here", if self.shots { "They wait here until you drag them somewhere else. New screenshots show up by themselves." } else { "They wait here until you drag them somewhere else." }) };
            return below_tabs(vec![Item { state: if self.over { State::Live } else { State::None }, ..Item::new(Part::Said(0), [PAD, PAD, WIDE, BODY[1] - 2. * PAD], Look::Drop { over: self.over, icon: "\u{E896}", title, more }, format!("{title}. {more}")) }], BODY, Part::Files);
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
        below_tabs(v, BODY, Part::Files)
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
        const WIDE: f32 = BODY[0] - 2. * PAD;
        const GAP: f32 = 8.;
        const HIGH: f32 = 104.;
        let right = PAD + WIDE;
        if !self.on {
            let (title, more) = ("Keep what you copy", "The last texts you copied, to find and copy again. They stay in this PC's memory until you exit, and are never saved or sent. What apps mark as private, as most password managers do, is left out.");
            return below_tabs(vec![
                Item::new(Part::Said(0), [PAD, 20., WIDE, 26.], text(title, Font::Title, 17., Ink::Strong), title),
                Item::new(Part::Said(1), [PAD, 50., 470., 56.], Look::Lines(more.into()), more),
                Item { help: "Keeps the texts you copy from now on", ..Item::new(Part::TurnOn, [PAD, 118., 92., 30.], Look::Chip("Turn on", true), "Turn on") },
            ], BODY, Part::Clips);
        }
        if self.clips.is_empty() {
            let (title, more) = ("Copy some text", "The last 50 texts show up here, except those that apps mark as private.");
            return below_tabs(vec![Item::new(Part::Said(0), [PAD, PAD, WIDE, BODY[1] - 2. * PAD], Look::Drop { over: false, icon: "\u{E77F}", title, more }, format!("{title}. {more}"))], BODY, Part::Clips);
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
        below_tabs(v, BODY, Part::Clips)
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
            let look = Look::Progress { part, of: format!("of {} min", f.length()) };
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
        v.push(Item::plain([298., PAD, 1., BODY[1] - 2. * PAD], Look::Line));
        below_tabs(v, BODY, Part::Timer)
    }
}

/// What Claude Code and Codex do, and what they wait for.
pub struct Helpers<'a> {
    pub agents: &'a Agents,
    pub links: Links,
    /// Codex has just been connected and said nothing yet, as the user has to trust our hooks there first.
    pub fresh: bool,
    /// What is asked has been in sight for a moment, so a click is meant for it.
    pub ready: bool,
    /// Milliseconds since 1970.
    pub now: i64,
}
/// The most sessions that are shown.
const ROWS: usize = 4;
/// What is asked, below the buttons for the pages, and the space around the text inside.
const ASKED: [f32; 4] = [PAD, 44., BODY[0] - 2. * PAD, 80.];
pub const ASKED_ROOM: [f32; 2] = [12., 8.];
pub const ASKED_TEXT: f32 = 12.;
/// All of it can be read, so it may be allowed.
fn legible(g: &Gfx, text: &str) -> bool { g.fits(text, Font::Text, ASKED_TEXT, ASKED[2] - 2. * ASKED_ROOM[0], ASKED[3] - 2. * ASKED_ROOM[1]) }

impl Helpers<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        const WIDE: f32 = BODY[0] - 2. * PAD;
        let right = PAD + WIDE;
        let connect = |a: Agent| match a { Agent::Claude => (Part::Connect, "Connect Claude Code", 154.), Agent::Codex => (Part::ConnectCodex, "Connect Codex", 122.) };
        let help = |a: Agent| match a { Agent::Claude => "Adds hooks to Claude Code's settings file", Agent::Codex => "Adds a file with hooks to Codex's settings" };
        let failed = Agent::ALL.into_iter().find(|a| self.links.of(*a) == Link::Failed);
        if !self.links.any() {
            let title = "Know when your coding agents wait";
            let there: Vec<Agent> = Agent::ALL.into_iter().filter(|a| self.links.of(*a) != Link::Missing).collect();
            let more = if there.is_empty() { "Neither Claude Code nor Codex was found on this PC. Use one of them once, then connect it here.".to_string() }
                else if let Some(a) = failed { format!("That didn't work. {0}'s settings can't be changed, or have something in them that isn't expected. They were left as they are.", a.name()) }
                else { "When one asks for permission, you can answer here instead of going to its window. Connecting adds hooks to its settings on this PC. You can take them out again in our settings. Nothing leaves this PC.".into() };
            let mut v = vec![
                Item::new(Part::Said(0), [PAD, 20., WIDE, 26.], text(title, Font::Title, 17., Ink::Strong), title),
                Item { state: if there.is_empty() || failed.is_some() { State::Live } else { State::None }, ..Item::new(Part::Said(1), [PAD, 50., WIDE, 56.], Look::Lines(more.clone()), more) },
            ];
            let mut x = PAD;
            for a in &there { let (part, name, wide) = connect(*a); v.push(Item { help: help(*a), ..Item::new(part, [x, 118., wide, 30.], Look::Chip(name, x == PAD), name) }); x += wide + 8.; }
            if there.is_empty() { v.push(Item::new(Part::Connect, [PAD, 118., 92., 30.], Look::Chip("Try again", true), "Try again")) }
            return below_tabs(v, BODY, Part::Agents);
        }
        let all = self.agents.waiting();
        if let Some(w) = all.first() {
            let (a, mut v) = (&w.ask, vec![]);
            let who = format!("{} in {}{}", w.agent.name(), w.project, if all.len() > 1 { format!(", 1 of {}", all.len()) } else { String::new() });
            v.push(Item { state: State::Live, ..Item::new(Part::Said(0), [PAD, 12., 280., 26.], text(&a.title, Font::Title, 16., Ink::Strong), a.title.clone()) });
            v.push(Item::new(Part::Said(1), [right - 270., 12., 270., 26.], Look::Text { text: who.clone(), font: Font::Text, px: 12., ink: Ink::Quiet, right: true }, who));
            v.push(Item::new(Part::Said(2), ASKED, Look::Asked(a.text.clone()), if a.text.is_empty() { "No details".into() } else { a.text.clone() }));
            let mut x = PAD;
            let mut chip = |part, wide: f32, name, on, off, help| { v.push(Item { disabled: off, help, ..Item::new(part, [x, 132., wide, 28.], Look::Chip(name, on), name) }); x += wide + 8.; };
            let whole = a.yes_or_no && a.whole && legible(g, &a.text);
            if whole { chip(Part::Allow, 84., "Allow", true, !self.ready, "Only this once") }
            if a.yes_or_no { chip(Part::Deny, 84., "Deny", false, !self.ready, "It asks what to do instead") }
            if w.window != 0 { chip(Part::Show, 128., "Go to its window", false, false, "Answer there") }
            let hint = if !a.yes_or_no { "Answer this in its window." } else if !whole { "It can't all be shown here, so allow it in its window." } else { "" };
            if !hint.is_empty() { v.push(Item::new(Part::Said(3), [x + 4., 132., right - x - 4., 28.], text(hint, Font::Text, 12., Ink::Quiet), hint)) }
            return below_tabs(v, BODY, Part::Agents);
        }
        let all = self.agents.sessions();
        let mut v = vec![];
        // At the right of the first line: what is still to do for the other one.
        let other = Agent::ALL.into_iter().find(|a| matches!(self.links.of(*a), Link::Off | Link::Failed));
        let mut wide = WIDE;
        if self.fresh && self.links.on(Agent::Codex) {
            let hint = "One more step: type /hooks in Codex, and trust the new ones";
            wide = WIDE - 370.;
            v.push(Item { state: State::Live, ..Item::new(Part::Said(1), [right - 360., 10., 360., 26.], Look::Text { text: hint.into(), font: Font::Text, px: 12., ink: Ink::Accent, right: true }, hint) });
        } else if let Some(a) = other {
            let (part, name, long) = connect(a);
            wide = WIDE - long - 10.;
            v.push(Item { help: help(a), ..Item::new(part, [right - long, 10., long, 26.], Look::Chip(name, false), name) });
        }
        if all.is_empty() {
            let title = "Nothing is running";
            let more = match (self.links.on(Agent::Claude), self.links.on(Agent::Codex)) { (true, true) => "Claude Code and Codex show up here as soon as you send them something.", (true, false) => "Claude Code shows up here as soon as you send it something.", _ => "Codex shows up here as soon as you send it something." };
            // With nothing above it, it has the page for itself.
            let area = if v.is_empty() { [PAD, PAD, WIDE, BODY[1] - 2. * PAD] } else { [PAD, 46., WIDE, 108.] };
            let failed = failed.map(|a| format!("{} couldn't be connected", a.name()));
            if let Some(f) = failed { v.push(Item { state: State::Live, ..Item::new(Part::Said(2), [PAD, 10., wide, 26.], text(&f, Font::Text, 12., Ink::Quiet), f.clone()) }) }
            v.push(Item::new(Part::Said(0), area, Look::Drop { over: false, icon: AGENT, title, more }, format!("{title}. {more}")));
            return below_tabs(v, BODY, Part::Agents);
        }
        let count = |s: Doing, what: &str| { let n = all.iter().filter(|x| x.state == s).count(); (n > 0).then(|| format!("{n} {what}")) };
        let sum = [count(Doing::Needs, "waiting"), count(Doing::Works, "working"), count(Doing::Done, "done")].into_iter().flatten().collect::<Vec<_>>().join(", ");
        v.insert(0, Item::new(Part::Said(0), [PAD, 10., wide, 26.], text(&sum, Font::Title, 15., Ink::Strong), sum));
        // Few of them get the whole width.
        const GAP: f32 = 8.;
        const TALL: f32 = 55.;
        let columns = if all.len() > 2 { 2 } else { 1 };
        let each = (WIDE - GAP * (columns - 1) as f32) / columns as f32;
        for (i, s) in all.iter().take(ROWS).enumerate() {
            let ago = long_ago((self.now - s.since) / 1000);
            let (says, ink, more) = match s.state {
                Doing::Works if s.doing.is_empty() => ("Working", Ink::Accent, format!("Started {}", ago.to_lowercase())),
                Doing::Works => ("Working", Ink::Accent, s.doing.clone()),
                Doing::Needs => ("Waits for you", Ink::Alert, "Answer in its window".into()),
                Doing::Done => ("Done", Ink::Quiet, ago),
            };
            let label = format!("{} in {}, {says}. {more}", s.agent.name(), s.project);
            let area = [PAD + (i % columns) as f32 * (each + GAP), 44. + (i / columns) as f32 * (TALL + GAP), each, TALL];
            v.push(Item { disabled: s.window == 0, help: "Goes to its window", ..Item::new(Part::Session(i as u8), area, Look::Session { icon: sign(s.agent), name: s.project.clone(), more, says, ink }, label) });
        }
        below_tabs(v, BODY, Part::Agents)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use platform::status::{Battery, Repeat, Status};
    use shell_core::track::Time;

    pub fn laptop() -> Status {
        let media = Media { title: "Low Water".into(), artist: "The Tidelines".into(), playing: true, previous: true, next: true, seek: true, time: Some(Time { at: 76_000, length: 214_000, seen: 0, rate: 1000 }), shuffle: Some(true), repeat: Some(Repeat::Off), app: "Chrome".into(), ..Default::default() };
        Status { battery: Some(Battery { percent: 79, plugged_in: false }), media: Some(media), ..Default::default() }
    }
    fn overlap(a: [f32; 4], b: [f32; 4]) -> bool { a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3] }

    #[test]
    fn everything_fits_on_the_open_notch() {
        let full = laptop().media.unwrap();
        for m in [None, Some(full.clone()), Some(Media { time: None, seek: false, shuffle: None, repeat: None, ..full.clone() }), Some(Media { seek: false, artist: String::new(), playing: false, ..full })] {
            fits(music(m.as_ref(), None, 0));
        }
        // The cover keeps its shape, and all controls keep their room beside it, also with hours in the times.
        for size in [(352, 352), (400, 300), (150, 83), (185, 100)] {
            let m = Media { cover: Some(Arc::new(Cover { size, pixels: vec![200; (size.0 * size.1 * 4) as usize] })), time: Some(Time { at: 0, length: 7_930_000, seen: 0, rate: 1000 }), ..laptop().media.unwrap() };
            let page = music(Some(&m), None, 0);
            let [_, _, w, h] = page.0.iter().find(|i| i.part == Part::Source).unwrap().area;
            assert!((w / h - size.0 as f32 / size.1 as f32).abs() < 0.01, "{size:?}: {w} x {h}");
            fits(page);
        }
        fits(away(2));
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
            assert!(w <= MOST[0] && h <= MOST[1]);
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
    fn nothing_on_the_music_page_moves_while_a_track_plays() {
        for length in [214_000, 5_400_000] {
            let at = |held| { let m = Media { time: Some(Time { at: 0, length, seen: 0, rate: 1000 }), ..laptop().media.unwrap() }; music(Some(&m), Some(held), 0) };
            let first = at(0);
            assert_eq!((first.1, first.2), (MOST[0], MOST[1]), "as large as the other pages");
            for held in [40, 70, 100] { assert!(at(held).0.iter().zip(&first.0).all(|(a, b)| a.same_place(b))) }
        }
    }
    #[test]
    fn it_follows_the_keyboard_from_left_to_right() {
        let s = laptop();
        let (v, ..) = music(s.media.as_ref(), None, 0);
        assert_eq!(v.iter().filter(|i| i.active()).map(|i| i.part).collect::<Vec<_>>(), [Part::Music, Part::Files, Part::Clips, Part::Timer, Part::Agents, Part::Hide, Part::Source, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Shuffle, Part::Repeat, Part::Sound]);
    }
    pub fn hook(event: &str, session: &str, folder: &str, tool: &str, input: &str) -> shell_core::agents::Said {
        let s = shell_core::agents::read(Agent::Claude, &format!(r#"{{"session_id":"{session}","cwd":"C:/work/{folder}","hook_event_name":"{event}","tool_name":"{tool}","tool_input":{input}}}"#)).unwrap();
        shell_core::agents::Said { window: 1, ..s }
    }
    /// Part of a test that has graphics.
    pub fn only_what_shows_whole_can_be_allowed(g: &Gfx) {
        let ask = |tool: &str, input: &str| { let mut a = Agents::default(); a.hear(1, hook("PermissionRequest", "a", "garden", tool, input), 0); a };
        let page = |a: &Agents, ready| Helpers { agents: a, links: Links { claude: Link::On, codex: Link::Off }, fresh: false, ready, now: 0 }.page(g);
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
        let states = [Link::Off, Link::On, Link::Missing, Link::Failed];
        let every = |a: &Agents| for (claude, codex) in states.into_iter().flat_map(|a| states.map(|b| (a, b))) { for fresh in [false, true] { fits(Helpers { agents: a, links: Links { claude, codex }, fresh, ready: true, now: 0 }.page(g)) } };
        every(&many);
        for i in 0..2 { many.hear(i, hook("UserPromptSubmit", &i.to_string(), "garden", "", "0"), 0); every(&many) }
        for i in 0..7 { many.hear(i, hook(["UserPromptSubmit", "Stop", "Notification"][i as usize % 3], &i.to_string(), "garden", "", "0"), 0); }
        assert_eq!(page(&many, true).0.iter().filter(|i| matches!(i.part, Part::Session(_))).count(), ROWS);
        fits(page(&many, true));
        every(&many);
        for n in [News::Waits(Agent::Codex, "garden".into()), News::Finished(Agent::Claude, "garden".into()), News::Attention("An App With a Rather Long Name of Its Own".into())] {
            let (v, w, h) = news(g, 13., &n, None);
            assert!(w <= MOST[0] && h == HIGH && v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01), "{n:?}");
        }
    }
    /// Part of a test that has graphics.
    pub fn the_closed_notch_keeps_to_its_room(g: &Gfx) {
        let mut s = laptop();
        s.media.as_mut().unwrap().title = "A Very Long Title That Goes On And On Until The End".into();
        for (room, time, waits) in [1000., 300., 200., 120.].into_iter().flat_map(|r| [(r, None, None), (r, Some(("24 min".into(), "24 minutes left".into(), true)), None), (r, None, Some(Agent::Codex))]) {
            let (v, w, h) = closed(g, 13., s.media.as_ref(), waits, &time, room);
            // The cover and the sign beside it are the least there can be.
            assert!(w <= room.max(86.) + 1. && h == HIGH, "{room}: {w}");
            assert!(v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w + 0.01));
            assert_eq!(v.iter().filter(|i| i.active()).count(), 1);
        }
        for (name, room) in ["Ada", "A First Name That Goes On And On Until The End"].into_iter().flat_map(|n| [1000., 200., 90.].map(|r| (n, r))) {
            let (v, w, h) = named_after(g, 13., name, room);
            assert!(w <= room + 1. && h == HIGH && v.iter().all(|i| i.area[0] >= 0. && i.area[0] + i.area[2] <= w), "{name} {room}: {w}");
        }
        let time = Some(("24 min".into(), "24 minutes left".into(), true));
        assert_eq!(closed(g, 13., None, None, &time, 1000.).0[1].label, "Notch, 24 minutes left");
        assert_eq!(closed(g, 13., None, Some(Agent::Claude), &time, 1000.).0[1].label, "Notch, Claude Code waits for you");
    }
}
