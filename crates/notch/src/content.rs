//! What the notch says and where, separate from how it is drawn. Sizes are pixels at 100% scaling.
mod agents;
mod clips;
mod files;
mod home;
mod notes;
mod tasks;
mod timer;

pub use agents::{ALERTS, ASKED_ROOM, ASKED_TEXT, Helpers, SESSIONS, View};
pub use clips::{Copied, FIT as CLIPS, STEP as CLIP_ROW, filter};
pub use files::{FIT as FILES, Pack, STEP as FILE_ROW, Waiting};
pub use home::Home;
pub use notes::{FIT as NOTES, Heights, ROOM as NOTE_ROOM, SHEET, Written, letters, wide};
pub use tasks::{FIT as TASKS, List};
pub use timer::{Clocks, MINUTE};

use platform::access::{Role, State};
use platform::gfx::{Font, Gfx};
use platform::status::{Cover, Media};
use shell_core::agents::Agent;
use shell_core::clips::{Kind, Picture};
use shell_core::edit::Line;
use shell_core::notch::News;
use shell_core::timer::Brief;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use ui::player::{self, Does};
pub use ui::player::HANDLE;

/// The closed notch.
pub const HIGH: f32 = 38.;
/// One with nothing to show is hidden. This much of the top edge still feels the pointer.
pub const AWAY: f32 = 124.;
/// The open notch, whatever it shows.
pub const OPEN: [f32; 2] = [player::WIDE[0], player::WIDE[1] + HEAD];
/// The title of a page, and what can be done there.
const HEAD: f32 = 46.;
/// The buttons for the pages float this far below the notch, and are this high.
pub const APART: f32 = 8.;
pub const RAIL: f32 = 36.;
/// All of it.
pub const MOST: [f32; 2] = [OPEN[0], OPEN[1] + APART + RAIL];
const PAD: f32 = 16.;
/// Between two tiles.
const GAP: f32 = 8.;
/// What is between the title and the lower edge.
const WIDE: f32 = OPEN[0] - 2. * PAD;
const RIGHT: f32 = PAD + WIDE;
const FOOT: f32 = OPEN[1] - 14.;
const TALL: f32 = FOOT - HEAD;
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
    Home, Music, Files, Clips, Timer, Tasks, Notes, Agents,
    /// A file, by its place among them.
    File(u8),
    /// All files at once, or those that are chosen.
    All,
    /// Starts and ends choosing files. Then what can be done with the chosen ones.
    Select, Zip, Remove,
    Clear, Earlier, Later,
    /// The fields: one that finds copied texts, one that finds notes, and one for a new task.
    Search, Find, NewTask,
    /// What kind of copied things is shown. 0 is all of them.
    Filter(u8),
    /// Something copied and its pin, by its place among them.
    Clip(u16), Pin(u16),
    /// Starts keeping what is copied.
    TurnOn,
    /// The focus timer, whether it is one to work or to rest, and how long it takes.
    Focus, FocusReset, Work, Rest, Ruler,
    /// The stopwatch.
    Watch, WatchReset,
    /// The calendar on the first page.
    Today, MonthBack, MonthOn,
    /// Leads to the page with the track.
    Track,
    /// Keeps the PC awake.
    Awake,
    /// A task by its number: whether it is done, starting the timer for it, and what else can be done with it.
    Check(u32), Begin(u32), More(u32),
    /// A note by its number, and what can be done with the open one.
    Note(u32), NewNote, PinNote, DropNote, Heading, Boxes,
    /// A row of the open note, and the box in front of it.
    Row(u16), Tick(u16),
    /// Tells Claude Code or Codex about us. Then the answers to what they ask, and the window they run in.
    Connect, ConnectCodex, Allow, Deny, Show,
    /// What the page for them shows, and one that lets Claude Code tell how much of the plan is used.
    Sessions, Usage, Alerts, Limits,
    /// One of the sessions, or something that they were noticed for, by its place among them.
    Session(u8), Alert(u8),
    /// Goes to the window or tab that plays.
    Source,
    /// Sends the notch away while this plays.
    Hide,
    Seek, Previous, Play, Next, Shuffle, Sound, Repeat,
}
const SINGLE: [Part; 56] = [Part::Open, Part::Home, Part::Music, Part::Files, Part::Clips, Part::Timer, Part::Tasks, Part::Notes, Part::Agents, Part::All, Part::Select, Part::Zip, Part::Remove, Part::Clear, Part::Earlier, Part::Later, Part::Search, Part::Find, Part::NewTask, Part::TurnOn, Part::Focus, Part::FocusReset, Part::Work, Part::Rest, Part::Ruler, Part::Watch, Part::WatchReset, Part::Today, Part::MonthBack, Part::MonthOn, Part::Track, Part::Awake, Part::NewNote, Part::PinNote, Part::DropNote, Part::Heading, Part::Boxes, Part::Connect, Part::ConnectCodex, Part::Allow, Part::Deny, Part::Show, Part::Sessions, Part::Usage, Part::Alerts, Part::Limits, Part::Source, Part::Hide, Part::Seek, Part::Previous, Part::Play, Part::Next, Part::Shuffle, Part::Sound, Part::Repeat, Part::None];
impl Part {
    /// For assistive tools. Only a few of the many are on a page at once, one after the other, so their numbers may start again.
    pub fn id(self) -> u64 {
        match self {
            Self::Said(i) => 100 + i as u64, Self::File(i) => 200 + i as u64, Self::Filter(i) => 500 + i as u64, Self::Alert(i) => 600 + i as u64, Self::Session(i) => 700 + i as u64,
            Self::Clip(i) => 1000 + i as u64 % 1000, Self::Pin(i) => 2000 + i as u64 % 1000, Self::Row(i) => 3000 + i as u64 % 1000, Self::Tick(i) => 4000 + i as u64 % 1000,
            Self::Check(i) => 5000 + i as u64 % 1000, Self::Begin(i) => 6000 + i as u64 % 1000, Self::More(i) => 7000 + i as u64 % 1000, Self::Note(i) => 8000 + i as u64 % 1000,
            _ => SINGLE.iter().position(|p| *p == self).map_or(0, |i| i as u64 + 1),
        }
    }
    /// Something that text is typed into.
    pub fn typed(self) -> bool { matches!(self, Self::Search | Self::Find | Self::NewTask | Self::Row(_)) }
    /// One of the buttons for the pages.
    pub fn tab(self) -> bool { TABS.iter().any(|t| t.0 == self) }
}

/// Which of the theme's colours. Warm is only for time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink { Strong, Quiet, Accent, Alert, Warm, Good, Bad }

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Cover(Option<Arc<Cover>>),
    Text { text: String, font: Font, px: f32, ink: Ink, right: bool },
    /// More than one line.
    Lines(String),
    /// Something plays, in the colour of its cover, or it is paused.
    Wave { on: bool, colour: Option<[u8; 3]> },
    Icon(&'static str, f32, Ink),
    /// A letter for a button that has no sign.
    Letter(&'static str, Ink),
    /// The main button, filled.
    Round(&'static str),
    /// Something on the card with what is playing.
    Player(player::Look),
    /// The number, then a small battery.
    Battery { percent: u8, ink: Ink },
    /// How much of the time is over, and how long it is.
    Progress { part: f32, of: String },
    /// Only a thin line for that.
    Bar { part: f32, ink: Ink },
    /// So many minutes, on a ruler that moves.
    Ruler(i64),
    /// Where things lie on.
    Tile,
    /// What the buttons for the pages lie on.
    Rail,
    /// One of the pages. Only the open one says its name.
    Tab { icon: &'static str, name: Option<&'static str>, count: usize },
    /// What is playing, in short.
    Playing { cover: Option<Arc<Cover>>, title: String, artist: String },
    /// The names of the days, the weeks, today, and the days with a dot.
    Month { names: [String; 7], weeks: Vec<Option<u32>>, today: Option<u32>, dots: Vec<u32> },
    /// A picture of a file, its name, and whether it is chosen while some can be.
    File { thumb: Option<Arc<Thumb>>, name: String, picked: Option<bool> },
    /// Only the picture.
    Small(Option<Arc<Thumb>>),
    /// A button with words, filled if it is chosen or the main one.
    Chip(&'static str, bool),
    /// Text that is typed. `typing` says that it has the keyboard.
    Field { icon: &'static str, line: Line, hint: &'static str, typing: bool },
    /// Something that was copied: what it is, how it begins, and how long ago that was. Its pin is part of it.
    Clip { kind: Kind, text: String, picture: Option<Arc<Picture>>, says: String, ago: String, pinned: bool },
    /// A place for files, and whether some are being dragged over it.
    Drop { over: bool, icon: &'static str, title: &'static str, more: &'static str },
    /// What an agent asks for, on a card.
    Asked(String),
    /// One of the sessions: who it is, its project, what it did last or since when, and how things stand.
    Session { icon: &'static str, name: String, more: String, says: &'static str, ink: Ink },
    /// Something an agent was noticed for.
    Alert { icon: &'static str, name: String, more: String, ago: String, ink: Ink },
    /// How much of a limit is used, in percent.
    Dial { used: u8, ink: Ink },
    /// A task, on a card or in a short list.
    Task { title: String, due: String, ink: Ink, plan: String, done: bool, small: bool },
    /// The box of a task or in a note.
    Box(bool),
    /// A note in the list.
    Note { title: String, more: String, pinned: bool, on: bool },
    /// The open note.
    Pad(notes::Sheet),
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
pub const THUMB: f32 = 80.;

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
        match (self.part, &self.state) {
            (Part::Said(_), _) => Role::Label, (Part::Seek | Part::Ruler, _) => Role::Slider, (Part::Search | Part::Find, _) => Role::SearchInput, (Part::NewTask | Part::Row(_), _) => Role::TextInput,
            (Part::Check(_) | Part::Tick(_), _) => Role::CheckBox, (_, State::On(_)) => Role::Switch, (_, State::Chosen(_)) => Role::Tab, _ => Role::Button,
        }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool { let [l, t, w, h] = self.area; x >= l && x < l + w && y >= t && y < t + h }
    /// Where the parts are the same, only the changed pictures need drawing again.
    pub fn same_place(&self, o: &Self) -> bool { self.part == o.part && self.area == o.area }
    pub fn same_look(&self, o: &Self) -> bool { self.look == o.look && self.disabled == o.disabled && self.tone == o.tone }
}
/// The field's text begins this far inside, and ends this far before its right end.
pub const FIELD: [f32; 2] = [30., 12.];

/// Things to show, their width and their height.
pub type Page = (Vec<Item>, f32, f32);

fn text(text: &str, font: Font, px: f32, ink: Ink) -> Look { Look::Text { text: text.into(), font, px, ink, right: false } }
fn at_right(text: &str, px: f32, ink: Ink) -> Look { Look::Text { text: text.into(), font: Font::Text, px, ink, right: true } }
fn named(m: &Media) -> String { if m.artist.is_empty() { m.title.clone() } else { format!("{}, {}", m.title, m.artist) } }
fn field(part: Part, area: [f32; 4], icon: &'static str, line: &Line, hint: &'static str, typing: bool) -> Item { Item { state: State::Text { line: line.clone(), hint: hint.into() }, ..Item::new(part, area, Look::Field { icon, line: line.clone(), hint, typing }, hint) } }

/// Which of `all` things in rows of `step` are shown if `fit` have room. `first` is the first one that is wanted.
pub fn rows(first: usize, all: usize, fit: usize, step: usize) -> Range<usize> {
    let r = shell_core::shelf::window(first / step, all.div_ceil(step), fit / step);
    r.start * step..(r.end * step).min(all)
}

/// A page with its title at the left and what can be done at the right.
struct Sheet<'a> { g: &'a Gfx, v: Vec<Item>, /** The title and what is beside it. */ head: usize, right: f32 }
impl<'a> Sheet<'a> {
    fn new(g: &'a Gfx, title: &str, more: &str) -> Self {
        let wide = g.text_width(title, Font::Title, 15.).ceil() + 3.;
        let mut v = vec![Item::new(Part::Said(0), [PAD, 8., wide, 30.], text(title, Font::Title, 15., Ink::Strong), title)];
        if !more.is_empty() { v.push(Item::new(Part::Said(1), [PAD + wide + 7., 9., g.text_width(more, Font::Text, 12.).ceil() + 3., 30.], text(more, Font::Text, 12., Ink::Quiet), more)) }
        Self { g, head: v.len(), v, right: RIGHT }
    }
    /// From the right, but the keyboard goes through them from the left.
    fn put(&mut self, wide: f32, high: f32, i: Item) -> &mut Item {
        self.right -= wide;
        let area = [self.right, (HEAD - high) / 2. + 1., wide, high];
        self.right -= 6.;
        self.v.insert(self.head, Item { area, ..i });
        &mut self.v[self.head]
    }
    fn wide(&self, name: &str) -> f32 { chip_wide(self.g, name) }
    fn chip(&mut self, part: Part, name: &'static str, on: bool, help: &'static str) -> &mut Item { self.put(self.wide(name), 26., Item { help, ..Item::new(part, [0.; 4], Look::Chip(name, on), name) }) }
    fn sign(&mut self, part: Part, icon: &'static str, name: &str, help: &'static str) -> &mut Item { self.put(28., 28., Item { help, ..Item::new(part, [0.; 4], Look::Icon(icon, 14., Ink::Strong), name) }) }
    /// Buttons for what comes before and after, if not all of it is shown.
    fn pager(&mut self, shown: &Range<usize>, all: usize, what: [&'static str; 2]) {
        if shown.len() >= all { return }
        self.sign(Part::Later, "\u{E70D}", what[1], "").disabled = shown.end >= all;
        self.sign(Part::Earlier, "\u{E70E}", what[0], "").disabled = shown.start == 0;
    }
    fn add(&mut self, i: Item) { self.v.push(i) }
    fn page(mut self) -> Page {
        // A long title ends before the first button.
        for i in &mut self.v[..self.head] { i.area[2] = i.area[2].min(self.right - i.area[0]).max(1.) }
        (self.v, OPEN[0], OPEN[1])
    }
}
fn chip_wide(g: &Gfx, name: &str) -> f32 { g.text_width(name, Font::Bold, 12.).ceil() + 26. }

const WATCH: &str = "\u{E916}";
const AGENT: &str = "\u{E99A}";
const CLIPBOARD: &str = "\u{E77F}";
const PIN: [&str; 2] = ["\u{E718}", "\u{E841}"];
/// Tells them apart. Their own logos aren't ours to use.
fn sign(a: Agent) -> &'static str { match a { Agent::Claude => AGENT, Agent::Codex => "\u{E943}" } }
fn waits(a: Agent) -> String { format!("{} waits", a.short()) }

const TABS: [(Part, &str, &str); 8] = [(Part::Home, "\u{E80F}", "Home"), (Part::Music, "\u{E8D6}", "Music"), (Part::Files, "\u{E8B7}", "Files"), (Part::Clips, CLIPBOARD, "Clipboard"), (Part::Timer, WATCH, "Timer"), (Part::Tasks, "\u{E9D5}", "Tasks"), (Part::Notes, "\u{E70B}", "Notes"), (Part::Agents, AGENT, "Agents")];
/// The buttons for the pages, which float below the notch. `counts` says how many files, tasks that are due and agents there are.
/// The first item is what they lie on. That is always as wide, so the button that was pressed stays under the pointer.
pub fn rail(g: &Gfx, on: Part, counts: [usize; 3]) -> Vec<Item> {
    const IN: f32 = 4.;
    const ONE: f32 = 34.;
    let name = TABS.iter().map(|t| g.text_width(t.2, Font::Bold, 12.)).fold(0., f32::max).ceil() + 12.;
    let wide = 2. * IN + TABS.len() as f32 * ONE + name;
    let (mut x, y) = (((OPEN[0] - wide) / 2.).round(), OPEN[1] + APART);
    let mut v = vec![Item::plain([x, y, wide, RAIL], Look::Rail)];
    x += IN;
    for (part, icon, says) in TABS {
        let (open, count) = (part == on, match part { Part::Files => counts[0], Part::Tasks => counts[1], Part::Agents => counts[2], _ => 0 });
        let w = if open { ONE + name } else { ONE };
        let label = match (part, count) { (_, 0) => says.to_string(), (Part::Files, n) => format!("{says}, {n}"), (Part::Tasks, n) => format!("{says}, {n} due"), (_, n) => format!("{says}, {n} at work") };
        v.push(Item { state: State::Chosen(open), ..Item::new(part, [x, y + IN, w, RAIL - 2. * IN], Look::Tab { icon, name: open.then_some(says), count }, label) });
        x += w;
    }
    v
}

fn whole(w: f32, h: f32, label: String) -> Item { Item { help: "Opens the notch", ..Item::new(Part::Open, [0., 0., w, h], Look::Area, label) } }

/// The hidden notch. Nothing can be seen, but the edge of the screen can still be pressed.
pub fn away(files: usize) -> Page { (vec![whole(AWAY, HIGH, match files { 0 => "Notch".into(), 1 => "Notch, 1 file".into(), n => format!("Notch, {n} files") })], AWAY, HIGH) }

/// The notch with nothing to show but who it belongs to. `room` is the most width that the bar leaves for it.
pub fn named_after(g: &Gfx, body: f32, name: &str, room: f32) -> Page {
    let pad = 20.;
    let wide = (g.text_width(name, Font::Bold, body) + 2.).min(TITLE).min((room - 2. * pad).max(20.)).ceil();
    let w = ((wide + 2. * pad) / 2.).ceil().max(AWAY.min(room.max(60.)) / 2.) * 2.;
    (vec![Item::plain([((w - wide) / 2.).round(), 0., wide, HIGH], text(name, Font::Bold, body, Ink::Strong)), whole(w, HIGH, format!("Notch, {name}"))], w, HIGH)
}

/// The closed notch: at the left the cover or a sign, then what it is about, and at the right how things stand.
#[derive(Default)]
pub struct Closed<'a> {
    pub media: Option<&'a Media>,
    /// Who waits for an answer.
    pub asks: Option<Agent>,
    pub time: Option<Brief>,
    /// What the focus timer runs for.
    pub task: Option<&'a str>,
    /// How many agents are at work.
    pub works: usize,
    /// The most width that the bar leaves for it.
    pub room: f32,
}
impl Closed<'_> {
    pub fn page(&self, g: &Gfx, body: f32) -> Page {
        const LEFT: f32 = 8.;
        const RIGHT: f32 = 14.;
        const APART: f32 = 12.;
        let time = self.time.as_ref();
        let of = |t: &str, f| if t.is_empty() { 0. } else { (g.text_width(t, f, body) + 1.).ceil() };
        let from = LEFT + COVER + 8.;
        let mut end = if self.media.is_some() { APART + WAVE + RIGHT } else { RIGHT };
        // What stands at the right, from there on. What matters most comes first, and what has no room is left out.
        let mut aside: Vec<(f32, Look)> = vec![];
        let mut put = |wide: f32, look: Look| if from + wide + APART + end <= self.room { end += wide + APART; aside.push((end, look)); };
        if let Some(a) = self.asks.filter(|_| self.media.is_some()) { put(of(&waits(a), Font::Bold), Look::Text { text: waits(a), font: Font::Bold, px: body, ink: Ink::Accent, right: true }) }
        // In steps, so the notch doesn't move with each digit.
        if let Some(t) = time { put((of(&t.text, Font::Bold) / 8.).ceil() * 8., Look::Text { text: t.text.clone(), font: Font::Bold, px: body, ink: if t.runs { Ink::Warm } else { Ink::Quiet }, right: true }) }
        if self.works > 0 && self.asks.is_none() { put(32., Look::Count { icon: AGENT, text: self.works.to_string(), ink: Ink::Quiet }) }
        let space = (self.room - from - end).max(0.);
        let (title, artist) = match (self.media, self.asks) { (Some(m), _) => (m.title.clone(), m.artist.as_str()), (_, Some(a)) => (waits(a), ""), _ => (self.task.filter(|_| time.is_some_and(|t| t.part.is_some())).or(time.map(|t| t.name)).unwrap_or_default().to_string(), "") };
        let mut wide = of(&title, Font::Bold).min(TITLE).min(space);
        let mut more = of(artist, Font::Text).min(ARTIST).min((space - wide - 7.).max(0.));
        // A few letters say nothing.
        if !aside.is_empty() || more < 34. && more < of(artist, Font::Text) { more = 0. }
        if wide < 34. && wide < of(&title, Font::Bold) { (wide, more) = (0., 0.) }
        let least = if self.media.is_some() { 0. } else { AWAY.min(self.room.max(60.)) };
        let w = ((from + wide + if more > 0. { more + 7. } else { 0. } + end).max(least) / 2.).ceil() * 2.;
        let mut v = vec![match (self.media, self.asks) {
            (Some(m), _) => Item::plain([LEFT, (HIGH - COVER) / 2., COVER, COVER], Look::Cover(m.cover.clone())),
            (_, Some(a)) => Item::plain([LEFT + 2., (HIGH - COVER) / 2., COVER, COVER], Look::Icon(sign(a), 15., Ink::Accent)),
            _ => Item::plain([LEFT + 2., (HIGH - COVER) / 2., COVER, COVER], Look::Icon(WATCH, 15., Ink::Warm)),
        }];
        if wide > 0. { v.push(Item::plain([from, 0., wide, HIGH], text(&title, Font::Bold, body, Ink::Strong))) }
        if more > 0. { v.push(Item::plain([from + wide + 7., 0., more, HIGH], text(artist, Font::Text, body, Ink::Quiet))) }
        let mut before = if self.media.is_some() { APART + WAVE + RIGHT } else { RIGHT };
        for (end, look) in aside { v.push(Item::plain([w - end + APART, 0., end - before - APART, HIGH], look)); before = end }
        if let Some(m) = self.media {
            let colour = m.cover.as_ref().and_then(|c| shell_core::tint::main_colour(&c.pixels));
            v.push(Item::plain([w - RIGHT - WAVE, (HIGH - WAVE) / 2., WAVE, WAVE], Look::Wave { on: m.playing, colour }));
        }
        if let Some(part) = time.and_then(|t| t.part) { v.push(Item::plain([15., HIGH - 3., w - 30., 2.], Look::Bar { part, ink: Ink::Warm })) }
        let mut said: Vec<String> = vec![];
        if let Some(m) = self.media { said.push(format!("{} {}", if m.playing { "Playing" } else { "Paused" }, named(m))) }
        if let Some(a) = self.asks { said.push(format!("{} waits for you", a.name())) }
        if let Some(t) = time { said.push(t.said.clone()) }
        if self.works > 0 { said.push(format!("{} agent{} at work", self.works, if self.works == 1 { "" } else { "s" })) }
        v.push(whole(w, HIGH, if self.media.is_some() { said.join(". ") } else { format!("Notch, {}", said.join(". ")) }));
        (v, w, HIGH)
    }
}

const DRAG: &str = "Drag or click";
const ATTENTION: &str = "Wants attention";
fn minutes(n: i64) -> String { format!("{n} minute{}", if n == 1 { "" } else { "s" }) }

/// Something that just happened. `shot` is the picture of a new screenshot or download.
pub fn news(g: &Gfx, body: f32, n: &News, shot: Option<Arc<Thumb>>) -> Page {
    let quiet = |s: &str| at_right(s, body, Ink::Quiet);
    let (icon, ink, what, aside) = match n {
        News::Charging(p) => ("\u{E945}", Ink::Good, "Charging".to_string(), Look::Battery { percent: *p, ink: Ink::Good }),
        News::Low(p) => ("\u{E7BA}", Ink::Bad, "Battery low".into(), Look::Battery { percent: *p, ink: Ink::Bad }),
        News::Headphones(name) => ("\u{E7F6}", Ink::Accent, name.clone(), quiet("Connected")),
        News::Time(n, rest) => (WATCH, Ink::Warm, if *rest { "Break's over" } else { "Time's up" }.into(), quiet(&format!("{n} min"))),
        News::Waits(a, p) => (sign(*a), Ink::Accent, p.clone(), quiet(&waits(*a))),
        News::Finished(a, p) => (sign(*a), Ink::Good, p.clone(), quiet(&format!("{} is done", a.short()))),
        News::Attention(app) => ("\u{EA8F}", Ink::Alert, app.clone(), quiet(ATTENTION)),
        News::Copied => ("\u{E73E}", Ink::Good, "Copied".into(), Look::Area),
        News::Packed(true) => ("\u{E73E}", Ink::Good, "Packed".into(), quiet("ZIP archive")),
        News::Packed(false) => ("\u{E7BA}", Ink::Bad, "Couldn't be packed".into(), Look::Area),
        News::Shot => ("", Ink::Accent, "Screenshot".into(), quiet(DRAG)),
        News::Download => ("", Ink::Accent, "Downloaded".into(), quiet(DRAG)),
    };
    let said = match n {
        News::Charging(p) => format!("Charging, {p}%"), News::Low(p) => format!("Battery low, {p}%"), News::Headphones(name) => format!("{name} connected"), News::Shot => "New screenshot".into(), News::Download => "New download".into(),
        News::Time(n, rest) => format!("{what} after {}", minutes(*n)).replace("Break's over after", if *rest { "The break is over after" } else { "" }), News::Copied => "Copied".into(), News::Packed(true) => "Packed into a ZIP archive".into(), News::Packed(false) => what.clone(),
        News::Waits(a, p) => format!("{} waits for you in {p}", a.name()), News::Finished(a, p) => format!("{} is done in {p}", a.name()), News::Attention(app) => format!("{app} wants your attention"),
    };
    let name = (g.text_width(&what, Font::Bold, body) + 2.).min(190.);
    let end = match &aside { Look::Text { text, .. } => g.text_width(text, Font::Text, body) + 2., Look::Area => 1., _ => 74. };
    let w = ((40. + name + 34. + end + 16.) / 2.).ceil().max(if matches!(n, News::Copied | News::Packed(false)) { 62. } else { 118. }) * 2.;
    let v = vec![
        if matches!(n, News::Shot | News::Download) { Item::plain([8., 7., 28., 24.], Look::Small(shot)) } else { Item::plain([12., (HIGH - 20.) / 2., 20., 20.], Look::Icon(icon, 15., ink)) },
        Item { state: State::Live, ..Item::new(Part::Said(0), [40., 0., name, HIGH], text(&what, Font::Bold, body, Ink::Strong), said) },
        Item::plain([w - 16. - end, 0., end, HIGH], aside),
        Item { help: if matches!(n, News::Attention(_)) { "Goes to its window" } else { "Opens the notch" }, ..Item::new(Part::Open, [0., 0., w, HIGH], Look::Area, "Notch") },
    ];
    (v, w, HIGH)
}

/// Something that has the page for itself, below the title.
fn alone(icon: &'static str, title: &'static str, more: &'static str) -> Item { Item::new(Part::Said(9), [PAD, HEAD, WIDE, TALL], Look::Drop { over: false, icon, title, more }, format!("{title}. {more}")) }
const HIDE: &str = "Hides the notch while this plays. The pointer at the top edge brings it back";

/// What is playing: a wide card in the colours of the cover. `held` is where in the track the
/// user just went, in percent, until the player says so too, and `now` milliseconds since 1970.
pub fn music(g: &Gfx, m: Option<&Media>, held: Option<u8>, now: i64) -> Page {
    let Some(m) = m else {
        let mut s = Sheet::new(g, "Music", "");
        s.add(alone("\u{E8D6}", "Nothing is playing", "Play music or a video in any app, and it shows up here."));
        return s.page();
    };
    let mut s = Sheet::new(g, if m.playing { "Now playing" } else { "Paused" }, "");
    s.sign(Part::Hide, "\u{E711}", "Hide the notch", HIDE);
    let mut said = 2;
    for p in player::wide(m, held, now) {
        let part = match p.does {
            Some(Does::Previous) => Part::Previous, Some(Does::Play) => Part::Play, Some(Does::Next) => Part::Next, Some(Does::Seek) => Part::Seek,
            Some(Does::Shuffle) => Part::Shuffle, Some(Does::Sound) => Part::Sound, Some(Does::Repeat) => Part::Repeat,
            None if p.label.is_empty() => Part::None,
            None => { said += 1; Part::Said(said) }
        };
        let area = [p.area[0], p.area[1] + HEAD, p.area[2], p.area[3]];
        if matches!(p.look, player::Look::Art(_)) && !m.app.is_empty() { s.add(Item { help: "Opens the window or tab that plays it", ..Item::new(Part::Source, area, Look::Player(p.look), format!("Go to {}", named(m))) }); continue }
        s.add(Item { state: p.state, disabled: p.disabled, ..Item::new(part, area, Look::Player(p.look), p.label) });
    }
    let (mut v, w, h) = s.page();
    let tone = player::tone(m.cover.as_deref());
    for i in &mut v {
        // The colour goes all the way up, behind the title.
        if i.look == Look::Player(player::Look::Paper) { i.area = [0., 0., w, h] }
        i.tone = tone;
    }
    // Under everything else.
    if let Some(at) = v.iter().position(|i| i.look == Look::Player(player::Look::Paper)) { v[..=at].rotate_right(1) }
    (v, w, h)
}

#[cfg(test)]
pub mod tests;
