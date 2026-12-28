//! The notch: a shape at the top edge, in the look of the other pieces. It is in the middle until the user moves it along
//! the edge. With nothing going on it is hidden.
//! It shows what is playing and a time that runs, and says for a moment when the battery or the headphones change. It
//! opens under the pointer for its pages, and the buttons for those float below it: a first one with a little of
//! everything, the card with the track, files at hand, what was copied if the user wants that, a focus timer and a
//! stopwatch, tasks, notes, and what Claude Code and Codex wait for once the user has connected them.
#![forbid(unsafe_code)]
mod content;
mod draw;
mod shape;

use content::{Clocks, Closed, Copied, FIELD, Heights, Helpers, Home, Item, List, Look, MINUTE, MOST, Pack, Page, Part, SHEET, THUMB, Thumb, Thumbs, View, Waiting, Written, rows};
use platform::agents;
use platform::access::{Access, Control, Role};
use platform::clipboard::{self, Copies};
use platform::comp::*;
use platform::files::{self, Drops};
use platform::finder::Finder;
use platform::gfx::{Font, Gfx, Scene};
use platform::shell::{AppBar, Monitor};
use platform::shots::Shots;
use platform::status::{Media, Status, Watch};
use platform::window::{Keys, Kind, Surface, cancel_timer, timer};
use platform::system::Awake;
use platform::worker::{Job, Saved, Worker};
use platform::{Event, Interface, Key, Rect, Result, Value, WinId, apps, system};
use shape::{CLOSED_ROUND, EAR, Form, Shape};
use shell_core::agents::{Agent, Agents, Link, Links, State, What};
use shell_core::attention::Waiting as Flashing;
use shell_core::apps::Handle;
use shell_core::calendar::Day;
use shell_core::clips::{Clip, Clips, Copy as Taken, Kind as ClipKind, What as ClipWhat};
use shell_core::companion::{Glance, Wait};
use shell_core::edit::Line;
use shell_core::note::{self, Kind as RowKind, Notes, Pad};
use shell_core::notch::{CLOSE_AFTER, COME_AFTER, LINGER, Mind, News, OPEN_HIDDEN, OPEN_NAMED, first_name, place, power, put, room};
use shell_core::panel::{step, value_at};
use shell_core::pointer::Pointer;
use shell_core::settings::Notch as Set;
use shell_core::shelf::{Came, Shelf};
use shell_core::task::{Tasks, when};
use shell_core::timer::{MOST as LONGEST, Times, Watched};
use std::{collections::BTreeSet, path::Path, rc::Rc, sync::Arc};
use ui::menu::From;
use ui::motion::{fade, fade_later, settle, v2, v3};
use ui::{Menu, Outcome, Row, Theme, glass::ROOM, paint, player};

/// Before it opens or closes under the pointer.
const TIMER_MIND: usize = 80;
/// News goes away.
const TIMER_NEWS: usize = 81;
/// Moves the time of the track. Runs only while the notch is open and something plays.
const TIMER_SECOND: usize = 82;
const TIMER_SETTLE: usize = 83;
/// What was paused goes out of sight.
const TIMER_LINGER: usize = 84;
/// The focus timer is over, or a time that is shown changes. Runs only while one of them does.
const TIMER_TIMES: usize = 85;
/// What is asked has been in sight long enough.
const TIMER_READY: usize = 86;
/// Nothing has played for a while, so a notch that was sent away is as usual again.
const TIMER_BACK: usize = 87;
/// The pointer has rested at the edge where the notch is hidden, or left it a moment ago.
const TIMER_CALL: usize = 88;
/// What was written is saved, a moment after the last letter.
const TIMER_SAVE: usize = 89;
/// Between two videos nothing plays for a moment, in milliseconds.
const PAUSE: u32 = 5000;
/// A click this soon after a request came into sight was meant for something else, in milliseconds.
const GLANCE: i64 = 700;
pub const HOTKEY: i32 = 8;
/// A floating notch is this far from the edge, like the bar.
const MARGIN: f32 = 8.;
/// How much of the edge feels the pointer where the notch is hidden, in physical pixels at any scaling.
const FEELER: i32 = 2;
/// Room for swinging past the final size.
const SWING: f32 = 24.;
/// How much one key press moves the track, in percent.
const STEP: i32 = 2;
/// How far one step of the wheel moves a note.
const SCROLL: f32 = 42.;
/// The pointer has to go this far before a press becomes a drag.
const FAR: f32 = 6.;
/// Moved this near to the middle of the screen, the notch goes there.
const NEAR: f32 = 12.;

/// Something only the app can do.
pub enum Request { /** Keep what is copied from now on. */ KeepCopies, /** Connect one that writes code. */ Connect(Agent), /** Let Claude Code tell how much of the plan is used. */ ShowLimits, /** Remember where the user put the notch. */ Place(Option<f32>), /** Apps' volume and the speakers: whether the keyboard asked, and the app that gets it back. */ Sound(bool, Handle) }

/// What the notch is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown { /** Nothing is going on, so nothing can be seen. */ Away, /** The same while the pointer is at the top edge: only the user's name. */ Named, Closed, News, Home, Music, Files, Clips, Timer, Tasks, Notes, Agents }
const LAYERS: usize = Shown::Agents as usize + 1;
/// The pages, from left to right.
const PAGES: [(Shown, Part); 8] = [(Shown::Home, Part::Home), (Shown::Music, Part::Music), (Shown::Files, Part::Files), (Shown::Clips, Part::Clips), (Shown::Timer, Part::Timer), (Shown::Tasks, Part::Tasks), (Shown::Notes, Part::Notes), (Shown::Agents, Part::Agents)];
impl Shown { fn open(self) -> bool { !matches!(self, Shown::Away | Shown::Named | Shown::Closed | Shown::News) } }

/// What the menu of a file, of something copied or of a task does.
#[derive(Clone, Copy)]
enum Act { Open, Folder, Copy, Zip, Remove, Pin, /** So many days from now, or no day. */ Due(Option<u32>), /** In minutes, or 0 for no plan. */ Plan(u32), /** Where along the edge the notch is. */ Place(Option<f32>) }
/// What a menu belongs to.
enum Of { File(String), Clip(Clip), Task(u32), /** The notch itself. */ Notch }
/// A length that is being dragged: where that began, how long it was, and whether the pointer has moved.
struct Ruling { x: i32, from: i64, moved: bool }
/// The notch is being moved along the edge: where the pointer took it, where its middle was, and whether the pointer has moved.
struct Slide { x: i32, from: f32, moved: bool }

/// One page on the shape. All pages are there all the time, and only one can be seen.
struct Layer { root: ContainerVisual, /** The highlight, on top of the rest. */ glow: SpriteVisual, items: Vec<Item>, pictures: Vec<SpriteVisual>, wide: f32, high: f32 }

/// The windows and what is on them.
struct Stage {
    /// Hears about fullscreen apps where there is no bar to do so. Must go before the window it belongs to.
    _news: Option<AppBar>,
    access: Access,
    /// Must go before the window it belongs to, too.
    drops: Drops,
    picture: Surface,
    _scene: Scene,
    /// Invisible, and only as large as the notch. It takes the pointer and the keyboard.
    input: Surface,
    monitor: Monitor,
    shape: Shape,
    layers: Vec<Layer>,
    /// The buttons for the pages, and everything that can be pressed now: that of the page, then these.
    rail: Layer,
    all: Vec<Item>,
    shown: Option<Shown>,
    /// Where the input window exists, as far as it has been limited.
    region: Vec<Rect>,
    /// Where the page begins inside the input window, in pixels.
    at: (f32, f32),
    /// Where the middle of the shape is, in pixels from the left end of the edge.
    mid: f32,
    /// What the bar leaves of the edge, from and to, in the same pixels. Without a bar that is all of it.
    free: [f32; 2],
    /// The input window stays where it is meanwhile, or the pointer would seem to move in it. It holds the pointer anyway.
    slide: Option<Slide>,
    hidden: bool,
}

pub struct Notch {
    g: Rc<Gfx>,
    worker: Worker,
    finder: Finder,
    watch: Watch,
    control: WinId,
    /// The notch has darker colours than the other pieces. Its menus don't.
    theme: Theme,
    plain: Theme,
    set: Set,
    /// There is a bar behind it.
    bar: bool,
    /// None until Windows has told us, as the first state is no news.
    status: Option<Status>,
    /// What was playing has just been paused.
    lingers: bool,
    stage: Stage,
    mind: Mind,
    /// What to call the user. Empty until Windows has told us.
    name: String,
    /// The pointer wants to see the notch, although nothing is going on.
    called: bool,
    /// So does the bar behind it, which hides at other times.
    along: bool,
    news: Option<News>,
    /// The app that played when the user sent the notch away. It stays away while that one goes on.
    quiet: String,
    lit: Option<Part>,
    keyboard: bool,
    pressed: Option<Part>,
    pointer: Pointer,
    /// The track's position is being dragged.
    drag: bool,
    /// Where the user went in the track, in percent, until the player confirms it.
    held: Option<u8>,
    /// Files that wait here.
    shelf: Shelf,
    thumbs: Thumbs,
    /// The page that is open, or was open last.
    tab: Shown,
    /// The first of its files, texts, tasks, notes or alerts that is shown.
    first: usize,
    /// Files are being dragged over the notch.
    over: bool,
    /// What was pressed that can be dragged away, and where.
    grab: Option<(Vec<String>, i32, i32)>,
    /// Files from here are being dragged.
    carrying: bool,
    /// The files that are chosen, while some can be, and whether an archive is being made.
    picked: Option<BTreeSet<String>>,
    pack: Pack,
    /// What was copied, and which of it fits what is typed and chosen.
    /// Lent to the launcher while that is open.
    clips: Rc<Clips>,
    found: Vec<usize>,
    only: u8,
    line: Line,
    /// The field or the row of a note that has the keyboard, wherever the pointer is.
    typing: Option<Part>,
    /// The pointer is choosing a part of the line.
    selecting: bool,
    times: Times,
    ruling: Option<Ruling>,
    /// What to do, and the task that the focus timer is for.
    tasks: Tasks,
    task_line: Line,
    on: Option<u32>,
    /// The first day of the month that the calendar shows, the day a week starts on and the names of the days.
    month: Day,
    week: (u32, [String; 7]),
    /// Notes, which of them is open, how it is now and how far it is moved up.
    notes: Notes,
    note_line: Line,
    open: Option<u32>,
    pad: Pad,
    skip: f32,
    heights: Heights,
    /// Deleting the note was pressed once.
    sure: bool,
    /// Where both are kept, and whether they have changed since.
    files: [Saved; 2],
    changed: [bool; 2],
    awake: Option<Awake>,
    /// Where the pointer is on the page.
    over_at: [f32; 2],
    /// The menu, and what it belongs to.
    menu: Option<(Menu<Act>, Of)>,
    /// The open windows and the names of their apps, which of them flashed, and the one that the news is about.
    windows: Vec<(Handle, String)>,
    flashing: Flashing,
    asker: Handle,
    /// What Claude Code and Codex do, and where their requests come in and are answered.
    agents: Agents,
    links: Links,
    view: View,
    /// Codex was connected a moment ago and hasn't said anything.
    fresh: bool,
    ears: Option<agents::Agents>,
    /// The request that is in sight, and since when.
    seen: Option<(u64, i64)>,
    _shots: Option<Shots>,
    _downloads: Option<Shots>,
    _copies: Option<Copies>,
    /// The app that gets the keyboard back.
    back: Handle,
    out: Vec<Request>,
}

/// What the app decides about the notch.
#[derive(Clone, Debug, PartialEq)]
pub struct Looks { pub theme: Theme, pub set: Set, /** There is a bar behind it. */ pub bar: bool, /** How things stand with Claude Code and Codex. */ pub links: Links, pub monitor: Monitor }

impl Notch {
    /// `dir` is where tasks and notes are kept.
    pub fn new(g: Rc<Gfx>, worker: Worker, finder: Finder, watch: Watch, control: WinId, dir: &Path, l: Looks) -> Result<Self> {
        watch.notch(Some(false));
        watch.resend();
        let stage = Stage::new(&g, &l)?;
        let (shots, downloads) = (l.set.shots.then(Shots::watch).flatten(), l.set.downloads.then(Shots::downloads).flatten());
        let paths = ["tasks.toml", "notes.toml"].map(|f| dir.join(f));
        let (tasks, notes) = (shell_core::store::load::<Tasks>(&paths[0]).tidy(), shell_core::store::load::<Notes>(&paths[1]).tidy());
        let theme = draw::own(&l.theme);
        let copies = l.set.clips.then(Copies::watch).flatten();
        let mut n = Self { g, worker, finder, watch, control, theme, plain: l.theme, set: l.set, bar: l.bar, status: None, lingers: false, stage, mind: Mind::default(), name: String::new(), called: false, along: false, news: None, quiet: String::new(), lit: None, keyboard: false, pressed: None, pointer: Pointer::default(), drag: false, held: None, shelf: Shelf::default(), thumbs: Thumbs::new(), tab: Shown::Home, first: 0, over: false, grab: None, carrying: false, picked: None, pack: Pack::No, clips: Rc::default(), found: vec![], only: 0, line: Line::default(), typing: None, selecting: false, times: Times::default(), ruling: None, tasks, task_line: Line::default(), on: None, month: system::today().month_away(0), week: system::week(), notes, note_line: Line::default(), open: None, pad: Pad::default(), skip: 0., heights: Heights::default(), sure: false, files: paths.map(Saved::new), changed: [false; 2], awake: None, over_at: [0.; 2], menu: None, windows: vec![], flashing: Flashing::default(), asker: 0, agents: Agents::default(), links: Links::default(), view: View::default(), fresh: false, ears: None, seen: None, _shots: shots, _downloads: downloads, _copies: copies, back: 0, out: vec![] };
        n.connect(l.links);
        n.finder.person();
        n.show()?;
        n.refresh_fullscreen();
        n.raise();
        Ok(n)
    }
    /// What was copied lately, for the launcher to look through.
    pub fn copies(&self) -> Rc<Clips> { self.clips.clone() }
    /// What others show of it too: the ambient screen and the companion.
    pub fn known(&self) -> Glance {
        let (today, ticks) = (system::today(), system::ticks());
        let all = self.tasks.all();
        let open: Vec<_> = all.iter().filter(|t| !t.done).collect();
        let first = self.agents.waiting().first().map(|w| Wait { agent: w.agent, project: w.project.clone(), what: w.ask.title.clone(), simple: w.ask.yes_or_no, window: w.window });
        let needs = || self.agents.sessions().iter().find(|s| s.state == State::Needs).map(|s| Wait { agent: s.agent, project: s.project.clone(), what: String::new(), simple: false, window: s.window });
        Glance {
            days: open.iter().filter_map(|t| t.due).filter(|d| (d.year, d.month) == (today.year, today.month)).map(|d| d.day).collect(),
            tasks: open.iter().take(3).map(|t| ((**t).clone(), t.due.map(|d| when(d, today)))).collect(),
            timer: self.times.short(ticks), focus: self.times.focus.runs() && !self.times.focus.rests(),
            waits: first.or_else(needs), works: self.agents.sessions().iter().find(|s| s.state == State::Works).map(|s| s.agent),
            done: all.iter().filter(|t| t.done).count(), last: self.tasks.latest(), rang: self.times.focus.over() && !self.times.focus.rests(),
            finished: self.agents.alerts().iter().find(|a| !a.waited).map(|a| (a.at, a.agent, a.project.clone())),
        }
    }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }

    /// Call when a setting, the look or the monitors changed.
    pub fn update(&mut self, l: Looks) -> Result<()> {
        let rebuild = self.plain != l.theme || self.bar != l.bar || !self.stage.monitor.same(&l.monitor) || (self.set.floating, self.set.private) != (l.set.floating, l.set.private);
        if rebuild {
            self.stage = Stage::new(&self.g, &l)?;
            // The pointer has to come into the new window first.
            self.forget();
            // Another scaling needs other pictures.
            self.thumbs.clear();
            self.look_at_files();
        }
        if self.set.shots != l.set.shots { self._shots = l.set.shots.then(Shots::watch).flatten() }
        if self.set.downloads != l.set.downloads { self._downloads = l.set.downloads.then(Shots::downloads).flatten() }
        if self.set.clips != l.set.clips {
            self._copies = l.set.clips.then(Copies::watch).flatten();
            // Turning it off forgets everything, pinned or not.
            if !l.set.clips { self.clips = Rc::default(); self.line.clear(); self.find() }
        }
        (self.theme, self.plain, self.set, self.bar) = (draw::own(&l.theme), l.theme, l.set, l.bar);
        if l.links.on(Agent::Codex) != self.links.on(Agent::Codex) { self.fresh = l.links.on(Agent::Codex) }
        self.connect(l.links);
        self.show()?;
        if rebuild { self.refresh_fullscreen() }
        // The bar may have been made again.
        self.raise();
        Ok(())
    }

    /// Hears the agents while they are connected, and forgets all about them otherwise.
    fn connect(&mut self, links: Links) {
        self.links = links;
        if !links.any() { (self.ears, self.agents) = (None, Agents::default()); return self.hush() }
        self.agents.only(|a| links.on(a));
        if self.ears.is_none() { self.ears = agents::Agents::listen().ok() }
        match &self.ears {
            Some(e) => e.keep(&self.waiting_ids()),
            None => for a in Agent::ALL { if links.on(a) { self.links.set(a, Link::Failed) } },
        }
        self.hush();
    }
    /// An agent said something.
    fn hear(&mut self, id: u64, said: &shell_core::agents::Said) -> Result<()> {
        let Some(ears) = &self.ears else { return Ok(()) };
        // Its hooks may still be there, taken out only a moment ago.
        if !self.links.on(said.agent) { ears.keep(&self.waiting_ids()); return Ok(()) }
        let first = self.fresh && said.agent == Agent::Codex;
        if first { self.fresh = false }
        let used = matches!(said.what, What::Used(_));
        let (agent, project, before) = (said.agent, said.project.clone(), self.agents.waiting().len());
        let done = self.agents.hear(id, said.clone(), system::now_ms());
        let window = self.agents.window_of(&said.session);
        ears.keep(&self.waiting_ids());
        self.hush();
        // Who looks at its window knows already.
        let seen = window != 0 && apps::foreground() == window;
        match said.what {
            // This comes with everything it does, and mostly changes nothing.
            What::Did(_) | What::Used(_) if (!first || used) && before == self.agents.waiting().len() && self.stage.shown != Some(Shown::Agents) => return Ok(()),
            What::Ask(_) if !seen => self.say(News::Waits(agent, project))?,
            What::Needs if !seen && before == 0 => self.say(News::Waits(agent, project))?,
            _ => if let Some(p) = done.filter(|_| !seen) { self.say(News::Finished(agent, p))? },
        }
        self.show()
    }
    /// An app's window flashes. Says so once, until the user has looked at it.
    fn flashes(&mut self, window: Handle) -> Result<()> {
        if !self.flashing.ask(window, apps::front().map_or(0, |f| f.0)) { return Ok(()) }
        // What an agent asks for says more, and its window may flash for the same reason.
        if matches!(self.news, Some(News::Waits(..) | News::Finished(..) | News::Time(..))) { return Ok(()) }
        let Some(name) = self.windows.iter().find(|w| w.0 == window).map(|w| w.1.clone()) else { return Ok(()) };
        self.asker = window;
        self.say(News::Attention(name))
    }
    /// The window that flashed is in front, or gone, so nothing says so any more.
    fn looked(&mut self) -> Result<()> {
        if !matches!(self.news, Some(News::Attention(_))) || self.flashing.among(&[self.asker]).is_some() { return Ok(()) }
        self.news = None;
        self.show()
    }
    fn waiting_ids(&self) -> Vec<u64> { self.agents.waiting().iter().map(|w| w.id).collect() }
    /// Nothing waits any more, so nothing says so.
    fn hush(&mut self) { if self.agents.waiting().is_empty() && matches!(self.news, Some(News::Waits(..))) { self.news = None } }
    /// The user's answer to the request that is in sight.
    fn answer(&mut self, allow: bool) -> Result<()> {
        // Only what can be pressed right now, whoever says so.
        let part = if allow { Part::Allow } else { Part::Deny };
        if !self.items().iter().any(|i| i.part == part && i.active()) { return Ok(()) }
        let (Some(id), Some(ears)) = (self.agents.waiting().first().map(|w| w.id), &self.ears) else { return Ok(()) };
        ears.answer(id, allow);
        self.agents.answered(id);
        self.hush();
        if self.agents.waiting().is_empty() { self.leave() } else { self.show() }
    }
    /// Another request has to be in sight for a moment before it can be answered.
    fn glance(&mut self, shown: Shown) -> bool {
        let id = self.agents.waiting().first().map(|w| w.id).filter(|_| shown == Shown::Agents);
        if self.seen.map(|s| s.0) != id { self.seen = id.map(|id| (id, system::ticks())); if id.is_some() { timer(self.control, TIMER_READY, GLANCE as u32 + 20) } }
        self.seen.is_some_and(|s| system::ticks() - s.1 >= GLANCE)
    }
    fn go_to(&mut self, window: isize) -> Result<()> {
        if agents::there(window) { apps::focus(window as Handle) }
        self.think(Mind::close)
    }

    /// What the bar's groups leave free between them, in pixels from its left end.
    pub fn beside(&mut self, free: [f32; 2]) -> Result<()> {
        if free == self.stage.free { return Ok(()) }
        self.stage.free = free;
        self.show()
    }
    /// The most width that the bar leaves, at 100% scaling.
    fn room(&self) -> f32 { (room(self.set.at, self.stage.long(), self.stage.free) / self.stage.monitor.scale).floor() }
    /// The pointer moved its middle to `x`.
    fn slide(&mut self, x: f32) -> Result<()> {
        let at = put(x, self.stage.long(), NEAR * self.stage.monitor.scale);
        let was = std::mem::replace(&mut self.set.at, at);
        // In the middle there may be less room for what is on it.
        if was.is_none() != at.is_none() { return self.show() }
        self.stage.along(&self.g, &self.theme, at)
    }
    /// The pointer let go of it at this place in the input window. Returns whether that was no click.
    fn let_go(&mut self, x: i32, y: i32) -> Result<bool> {
        let Some(s) = self.stage.slide.take() else { return Ok(false) };
        let ms = self.mind.hold(false);
        self.wait(ms);
        let was = self.stage.input.area();
        if s.moved { self.pressed = None; self.out.push(Request::Place(self.set.at)); self.show()? }
        // It may have stopped before the pointer did.
        let out = !self.stage.input.area().contains(was.left + x, was.top + y);
        if out { let ms = self.mind.leave(); self.wait(ms); timer(self.control, TIMER_CALL, CLOSE_AFTER) }
        if out || s.moved { self.pressed = None; if !self.keyboard { self.light(None, false)? } }
        Ok(out || s.moved)
    }

    fn refresh_fullscreen(&mut self) {
        let hidden = apps::fullscreen_on(self.stage.monitor.rect);
        if hidden && !self.stage.hidden { self.forget(); let _ = self.show(); }
        if hidden != self.stage.hidden {
            self.stage.hidden = hidden;
            self.stage.picture.show(!hidden);
            self.stage.input.show(!hidden);
            self.arm();
        }
        // Our own panels and the overview belong in front of it.
        if apps::front().is_some() { self.raise() }
    }
    /// Closed, with no pointer near it and nothing to say.
    fn forget(&mut self) {
        self.wait(None);
        if self.stage.slide.take().is_some_and(|s| s.moved) { self.out.push(Request::Place(self.set.at)) }
        if self.mind.is_open() { self.closed() }
        self.mind.forget();
        (self.news, self.pointer, self.over, self.grab, self.menu, self.called) = (None, Pointer::default(), false, None, None, false);
    }
    /// The bar reaches across the whole screen and takes clicks, so the notch has to be in front of it.
    pub fn raise(&self) { if !self.stage.hidden { self.stage.picture.raise(); self.stage.input.raise() } }

    fn page(&self, what: Shown, ready: bool) -> Page {
        let (g, body, ticks, now) = (&*self.g, self.theme.size.body, system::ticks(), system::now_ms());
        // Pixels at this scaling are close enough to measure text by.
        match (what, &self.news) {
            (Shown::Away, _) => content::away(self.shelf.len()),
            (Shown::Named, _) => content::named_after(g, body, &self.name, self.room()),
            (Shown::Home, _) => {
                let today = system::today();
                let names = [system::written(today, "dddd, d MMMM"), system::written(self.month, "MMMM yyyy")];
                Home { media: self.media(), now, ticks, times: &self.times, task: self.works_on(), tasks: &self.tasks, today, month: self.month, names: [&names[0], &names[1]], week: &self.week, line: &self.task_line, typing: self.typing == Some(Part::NewTask), awake: Some(self.awake.is_some()) }.page(g)
            }
            (Shown::Music, _) => content::music(g, self.media(), self.held, now),
            (Shown::Files, _) => Waiting { shelf: &self.shelf, thumbs: &self.thumbs, first: self.first, over: self.over, comes: self.set.shots || self.set.downloads, picked: self.picked.as_ref(), pack: self.pack }.page(g),
            (Shown::News, Some(n)) => content::news(g, body, n, self.shelf.all().first().and_then(|e| self.thumbs.get(&e.path)).cloned()),
            (Shown::Clips, _) => Copied { clips: &self.clips, found: &self.found, first: self.first, line: &self.line, typing: self.typing == Some(Part::Search), only: content::filter(self.only), on: self.set.clips, now }.page(g),
            (Shown::Timer, _) => Clocks { times: &self.times, now: ticks, task: self.works_on() }.page(g),
            (Shown::Tasks, _) => List { tasks: &self.tasks, today: system::today(), first: self.first, line: &self.task_line, typing: self.typing == Some(Part::NewTask), on: self.on, free: self.times.focus.can_set() }.page(g),
            (Shown::Notes, _) => Written { notes: &self.notes, line: &self.note_line, typing: self.typing, first: self.first, open: self.open.map(|id| (id, &self.pad, self.skip)), heights: &self.heights, now, scale: self.stage.monitor.scale, sure: self.sure }.page(g),
            (Shown::Agents, _) => Helpers { agents: &self.agents, links: self.links, fresh: self.fresh, ready, view: self.view, first: self.first, now }.page(g),
            _ => Closed { media: self.playing(), asks: self.agents.waiting().first().map(|w| w.agent), time: self.times.short(ticks).filter(|t| t.runs || self.playing().is_some()), task: self.works_on().filter(|_| !self.times.focus.rests()), works: self.agents.busy(), room: self.room() }.page(g, body),
        }
    }
    /// The buttons for the pages, below an open one.
    fn rail(&self, shown: Shown) -> Vec<Item> {
        let Some(p) = PAGES.iter().find(|p| p.0 == shown) else { return vec![] };
        content::rail(&self.g, p.1, [self.shelf.len(), self.tasks.pressing(system::today()), self.agents.busy()])
    }
    /// What the focus timer is for.
    fn works_on(&self) -> Option<&str> { self.on.and_then(|id| self.tasks.get(id)).map(|t| t.title.as_str()) }

    fn media(&self) -> Option<&Media> { self.status.as_ref()?.media.as_ref() }
    /// What the closed notch shows of it: nothing that has been paused for a while.
    fn playing(&self) -> Option<&Media> { self.media().filter(|m| m.playing || self.lingers) }
    fn times_run(&self) -> bool { self.times.focus.runs() || self.times.watch.runs() }
    /// Whether the closed notch has something to show.
    fn busy(&self) -> bool { !self.agents.waiting().is_empty() || !self.mind.is_away() && (self.playing().is_some() || self.times_run()) }
    /// Whether a page has more than an invitation on it.
    fn useful(&self, page: Shown) -> bool {
        match page {
            Shown::Music => self.media().is_some(),
            // Something may be on its way there.
            Shown::Files => self.over || !self.shelf.is_empty(),
            Shown::Clips => !self.clips.is_empty(),
            Shown::Timer => self.times.focus.started() || self.times.watch.started(),
            Shown::Tasks => self.tasks.open() > 0,
            Shown::Notes => !self.notes.is_empty(),
            Shown::Agents => !self.agents.waiting().is_empty() || !self.agents.sessions().is_empty(),
            _ => false,
        }
    }
    /// The page to open: what the news is about, or else the last one if there is still something on it, or else the first.
    fn choose_page(&self) -> Shown {
        match self.news {
            _ if self.over => Shown::Files,
            Some(News::Shot | News::Download | News::Packed(_)) => Shown::Files,
            Some(News::Copied) if self.useful(Shown::Clips) => Shown::Clips,
            // What just ended is worth a look, too.
            Some(News::Time(..)) => Shown::Timer,
            Some(News::Waits(..) | News::Finished(..)) => Shown::Agents,
            // Someone who waits comes before anything else.
            _ if !self.agents.waiting().is_empty() => Shown::Agents,
            _ => if self.useful(self.tab) { self.tab } else { Shown::Home }
        }
    }
    /// The pointer is where the notch is hidden, or on the user's name there. The bar lies there too.
    pub fn touched(&self) -> bool { self.idle() && !self.stage.hidden && self.mind.inside() }
    fn idle(&self) -> bool { matches!(self.stage.shown, Some(Shown::Away | Shown::Named)) }
    /// The bar behind it, which hides at other times, came into sight or went away.
    pub fn along(&mut self, bar: bool) -> Result<()> {
        if std::mem::replace(&mut self.along, bar) == bar { return Ok(()) }
        self.show()
    }
    /// Whether to show the name. One that the user sent away stays away, as something plays.
    fn greets(&self) -> bool { (self.called || self.along) && !self.name.is_empty() && !self.mind.is_away() }

    /// Shows the current state. Draws only what changed.
    fn show(&mut self) -> Result<()> {
        let shown = if self.mind.is_open() { self.tab } else if self.news.is_some() { Shown::News } else if self.busy() { Shown::Closed } else if self.greets() { Shown::Named } else { Shown::Away };
        let ready = self.glance(shown);
        let (page, rail) = (self.page(shown, ready), self.rail(shown));
        let (t, set) = (self.theme.clone(), self.set.clone());
        self.stage.show(&self.g, &t, &set, shown, page, rail)?;
        let gone = self.lit.filter(|l| !self.items().iter().any(|i| i.active() && i.part == *l));
        if gone.is_some() { self.lit = if self.keyboard { self.first() } else { None } }
        self.shine()?;
        self.tell();
        let runs = matches!(shown, Shown::Music | Shown::Home) && self.media().is_some_and(|m| m.playing && m.time.is_some());
        if runs { timer(self.control, TIMER_SECOND, 1000) } else { cancel_timer(self.control, TIMER_SECOND) }
        self.arm();
        // Where the letters appear that are still being put together, as in Japanese.
        if let Some([x, y]) = self.caret() { self.stage.input.typing_at(x as i32, y as i32) }
        Ok(())
    }
    /// Where the cursor of what is typed is, inside the input window.
    fn caret(&self) -> Option<[f32; 2]> {
        let s = self.stage.monitor.scale;
        let p = self.typing?;
        let on = |[x, y]: [f32; 2]| [self.stage.at.0 + x * s, self.stage.at.1 + y * s];
        if let Part::Row(_) = p { return Some(on(self.heights.place(&self.g, &self.pad, s, self.skip))) }
        let (i, l) = (self.items().iter().find(|i| i.part == p)?, self.field(p)?);
        let along = self.g.text_at(l.text(), Font::Text, self.theme.size.body * s, l.cursor()) - draw::shift(&self.g, &self.theme, l, i.area[2], s);
        let [x, y] = on([i.area[0] + FIELD[0], i.area[1] + i.area[3] - 6.]);
        Some([x + along, y])
    }
    /// Wakes up when a time that can be seen changes, or the focus timer is over.
    fn arm(&self) {
        let how = match self.stage.shown {
            _ if self.stage.hidden => Watched::No,
            Some(Shown::Timer | Shown::Home) => Watched::Seconds,
            Some(Shown::Closed | Shown::News) => Watched::Minutes,
            _ => Watched::No,
        };
        match self.times.wait(system::ticks(), how) { Some(ms) => timer(self.control, TIMER_TIMES, ms), None => cancel_timer(self.control, TIMER_TIMES) }
    }
    fn tick(&mut self) -> Result<()> {
        if self.times.focus.ring(system::ticks()) {
            if self.set.sound { system::chime() }
            let f = self.times.focus;
            if !f.rests() { self.spent(f.length()) }
            self.say(News::Time(f.length(), f.rests()))?;
        }
        self.show()
    }
    /// The focus timer is over or was put back after so many minutes, which went into its task.
    fn spent(&mut self, minutes: i64) {
        let Some(id) = self.on.take() else { return };
        if minutes > 0 { self.tasks.spend(id, minutes as u32); self.keep(0) }
    }
    /// Tasks (0) or notes (1) changed. They are saved a moment later, not with each letter.
    fn keep(&mut self, what: usize) { self.changed[what] = true; timer(self.control, TIMER_SAVE, 700) }
    /// Hands over what has to be saved.
    fn put_away(&mut self) {
        cancel_timer(self.control, TIMER_SAVE);
        let [tasks, notes] = std::mem::take(&mut self.changed);
        // A text is always a valid file, so there is nothing to say if that fails.
        if tasks && let Ok(t) = toml_of(&self.tasks) { self.files[0].put(t) }
        if notes && let Ok(t) = toml_of(&self.notes) { self.files[1].put(t) }
    }
    fn save(&mut self) {
        let was = self.changed;
        self.put_away();
        for (f, _) in self.files.iter().zip(was).filter(|f| f.1) { self.worker.send(Job::Save(f.clone())) }
    }

    /// What is typed into a field.
    fn field(&self, p: Part) -> Option<&Line> { match p { Part::Search => Some(&self.line), Part::Find => Some(&self.note_line), Part::NewTask => Some(&self.task_line), Part::Row(_) => Some(&self.pad.row().line), _ => None } }
    fn field_mut(&mut self, p: Part) -> Option<&mut Line> { match p { Part::Search => Some(&mut self.line), Part::Find => Some(&mut self.note_line), Part::NewTask => Some(&mut self.task_line), Part::Row(_) => Some(self.pad.line()), _ => None } }
    /// What was copied, or what is typed or chosen, changed.
    fn find(&mut self) { self.found = self.clips.find(self.line.text(), content::filter(self.only)); self.stay() }
    /// How many things the page has, how many of them fit, and in rows of how many.
    fn many(&self) -> (usize, usize, usize) {
        match self.tab {
            Shown::Files => (self.shelf.len(), content::FILES, content::FILE_ROW),
            Shown::Clips => (self.found.len(), content::CLIPS, content::CLIP_ROW),
            Shown::Tasks => (self.tasks.all().len(), content::TASKS, 1),
            Shown::Notes => (self.notes.find(self.note_line.text()).len(), content::NOTES, 1),
            Shown::Agents if self.view == View::Alerts => (self.agents.alerts().len(), content::ALERTS, 1),
            Shown::Agents if self.view == View::Sessions => (self.agents.sessions().len(), content::SESSIONS, 2),
            _ => (0, 1, 1),
        }
    }
    /// Keeps the first thing that is shown among those that there are.
    fn stay(&mut self) { let (n, fit, step) = self.many(); self.first = rows(self.first, n, fit, step).start }
    /// Something was typed.
    fn typed(&mut self) -> Result<()> {
        match self.typing {
            Some(Part::Search) => { self.first = 0; self.find() }
            Some(Part::Find) => self.first = 0,
            Some(Part::Row(_)) => return self.wrote(),
            _ => {}
        }
        self.show()
    }
    fn clip(&self, i: u16) -> Option<usize> { self.found.get(i as usize).copied() }
    fn pin(&mut self, at: usize) -> Result<()> {
        let Some(was) = self.clips.get(at).cloned() else { return Ok(()) };
        Rc::make_mut(&mut self.clips).pin(at);
        self.find();
        // Pinned ones come first, so it went somewhere else. The keyboard goes along.
        if self.keyboard && let Some(to) = self.found.iter().position(|i| self.clips.get(*i).is_some_and(|c| same(c, &was))) {
            let (n, fit, step) = self.many();
            if !rows(self.first, n, fit, step).contains(&to) { self.first = rows(to, n, fit, step).start }
            self.lit = Some(match self.lit { Some(Part::Pin(_)) => Part::Pin(to as u16), _ => Part::Clip(to as u16) });
        }
        self.show()
    }

    /// The rows of the note changed, or its cursor went somewhere.
    fn wrote(&mut self) -> Result<()> {
        if let Some(id) = self.open && self.notes.write(id, self.pad.text(), system::now_ms()) { self.keep(1); self.first = 0 }
        self.at_cursor()
    }
    /// The keyboard goes along with the cursor of the note, and so does what can be seen of it.
    fn at_cursor(&mut self) -> Result<()> {
        let here = Some(Part::Row(self.pad.at() as u16));
        (self.typing, self.lit, self.keyboard) = (here, here, true);
        self.skip = self.heights.follow(&self.g, &self.pad, self.stage.monitor.scale, self.skip);
        self.show()
    }
    fn open_note(&mut self, id: Option<u32>) {
        (self.sure, self.open, self.skip) = (false, id, 0.);
        self.pad = id.and_then(|id| self.notes.get(id)).map_or_else(Pad::default, |n| Pad::new(&n.text));
        // One that nothing was written into isn't kept.
        if self.notes.sweep(id) { self.keep(1) }
    }
    /// Keys while a note is written. Returns false for those that do what they do elsewhere.
    fn write(&mut self, key: Key, with: platform::With) -> Result<bool> {
        let before = (matches!(key, Key::Enter | Key::Paste)).then(|| self.pad.clone());
        let s = self.stage.monitor.scale;
        match key {
            Key::Up | Key::Down => if let Some((row, at)) = self.heights.line_away(&self.g, &self.pad, s, key == Key::Down) { self.pad.go(row, at, with.shift) } else if key == Key::Down { self.pad.end() } else { self.pad.go(0, 0, false) }
            Key::Home if with.ctrl => self.pad.go(0, 0, false),
            Key::End if with.ctrl => self.pad.end(),
            Key::Left | Key::Right if !with.shift && self.pad.cross(key == Key::Right) => {}
            Key::Enter => self.pad.enter(),
            Key::Back => { self.pad.back(with.ctrl); }
            Key::Delete => { self.pad.delete(with.ctrl); }
            Key::Paste => if let Some(t) = clipboard::paste() { self.pad.insert(&t) },
            _ => if ui::text::edit(self.pad.line(), key, with).is_none() { return Ok(false) }
        }
        // There is an end to how long a note can be.
        if let Some(was) = before && self.pad.text().len() > note::LONGEST { self.pad = was }
        self.wrote()?;
        Ok(true)
    }
    fn add_task(&mut self) -> Result<()> {
        if self.tasks.add(self.task_line.text(), system::today()) { self.task_line.clear(); self.keep(0) }
        self.show()
    }
    /// Works on a task with the focus timer.
    fn begin(&mut self, id: u32) -> Result<()> {
        let Some(t) = self.tasks.get(id).filter(|_| self.times.focus.can_set()) else { return Ok(()) };
        let (f, left) = (&mut self.times.focus, t.estimate.saturating_sub(t.spent) as i64);
        f.reset();
        f.choose(false);
        // As long as it was planned, or what is left of that.
        if t.estimate > 0 { f.set(if left > 0 { left } else { t.estimate as i64 }.min(LONGEST)) }
        f.toggle(system::ticks());
        self.on = Some(id);
        self.turn(Shown::Timer)
    }

    /// Puts it on the clipboard again, and gets out of the way.
    fn copy_again(&mut self, c: &Clip) -> Result<()> {
        let done = match &c.what { ClipWhat::Text => clipboard::copy(&c.text), ClipWhat::Files(f) => files::copy(f), ClipWhat::Picture(p) => { clipboard::copy_picture(p.clone()); true } };
        self.leave()?;
        if done { self.say(News::Copied) } else { Ok(()) }
    }

    fn items(&self) -> &[Item] { &self.stage.all }
    /// Where the keyboard starts: on what the page is for.
    fn first(&self) -> Option<Part> {
        let has = |p: Part| self.items().iter().any(|i| i.active() && i.part == p);
        // Never on an answer, so that one more press of Enter doesn't give it.
        if self.stage.shown == Some(Shown::Agents) { return Some(Part::Agents) }
        [Part::Play, Part::Search, Part::File(self.first as u8), Part::Focus, Part::NewTask, Part::Row(self.pad.at() as u16), Part::Find, Part::NewNote, Part::TurnOn].into_iter().find(|p| has(*p)).or(self.items().iter().find(|i| i.active()).map(|i| i.part))
    }
    /// The control after or before the one that has the keyboard.
    fn next(&self, by: isize) -> Option<Part> {
        let all: Vec<Part> = self.items().iter().filter(|i| i.active()).map(|i| i.part).collect();
        let n = all.len() as isize;
        let at = self.lit.and_then(|l| all.iter().position(|p| *p == l)).map_or(if by > 0 { -1 } else { n }, |i| i as isize);
        (n > 0).then(|| all[(at + by).rem_euclid(n) as usize])
    }

    /// Goes from one state of mind to the next, and does what comes with opening and closing.
    fn think(&mut self, f: impl FnOnce(&mut Mind)) -> Result<()> {
        let was = self.mind;
        f(&mut self.mind);
        if was == self.mind { return Ok(()) }
        if self.mind.is_open() != was.is_open() {
            if self.mind.is_open() {
                self.watch.notch(Some(true));
                self.tab = self.choose_page();
                self.opened();
                self.agents.tidy(agents::there);
                self.news = None;
                cancel_timer(self.control, TIMER_NEWS);
            } else { self.closed() }
        }
        self.show()
    }
    fn closed(&mut self) {
        self.watch.notch(Some(false));
        self.called &= self.mind.inside();
        (self.lit, self.keyboard, self.pressed, self.drag, self.held, self.first, self.ruling) = (None, false, None, false, None, 0, None);
        (self.typing, self.selecting, self.picked, self.only, self.sure) = (None, false, None, 0, false);
        self.line.clear();
        self.note_line.clear();
        self.find();
        if self.notes.sweep(None) { self.keep(1) }
        if self.changed.contains(&true) { self.save() }
    }
    /// A page came into sight.
    fn opened(&mut self) {
        match self.tab {
            Shown::Files => self.check_files(),
            Shown::Home => self.month = system::today().month_away(0),
            Shown::Notes if self.open.is_none_or(|id| self.notes.get(id).is_none()) => { let first = self.notes.find("").first().map(|n| n.id); self.open_note(first) },
            _ => {}
        }
    }
    /// Closes, and gives the keyboard back if the notch had it.
    fn leave(&mut self) -> Result<()> { self.leave_by(Mind::close) }
    fn leave_by(&mut self, how: fn(&mut Mind)) -> Result<()> {
        let back = self.back;
        if self.mind.has_keys() && back != 0 && !apps::minimized(back) { apps::focus(back) }
        self.think(how)
    }
    fn wait(&self, ms: Option<u32>) { match ms { Some(ms) => timer(self.control, TIMER_MIND, ms), None => cancel_timer(self.control, TIMER_MIND) } }
    /// Opens or closes for the keyboard.
    fn toggle(&mut self) -> Result<()> {
        if self.stage.hidden { return Ok(()) }
        if self.mind.has_keys() { return self.leave() }
        self.take_keys()?;
        let first = self.first();
        self.light(first, true)
    }
    /// The keyboard comes here, and goes back when the notch closes.
    fn take_keys(&mut self) -> Result<()> {
        if self.mind.has_keys() { return Ok(()) }
        self.back = apps::front().map_or(0, |f| f.0);
        self.wait(None);
        self.think(Mind::toggle)?;
        // After a click, Windows may not let us have the keyboard as easily as after a shortcut.
        self.stage.input.take_over();
        self.raise();
        Ok(())
    }

    fn say(&mut self, n: News) -> Result<()> {
        // One that was sent away says only what the user is waiting for.
        if self.mind.is_away() && !n.asked_for() { return Ok(()) }
        // An open notch already shows it, and nobody sees a hidden one.
        if !(self.set.news || n.asked_for()) || self.mind.is_open() || self.stage.hidden { return Ok(()) }
        timer(self.control, TIMER_NEWS, n.time());
        self.news = Some(n);
        self.show()
    }
    fn learn(&mut self, s: &Status) -> Result<()> {
        let was = self.status.replace(s.clone());
        // Where the track is now, within what one step of the slider is.
        if !self.drag && let (Some(h), Some(now)) = (self.held, self.track()) && now.abs_diff(h) <= 1 { self.held = None }
        // A track that is paused goes out of sight after a while.
        let plays = |s: &Status| s.media.as_ref().is_some_and(|m| m.playing);
        if plays(s) { self.lingers = false; cancel_timer(self.control, TIMER_LINGER) }
        else if was.as_ref().is_some_and(plays) { self.lingers = true; timer(self.control, TIMER_LINGER, LINGER) }
        if self.mind.is_away() {
            match &s.media {
                Some(m) if m.app == self.quiet => cancel_timer(self.control, TIMER_BACK),
                Some(_) => self.mind.back(),
                None => if was.as_ref().is_some_and(|w| w.media.is_some()) { timer(self.control, TIMER_BACK, PAUSE) }
            }
        }
        if let Some(was) = was {
            let charge = |s: &Status| s.battery.map(|b| (b.percent, b.plugged_in));
            if let (Some(a), Some(b)) = (charge(&was), charge(s)) && let Some(n) = power(a, b) {
                // What keeps the screen on would empty it.
                if matches!(n, News::Low(_)) { self.awake = None }
                return self.say(n);
            }
            if let Some(name) = s.headphones.clone().filter(|_| was.headphones != s.headphones) { return self.say(News::Headphones(name)) }
        }
        self.show()
    }
    /// How much of the track has played, in percent, as the player says.
    fn track(&self) -> Option<u8> { let m = self.status.as_ref()?.media.as_ref().filter(|m| m.seek)?; Some((m.time?.part(m.playing, system::now_ms()) * 100.).round() as u8) }

    /// Files that were moved or deleted meanwhile go away.
    fn check_files(&self) { if !self.shelf.is_empty() { self.finder.missing(self.shelf.paths()) } }
    /// Asks for pictures that aren't there yet, and forgets those of files that are gone.
    fn look_at_files(&mut self) {
        let paths = self.shelf.paths();
        self.thumbs.retain(|p, _| paths.contains(p));
        let size = (THUMB * self.stage.monitor.scale).round() as u32;
        for p in paths.iter().filter(|p| !self.thumbs.contains_key(*p)) { self.finder.thumb(p, size) }
    }
    /// The files changed.
    fn filed(&mut self) -> Result<()> {
        let paths = self.shelf.paths();
        if let Some(p) = &mut self.picked { p.retain(|p| paths.contains(p)) }
        if self.tab == Shown::Files { self.stay() }
        self.look_at_files();
        self.show()
    }
    /// The files that a part stands for.
    fn paths(&self, p: Part) -> Vec<String> {
        match p {
            // Any of those that are chosen stands for all of them.
            Part::File(i) if self.picked.as_ref().is_some_and(|p| self.shelf.all().get(i as usize).is_some_and(|e| p.contains(&e.path))) => self.chosen(),
            Part::File(i) => self.shelf.all().get(i as usize).map(|e| vec![e.path.clone()]).unwrap_or_default(),
            Part::All => self.chosen(),
            Part::Clip(i) => match self.clip(i).and_then(|c| self.clips.get(c)).map(|c| &c.what) { Some(ClipWhat::Files(f)) => f.clone(), _ => vec![] },
            Part::Open if matches!(self.news, Some(News::Shot | News::Download)) => self.shelf.all().first().map(|e| vec![e.path.clone()]).unwrap_or_default(),
            _ => vec![],
        }
    }
    /// The files that are chosen, or all if none can be, in the order they are shown.
    fn chosen(&self) -> Vec<String> { let mut v = self.shelf.paths(); if let Some(p) = &self.picked { v.retain(|f| p.contains(f)) } v }
    /// Something came by itself. Returns whether it is new here.
    fn comes(&mut self, path: &str, how: Came) -> Result<bool> { let new = self.shelf.come(path, how); if new { self.filed()? } Ok(new) }
    fn take(&mut self, paths: &[String]) -> Result<()> {
        self.shelf.add(paths);
        self.first = 0;
        self.filed()
    }
    fn turn(&mut self, to: Shown) -> Result<()> {
        if self.tab == to { return Ok(()) }
        self.tab = to;
        (self.first, self.typing, self.picked, self.sure) = (0, None, None, false);
        self.opened();
        if self.changed.contains(&true) { self.save() }
        let keyboard = self.keyboard;
        self.show()?;
        // The keyboard stays on the button that was pressed.
        if keyboard { self.light(PAGES.iter().find(|p| p.0 == to).map(|p| p.1), true) } else { Ok(()) }
    }
    /// Goes through what the page has, by so many rows.
    fn page_by(&mut self, by: isize) -> Result<()> {
        let (n, fit, step) = self.many();
        let to = rows(self.first.saturating_add_signed(by * step as isize), n, fit, step).start;
        if to == self.first { return Ok(()) }
        self.first = to;
        self.show()
    }
    /// The wheel, over whatever is under the pointer.
    fn wheel(&mut self, up: bool) -> Result<()> {
        let [x, y] = self.over_at;
        let over = |p: Part| self.items().iter().any(|i| i.part == p && i.active() && i.contains(x, y));
        if over(Part::Ruler) { return self.rule(self.times.focus.length() + if up { 1 } else { -1 }) }
        if self.tab == Shown::Notes && in_area(SHEET, [x, y]) {
            let to = self.heights.within(&self.g, &self.pad, self.stage.monitor.scale, self.skip + if up { -SCROLL } else { SCROLL });
            if to == self.skip { return Ok(()) }
            self.skip = to;
            // The keyboard is where the cursor is, which may be out of sight now.
            return self.show();
        }
        self.page_by(if up { -1 } else { 1 })
    }
    /// How long the focus timer takes, in minutes.
    fn rule(&mut self, minutes: i64) -> Result<()> { self.times.focus.set(minutes); self.show() }

    fn open_menu(&mut self, part: Part, keyboard: bool) -> Result<()> {
        let of = match part {
            Part::Clip(i) => self.clip(i).and_then(|c| self.clips.get(c)).cloned().map(Of::Clip),
            Part::File(i) => self.shelf.all().get(i as usize).map(|e| Of::File(e.path.clone())),
            Part::More(id) => self.tasks.get(id).map(|t| Of::Task(t.id)),
            _ => None,
        };
        let (Some(of), Some(i)) = (of, self.items().iter().find(|i| i.part == part)) else { return Ok(()) };
        let s = self.stage.monitor.scale;
        let at = (self.stage.monitor.free.left + (self.stage.mid + (i.area[0] - self.stage.wide() / 2. + 8.) * s) as i32, self.stage.monitor.free.top + (self.stage.at.1 + (i.area[1] + i.area[3] - if matches!(of, Of::Task(_)) { 4. } else { 20. }) * s) as i32);
        let (name, rows) = match &of {
            Of::Clip(c) => {
                let mut v = vec![Row::new("Copy", Act::Copy)];
                match c.kind() { ClipKind::Link => v.push(Row::new("Open link", Act::Open)), ClipKind::File => v.extend([Row::new("Show in folder", Act::Folder), Row::new("Keep in Files", Act::Open)]), _ => {} }
                v.extend([Row::new(if c.pinned { "Unpin" } else { "Pin" }, Act::Pin), Row::Line, Row::new("Remove from notch", Act::Remove)]);
                ("Copied", v)
            }
            Of::File(_) => ("File", vec![Row::new("Open", Act::Open), Row::new("Show in folder", Act::Folder), Row::new("Copy", Act::Copy), Row::new("Pack into a ZIP archive", Act::Zip), Row::Line, Row::new("Remove from notch", Act::Remove)]),
            Of::Task(id) => {
                let (t, today) = (self.tasks.get(*id).cloned().unwrap_or_default(), system::today());
                let day = |name: &str, n: Option<u32>| Row::check(name, t.due == n.map(|n| today.plus(n)), Act::Due(n));
                let plan = |name: &str, n| Row::check(name, t.estimate == n, Act::Plan(n));
                ("Task", vec![day("Due today", Some(0)), day("Due tomorrow", Some(1)), day("Due in a week", Some(7)), day("No day", None), Row::Line, plan("Takes 15 min", 15), plan("Takes 30 min", 30), plan("Takes 1 h", 60), plan("No plan", 0), Row::Line, Row::new("Delete", Act::Remove)])
            }
            Of::Notch => return Ok(()),
        };
        self.ask(of, name, at, rows, keyboard)
    }
    /// The menu of the notch itself, at a place in the input window or else below it. Does what dragging does.
    fn open_places(&mut self, at: Option<(i32, i32)>) -> Result<()> {
        let r = self.stage.input.area();
        let (x, y) = at.unwrap_or(((r.right - r.left) / 2, (40. * self.stage.monitor.scale) as i32));
        let rows = [("At the left", Some(0.)), ("In the middle", None), ("At the right", Some(1.))].map(|(name, at)| Row::check(name, self.set.at == at, Act::Place(at)));
        self.ask(Of::Notch, "Place of the notch", (r.left + x, r.top + y), rows.into(), at.is_none())
    }
    fn ask(&mut self, of: Of, name: &str, at: (i32, i32), rows: Vec<Row<Act>>, keyboard: bool) -> Result<()> {
        // Opened with the pointer, the notch doesn't have the keyboard, so another app has.
        if !self.mind.has_keys() { self.back = apps::front().map_or(0, |f| f.0) }
        // The notch stays while its menu is open.
        let ms = self.mind.hold(true);
        self.wait(ms);
        self.menu = Some((Menu::open(&self.g, &self.plain, self.stage.monitor.scale, name, at, From::Below, self.stage.monitor.free, rows, keyboard)?, of));
        Ok(())
    }
    fn close_menu(&mut self, give_back: bool) -> Result<()> {
        self.menu = None;
        if self.mind.has_keys() { if give_back { self.stage.input.activate(); } else { return self.think(Mind::close) } }
        else if give_back && self.back != 0 && !apps::minimized(self.back) { apps::focus(self.back) }
        let ms = self.mind.hold(false);
        self.wait(ms);
        Ok(())
    }
    fn act(&mut self, a: Act, of: Of) -> Result<()> {
        match of {
            Of::Notch => {
                let Act::Place(at) = a else { return Ok(()) };
                self.set.at = at;
                self.out.push(Request::Place(at));
                // With nothing to show, it comes out for a moment to say where it is now.
                self.called = true;
                timer(self.control, TIMER_CALL, OPEN_NAMED);
                self.show()
            }
            Of::Task(id) => {
                match a { Act::Due(n) => self.tasks.due(id, n.map(|n| system::today().plus(n))), Act::Plan(n) => self.tasks.plan(id, n), Act::Remove => self.tasks.remove(id), _ => return Ok(()) }
                self.keep(0);
                self.stay();
                self.show()
            }
            Of::Clip(c) => {
                // More may have been copied while the menu was open.
                let at = self.found.iter().copied().find(|i| self.clips.get(*i).is_some_and(|o| same(o, &c)));
                let files = if let ClipWhat::Files(f) = &c.what { f.clone() } else { vec![] };
                match a {
                    Act::Copy => self.copy_again(&c),
                    Act::Pin => at.map_or(Ok(()), |i| self.pin(i)),
                    Act::Remove => self.forget_clip(at),
                    Act::Open if c.kind() == ClipKind::Link => { let t = c.text.trim(); self.worker.send(Job::Open(if t.contains("://") { t.into() } else { format!("https://{t}") })); self.think(Mind::close) }
                    Act::Open => self.take(&files),
                    Act::Folder => { if let Some(f) = files.first() { self.finder.show(f) } self.think(Mind::close) }
                    _ => Ok(()),
                }
            }
            Of::File(path) => match a {
                Act::Open => { self.worker.send(Job::Open(path)); self.think(Mind::close) }
                Act::Folder => { self.finder.show(&path); self.think(Mind::close) }
                Act::Copy => { files::copy(&[path]); Ok(()) }
                Act::Zip => self.zip(vec![path]),
                Act::Remove => { self.shelf.remove(&path); self.filed() }
                _ => Ok(()),
            },
        }
    }
    fn zip(&mut self, paths: Vec<String>) -> Result<()> {
        if paths.is_empty() || self.pack == Pack::Runs { return Ok(()) }
        self.finder.pack(paths);
        (self.pack, self.picked) = (Pack::Runs, None);
        self.show()
    }

    fn forget_clip(&mut self, at: Option<usize>) -> Result<()> { if let Some(i) = at { Rc::make_mut(&mut self.clips).remove(i); self.find() } self.show() }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        if let Some((m, _)) = &mut self.menu {
            let ours = match e {
                Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::Key { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } => *win == m.id(),
                _ => false,
            };
            if ours {
                match m.handle(&self.g, e)? {
                    Outcome::Open => return Ok(()),
                    Outcome::Closed => return self.close_menu(!matches!(e, Event::Deactivated { .. })),
                    Outcome::Picked(a) => { let of = self.menu.take().map(|m| m.1); self.close_menu(true)?; return of.map_or(Ok(()), |of| self.act(a, of)) }
                }
            }
        }
        let win = match *e {
            Event::Status(ref s) => return self.learn(s),
            Event::Timer(TIMER_MIND) => return self.think(Mind::due),
            Event::Timer(TIMER_NEWS) => { self.news = None; return self.show() }
            Event::Timer(TIMER_BACK) => return if self.media().is_some() { Ok(()) } else { self.think(Mind::back) },
            Event::Timer(TIMER_SECOND) => return self.show(),
            Event::Timer(TIMER_SETTLE) => { if !self.drag { self.held = None } return self.show() }
            Event::Timer(TIMER_CALL) => { self.called = self.mind.inside(); return self.show() }
            Event::Person(ref name) => { self.name = first_name(name); return self.show() }
            Event::Timer(TIMER_LINGER) => { self.lingers = false; return self.show() }
            // The PC may have slept past the end.
            Event::Timer(TIMER_TIMES) => return self.tick(),
            Event::ClockChanged => { self.week = system::week(); return self.tick() }
            Event::Timer(TIMER_SAVE) => { self.save(); return Ok(()) }
            Event::Copied(ref c) => {
                // One may still have been on its way when the user turned it off.
                if !self.set.clips { return Ok(()) }
                if *c != Taken::Other && Rc::make_mut(&mut self.clips).take(c.clone(), system::now_ms()) { self.find() }
                if self.mind.is_open() { return if self.tab == Shown::Clips { self.show() } else { Ok(()) } }
                // Unlike a text that was picked here, this can be turned off. It never takes the place of something else:
                // a screenshot, for one, is copied and saved at the same time.
                let quiet = self.mind.is_away() || !self.set.news || !matches!(self.news, None | Some(News::Copied));
                return if quiet { Ok(()) } else { self.say(News::Copied) };
            }
            Event::Screenshot(ref path) => return if self.comes(path, Came::Shot)? { self.say(News::Shot) } else { Ok(()) },
            Event::Download(ref path) => {
                // One may still have been on its way when the user turned it off.
                return if self.set.downloads && self.comes(path, Came::Download)? { self.say(News::Download) } else { Ok(()) };
            }
            Event::Packed(ref to) => {
                self.pack = if to.is_some() { Pack::No } else { Pack::Failed };
                if let Some(p) = to { self.take(std::slice::from_ref(p))? } else { self.show()? }
                return self.say(News::Packed(to.is_some()));
            }
            Event::Thumb { ref path, size, ref pixels } => {
                if !self.shelf.all().iter().any(|e| e.path == *path) { return Ok(()) }
                self.thumbs.insert(path.clone(), Arc::new(Thumb { size, pixels: pixels.clone() }));
                return self.show();
            }
            Event::Missing(ref gone) => {
                let was = self.shelf.len();
                for p in gone { self.shelf.remove(p) }
                return if self.shelf.len() == was { Ok(()) } else { self.filed() };
            }
            Event::Agent(id, ref said) => return self.hear(id, said),
            Event::AgentGone(id) => return if self.agents.gone(id) { self.hush(); self.show() } else { Ok(()) },
            Event::Timer(TIMER_READY) => return self.show(),
            Event::Hotkey(HOTKEY) => return self.toggle(),
            Event::Foreground | Event::Fullscreen { .. } => {
                self.refresh_fullscreen();
                if let Some((f, _)) = apps::front() { self.flashing.seen(f) }
                return self.looked();
            }
            Event::WindowList(ref w) => {
                self.windows = w.iter().map(|w| (w.handle, w.app.name.clone())).collect();
                self.flashing.keep(w);
                return self.looked();
            }
            Event::Attention(w) => return self.flashes(w),
            Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::Key { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } | Event::Set { win, .. } => win,
            Event::RightUp { win, .. } | Event::Wheel { win, .. } | Event::Typed { win, .. } | Event::DragOver { win, .. } | Event::DragLeave { win } | Event::Files { win, .. } | Event::Dragged { win, .. } => win,
            _ => return Ok(()),
        };
        if win != self.stage.input.id() { return Ok(()) }
        match *e {
            Event::Move { x, y, .. } => {
                let far = FAR * self.stage.monitor.scale;
                if let Some((paths, ..)) = self.grab.take_if(|g| ((x - g.1) as f32).hypot((y - g.2) as f32) > far) {
                    (self.pressed, self.carrying) = (None, true);
                    files::drag(win, paths);
                    return self.shine();
                }
                if let Some(s) = &mut self.stage.slide {
                    let by = (x - s.x) as f32;
                    s.moved |= by.abs() > far;
                    let (moved, to) = (s.moved, s.from + by);
                    return if moved { self.slide(to) } else { Ok(()) };
                }
                if !self.mind.inside() {
                    // A click on the name of an app goes there, so the notch must not open first.
                    // Where it is hidden, the pointer may have come for something else. A click still opens it, whatever is in it.
                    let idle = self.idle();
                    let ms = self.mind.enter(self.set.hover && !matches!(self.news, Some(News::Attention(_))) && (!idle || PAGES.iter().any(|p| self.useful(p.0))));
                    self.wait(ms.map(|ms| if self.mind.is_away() { OPEN_HIDDEN } else if idle { OPEN_NAMED } else { ms }));
                    timer(self.control, TIMER_CALL, COME_AFTER);
                }
                self.over_at = self.on_page(x, y);
                if self.drag { let v = self.value(x); return self.choose(v) }
                if let Some(r) = &mut self.ruling {
                    let by = (x - r.x) as f32 / self.stage.monitor.scale;
                    r.moved |= by.abs() > 3.;
                    let to = r.from - (by / MINUTE).round() as i64;
                    return if r.moved && to != self.times.focus.length() { self.rule(to) } else { Ok(()) };
                }
                if self.selecting && let Some(p) = self.typing {
                    if let Part::Row(_) = p { let (row, at) = self.spot(); if row == self.pad.at() { self.pad.go(row, at, true); return self.at_cursor() } return Ok(()) }
                    let at = self.letter(p, x);
                    if let Some(l) = self.field_mut(p) { l.go_to(at, true) }
                    return self.show();
                }
                // It may open under a resting pointer. Only real movement takes over from the keyboard.
                if self.pointer.moved(x, y) { let at = self.at(x, y); self.light(at, false)? }
                Ok(())
            }
            // During a drag, the drag says where the pointer is.
            Event::Leave { .. } if self.over || self.carrying => Ok(()),
            // Whether it has left is asked once it lets go.
            Event::Leave { .. } if self.stage.slide.is_some() => Ok(()),
            // Files from here go somewhere else, so the notch gets out of the way.
            Event::DragOver { .. } if self.carrying => Ok(()),
            Event::DragOver { .. } => {
                self.stage.drops.accept(true);
                if self.over { return Ok(()) }
                self.over = true;
                self.wait(None);
                if self.mind.is_open() { self.turn(Shown::Files)?; self.mind.enter(true); return self.show() }
                self.think(|m| { m.enter(true); m.press() })
            }
            Event::DragLeave { .. } => {
                let was = std::mem::take(&mut self.over);
                let ms = self.mind.leave();
                self.wait(ms);
                if was { self.show() } else { Ok(()) }
            }
            Event::Files { ref paths, .. } => { self.over = false; self.take(paths) }
            Event::Dragged { .. } => {
                self.carrying = false;
                // Whether the pointer is still here comes next.
                Ok(())
            }
            Event::RightUp { x, y, .. } => match self.at(x, y) { Some(p @ (Part::File(_) | Part::Clip(_) | Part::More(_))) => self.open_menu(p, false), Some(Part::Check(id) | Part::Begin(id)) if self.tab == Shown::Tasks => self.open_menu(Part::More(id), false), None | Some(Part::Open) if self.stage.slide.is_none() => self.open_places(Some((x, y))), _ => Ok(()) },
            Event::Wheel { by, .. } => self.wheel(by > 0.),
            // Letters go to the note or the field of a page wherever the keyboard is. The space bar presses a button.
            Event::Typed { ref text, .. } if self.typing.is_some() || text != " " && self.types_to().is_some() => {
                if self.typing.is_none() { let to = self.types_to(); self.light(to, true)? }
                match self.typing {
                    Some(Part::Row(_)) => { if self.pad.text().len() + text.len() <= note::LONGEST { self.pad.insert(text) } }
                    Some(p) => if let Some(l) = self.field_mut(p) { l.insert(text) },
                    None => return Ok(()),
                }
                self.typed()
            }
            Event::Typed { ref text, .. } if text == " " => self.lit.map_or(Ok(()), |p| self.press(p)),
            Event::Leave { .. } => {
                let ms = self.mind.leave();
                self.wait(ms);
                timer(self.control, TIMER_CALL, CLOSE_AFTER);
                if self.drag { return Ok(()) }
                self.pressed = None;
                if self.keyboard { Ok(()) } else { self.light(None, false) }
            }
            Event::Down { x, y, .. } => {
                let at = self.at(x, y);
                if at == Some(Part::Seek) {
                    self.drag = true;
                    let ms = self.mind.hold(true);
                    self.wait(ms);
                    let v = self.value(x);
                    return self.choose(v);
                }
                self.over_at = self.on_page(x, y);
                if at == Some(Part::Ruler) {
                    self.ruling = Some(Ruling { x, from: self.times.focus.length(), moved: false });
                    let ms = self.mind.hold(true);
                    self.wait(ms);
                    return Ok(());
                }
                // Below its last row, the note begins at its end.
                let note = at.is_none() && self.tab == Shown::Notes && self.mind.is_open() && self.items().iter().any(|i| matches!(i.part, Part::Row(_))) && in_area(SHEET, self.over_at);
                if note || matches!(at, Some(Part::Row(_))) {
                    self.take_keys()?;
                    let (row, to) = self.spot();
                    self.pad.go(row, to, false);
                    self.selecting = true;
                    return self.at_cursor();
                }
                if let Some(p) = at.filter(|p| p.typed()) {
                    self.take_keys()?;
                    self.light(at, true)?;
                    let to = self.letter(p, x);
                    if let Some(l) = self.field_mut(p) { l.go_to(to, false) }
                    self.selecting = true;
                    return self.show();
                }
                self.pressed = at;
                self.grab = at.map(|p| (self.paths(p), x, y)).filter(|g| !g.0.is_empty());
                // The closed one can be moved, and an open one where there is nothing to press.
                if self.grab.is_none() && matches!(at, None | Some(Part::Open)) && self.stage.shown != Some(Shown::Away) {
                    self.stage.slide = Some(Slide { x, from: self.stage.mid, moved: false });
                    // It neither opens nor closes on the way.
                    let ms = self.mind.hold(true);
                    self.wait(ms);
                }
                self.light(at, false)?;
                self.shine()
            }
            Event::Up { x, y, .. } => {
                self.grab = None;
                if self.let_go(x, y)? { return Ok(()) }
                if std::mem::take(&mut self.selecting) { return Ok(()) }
                if let Some(r) = self.ruling.take() {
                    let ms = self.mind.hold(false);
                    self.wait(ms);
                    // A click goes to the minute under the pointer.
                    let Some(i) = self.items().iter().find(|i| i.part == Part::Ruler).filter(|_| !r.moved) else { return Ok(()) };
                    let to = r.from + ((self.on_page(x, y)[0] - i.area[0] - i.area[2] / 2.) / MINUTE).round() as i64;
                    return self.rule(to);
                }
                if std::mem::take(&mut self.drag) {
                    // The track jumps once, to where the pointer lets go.
                    if let Some(v) = self.held { self.seek(v) }
                    timer(self.control, TIMER_SETTLE, 700);
                    let ms = self.mind.hold(false);
                    self.wait(ms);
                    return Ok(());
                }
                let (at, was) = (self.at(x, y), self.pressed.take());
                self.shine()?;
                match at.filter(|_| at == was) { Some(p) => self.press(p), None => Ok(()) }
            }
            // Another app has the keyboard now, so there is nothing to give back.
            Event::Deactivated { .. } => if self.mind.has_keys() && self.menu.is_none() { self.think(Mind::close) } else { Ok(()) },
            Event::Access { id, focus, .. } => match self.items().iter().find(|i| i.part.id() == id && i.active()).map(|i| i.part) {
                // From a screen reader, so the keyboard goes along.
                Some(Part::Open) => if focus { Ok(()) } else { self.toggle() },
                Some(p) => if focus { self.light(Some(p), true) } else { self.press(p) },
                None => Ok(()),
            },
            Event::Set { ref value, id, .. } if id == Part::Seek.id() => match value {
                Value::Step(n) => self.nudge(n * STEP),
                Value::Number(v) => self.choose(v.round().clamp(0., 100.) as u8),
                Value::Text(_) => Ok(()),
            },
            Event::Set { ref value, id, .. } if id == Part::Ruler.id() => match value {
                Value::Step(n) => self.rule(self.times.focus.length() + *n as i64),
                Value::Number(v) => self.rule(v.round() as i64),
                Value::Text(_) => Ok(()),
            },
            Event::Set { value: Value::Text(ref s), id, .. } => {
                let Some(p) = self.items().iter().map(|i| i.part).find(|p| p.id() == id && p.typed()) else { return Ok(()) };
                self.light(Some(p), true)?;
                if let Some(l) = self.field_mut(p) { l.select_all(); l.insert(s) }
                self.typed()
            }
            // First what is typed goes, then the notch.
            Event::Key { key: Key::Escape, .. } if self.typing.is_some_and(|p| !matches!(p, Part::Row(_)) && self.field(p).is_some_and(|l| !l.is_empty())) => { if let Some(l) = self.typing.and_then(|p| self.field_mut(p)) { l.clear() } self.typed() }
            Event::Key { key: Key::Escape, .. } => self.leave(),
            Event::Key { key: Key::Tab, with, .. } if with.ctrl => {
                let at = PAGES.iter().position(|p| p.0 == self.tab).unwrap_or(0);
                self.turn(PAGES[(at + if with.shift { PAGES.len() - 1 } else { 1 }) % PAGES.len()].0)?;
                let first = self.first();
                self.light(first, true)
            }
            Event::Key { key, with, .. } if matches!(self.typing, Some(Part::Row(_))) && !matches!(key, Key::Tab | Key::Menu) => self.write(key, with).map(|_| ()),
            // The first one that fits is the one that was meant.
            Event::Key { key: Key::Enter, .. } if self.typing == Some(Part::Search) => self.press(Part::Clip(0)),
            Event::Key { key: Key::Enter, .. } if self.typing == Some(Part::NewTask) => self.add_task(),
            Event::Key { key: Key::Enter, .. } if self.typing == Some(Part::Find) => { let first = self.notes.find(self.note_line.text()).first().map(|n| n.id); first.map_or(Ok(()), |id| self.press(Part::Note(id))) }
            Event::Key { key, with, .. } if self.typing.is_some() && !matches!(key, Key::Tab | Key::Up | Key::Down | Key::Menu) => {
                let Some(l) = self.typing.and_then(|p| self.field_mut(p)) else { return Ok(()) };
                match ui::text::edit(l, key, with) { Some(true) => self.typed(), _ => self.show() }
            }
            Event::Key { key, with, .. } => {
                // The pointer may have been somewhere else meanwhile.
                if self.typing.is_some() { self.lit = self.typing }
                let slider = self.lit == Some(Part::Seek);
                let (ruler, long) = (self.lit == Some(Part::Ruler), self.times.focus.length());
                let by = match key {
                    Key::Left if slider => return self.nudge(-STEP),
                    Key::Right if slider => return self.nudge(STEP),
                    Key::Home if slider => return self.choose(0),
                    Key::End if slider => return self.choose(100),
                    Key::Left if ruler => return self.rule(long - if with.ctrl { 5 } else { 1 }),
                    Key::Right if ruler => return self.rule(long + if with.ctrl { 5 } else { 1 }),
                    Key::Home if ruler => return self.rule(1),
                    Key::End if ruler => return self.rule(LONGEST),
                    Key::Menu => return match self.lit { Some(p @ (Part::File(_) | Part::Clip(_) | Part::More(_))) => self.open_menu(p, true), Some(Part::Check(id) | Part::Begin(id)) if self.tab == Shown::Tasks => self.open_menu(Part::More(id), true), Some(p) if p.typed() => Ok(()), _ => self.open_places(None) },
                    Key::Copy if matches!(self.lit, Some(Part::Clip(_))) => return self.lit.map_or(Ok(()), |p| self.press(p)),
                    Key::Copy => { let p = self.lit.map(|p| self.paths(p)).unwrap_or_default(); if !p.is_empty() { files::copy(&p); } return Ok(()) }
                    Key::Paste => { let p = files::paste(); if !p.is_empty() { self.turn(Shown::Files)?; self.take(&p)?; let first = self.first(); return self.light(first, true) } return Ok(()) }
                    Key::Delete | Key::Back if matches!(self.lit, Some(Part::Clip(_))) => { let at = if let Some(Part::Clip(i)) = self.lit { self.clip(i) } else { None }; return self.forget_clip(at) }
                    Key::Delete if matches!(self.lit, Some(Part::Check(_))) => { if let Some(Part::Check(id)) = self.lit { self.tasks.remove(id); self.keep(0); self.stay() } return self.show() }
                    Key::Delete | Key::Back => { if let Some(p @ Part::File(_)) = self.lit { for path in self.paths(p) { self.shelf.remove(&path) } return self.filed() } return Ok(()) }
                    Key::Enter => return self.lit.map_or(Ok(()), |p| self.press(p)),
                    Key::Tab if with.shift => -1,
                    Key::Tab | Key::Right | Key::Down => 1,
                    Key::Left | Key::Up => -1,
                    _ => return Ok(()),
                };
                let to = self.next(by);
                self.light(to, true)
            }
            _ => Ok(()),
        }
    }

    /// A place in the input window as one on the page.
    fn on_page(&self, x: i32, y: i32) -> [f32; 2] { let s = self.stage.monitor.scale; [(x as f32 - self.stage.at.0) / s, (y as f32 - self.stage.at.1) / s] }
    /// The row and the letter of the note under the pointer.
    fn spot(&self) -> (usize, usize) { self.heights.hit(&self.g, &self.pad, self.stage.monitor.scale, self.skip, self.over_at[0], self.over_at[1]) }
    /// Where letters go that are typed while no field has the keyboard.
    fn types_to(&self) -> Option<Part> {
        let has = |p: Part| self.items().iter().any(|i| i.part == p && i.active());
        match self.tab { _ if !self.mind.is_open() => None, Shown::Clips => Some(Part::Search).filter(|p| has(*p)), Shown::Tasks => Some(Part::NewTask), Shown::Notes => [Part::Row(self.pad.at() as u16), Part::Find].into_iter().find(|p| has(*p)), _ => None }
    }
    fn at(&self, x: i32, y: i32) -> Option<Part> {
        let [x, y] = self.on_page(x, y);
        // A pin lies on its card.
        let hit = self.items().iter().filter(|i| i.active() && i.contains(x, y)).map(|i| i.part).max_by_key(|p| matches!(p, Part::Pin(_)));
        // The title above the cover leads to the same place.
        let title = |i: &&Item| matches!(i.look, Look::Player(player::Look::Headline { .. })) && i.contains(x, y);
        let hit = hit.or_else(|| self.items().iter().find(title).and_then(|_| self.items().iter().find(|i| i.part == Part::Source)).map(|i| i.part));
        // The closed notch is one button, up to the edge of the screen.
        hit.or((!self.stage.shown.is_some_and(Shown::open)).then_some(Part::Open))
    }
    /// Where in the line of a field the pointer is.
    fn letter(&self, p: Part, x: i32) -> usize {
        let s = self.stage.monitor.scale;
        let (Some(i), Some(l)) = (self.items().iter().find(|i| i.part == p), self.field(p)) else { return 0 };
        let from = self.stage.at.0 + (i.area[0] + FIELD[0]) * s;
        self.g.text_hit(l.text(), Font::Text, self.theme.size.body * s, x as f32 - from + draw::shift(&self.g, &self.theme, l, i.area[2], s))
    }
    fn value(&self, x: i32) -> u8 {
        let area = self.items().iter().find(|i| i.part == Part::Seek).map_or([0.; 4], |i| i.area);
        value_at((x as f32 - self.stage.at.0) / self.stage.monitor.scale, area[0] + content::HANDLE, area[2] - 2. * content::HANDLE)
    }
    fn nudge(&mut self, by: i32) -> Result<()> { match self.held.or(self.track()) { Some(v) => self.choose(step(v, by)), None => Ok(()) } }
    /// Shows a position in the track. Unless it is being dragged, the player goes there at once.
    fn choose(&mut self, v: u8) -> Result<()> {
        if self.held == Some(v) || self.track().is_none() { return Ok(()) }
        self.held = Some(v);
        if !self.drag { self.seek(v); timer(self.control, TIMER_SETTLE, 700) }
        self.show()
    }
    fn seek(&self, percent: u8) { if let Some(t) = self.status.as_ref().and_then(|s| s.media.as_ref()).and_then(|m| m.time) { self.watch.seek(t.length * percent as i64 / 100) } }

    fn press(&mut self, part: Part) -> Result<()> {
        match part {
            Part::None | Part::Said(_) | Part::Seek | Part::Ruler => {}
            Part::Open if matches!(self.news, Some(News::Attention(_))) => {
                (self.news, self.pointer) = (None, Pointer::default());
                cancel_timer(self.control, TIMER_NEWS);
                self.go_to(self.asker)?;
                return self.show();
            }
            Part::Open => { self.wait(None); return self.think(Mind::press) }
            p if p.tab() => if let Some(p) = PAGES.iter().find(|p| p.1 == part) { return self.turn(p.0) },
            Part::Track => return self.turn(Shown::Music),
            Part::Search | Part::Find | Part::NewTask => { self.take_keys()?; return self.light(Some(part), true) }
            Part::Row(n) => { self.take_keys()?; let at = self.pad.rows().get(n as usize).map_or(0, |r| r.line.cursor()); self.pad.go(n as usize, at, false); return self.at_cursor() }
            Part::TurnOn => self.out.push(Request::KeepCopies),
            Part::Limits => self.out.push(Request::ShowLimits),
            Part::Connect => self.out.push(Request::Connect(Agent::Claude)),
            Part::ConnectCodex => self.out.push(Request::Connect(Agent::Codex)),
            Part::Allow | Part::Deny => return self.answer(part == Part::Allow),
            Part::Show => if let Some(w) = self.agents.waiting().first().map(|w| w.window) { return self.go_to(w) },
            Part::Session(i) => if let Some(w) = self.agents.sessions().get(i as usize).map(|s| s.window) { return self.go_to(w) },
            Part::Alert(i) => if let Some(w) = self.agents.alerts().get(i as usize).map(|a| a.window) { return self.go_to(w) },
            Part::Sessions | Part::Usage | Part::Alerts => {
                (self.view, self.first) = (match part { Part::Usage => View::Usage, Part::Alerts => View::Alerts, _ => View::Sessions }, 0);
                return self.show();
            }
            Part::Filter(n) => { (self.only, self.first) = (n, 0); self.find(); return self.show() }
            Part::Clip(i) => if let Some(c) = self.clip(i).and_then(|c| self.clips.get(c)).cloned() { return self.copy_again(&c) },
            Part::Pin(i) => if let Some(c) = self.clip(i) { return self.pin(c) },
            Part::Clear if self.tab == Shown::Clips => { Rc::make_mut(&mut self.clips).clear(); self.find(); return self.show() }
            Part::Clear if self.tab == Shown::Agents => { self.agents.forget_alerts(); return self.show() }
            Part::Clear if self.tab == Shown::Tasks => { self.tasks.clear(); self.keep(0); self.stay(); return self.show() }
            Part::Check(id) => { self.tasks.check(id); self.keep(0); self.stay(); return self.show() }
            Part::Begin(id) => return self.begin(id),
            Part::More(_) => return self.open_menu(part, self.keyboard),
            Part::Today => { self.month = system::today().month_away(0); return self.show() }
            Part::MonthBack | Part::MonthOn => {
                let to = self.month.month_away(if part == Part::MonthOn { 1 } else { -1 });
                // Windows can't write the names of others.
                if (1700..2400).contains(&to.year) { self.month = to }
                return self.show();
            }
            Part::Awake => { self.awake = if self.awake.is_some() { None } else { Awake::new() }; return self.show() }
            Part::Note(id) => { self.open_note(Some(id)); return self.show() }
            Part::NewNote => {
                self.note_line.clear();
                let id = self.notes.add(system::now_ms());
                if id.is_none() { return Ok(()) }
                self.open_note(id);
                self.first = 0;
                self.show()?;
                self.take_keys()?;
                return self.at_cursor();
            }
            Part::PinNote => { if let Some(id) = self.open { self.notes.pin(id); self.keep(1) } return self.show() }
            Part::DropNote if !self.sure => { self.sure = true; return self.show() }
            Part::DropNote => {
                if let Some(id) = self.open { self.notes.remove(id); self.keep(1) }
                let next = self.notes.find(self.note_line.text()).first().map(|n| n.id);
                self.open_note(next);
                self.stay();
                return self.show();
            }
            Part::Heading | Part::Boxes => { self.pad.turn(if part == Part::Heading { RowKind::Heading } else { RowKind::Box(false) }); return if self.typing.is_some() { self.wrote() } else { let lit = self.lit; let keyboard = self.keyboard; self.wrote()?; self.typing = None; (self.lit, self.keyboard) = (lit, keyboard); self.show() } }
            Part::Tick(n) => {
                self.pad.tick(n as usize);
                if let Some(id) = self.open && self.notes.write(id, self.pad.text(), system::now_ms()) { self.keep(1); self.first = 0 }
                return self.show();
            }
            Part::Focus => { self.times.focus.toggle(system::ticks()); return self.show() }
            Part::FocusReset => {
                let (f, now) = (self.times.focus, system::ticks());
                if f.rests() { self.on = None } else { self.spent((f.length() as f32 * f.part(now)) as i64) }
                self.times.focus.reset();
                return self.show();
            }
            Part::Work | Part::Rest => { self.times.focus.choose(part == Part::Rest); return self.show() }
            Part::Watch => { self.times.watch.toggle(system::ticks()); return self.show() }
            Part::WatchReset => { self.times.watch.reset(); return self.show() }
            Part::File(i) if self.picked.is_some() => {
                let path = self.shelf.all().get(i as usize).map(|e| e.path.clone());
                if let (Some(p), Some(path)) = (&mut self.picked, path) && !p.remove(&path) { p.insert(path); }
                return self.show();
            }
            Part::Select => { self.picked = if self.picked.is_some() { None } else { Some(BTreeSet::new()) }; self.pack = if self.pack == Pack::Runs { Pack::Runs } else { Pack::No }; return self.show() }
            Part::Zip => { let p = self.chosen(); return self.zip(p) }
            Part::Remove => { for p in self.chosen() { self.shelf.remove(&p) } self.picked = None; return self.filed() }
            Part::File(_) => { if let Some(p) = self.paths(part).pop() { self.worker.send(Job::Open(p)) } return self.think(Mind::close) }
            Part::All => { files::copy(&self.chosen()); }
            Part::Clear => { self.shelf.clear(); return self.filed() }
            Part::Earlier | Part::Later => { let (_, fit, step) = self.many(); let n = (fit / step) as isize; return self.page_by(if part == Part::Later { n } else { -n }) }
            Part::Source => {
                if let Some(m) = self.media() { platform::player::show(&m.app, &m.title) }
                // Another window gets the keyboard, so nothing is given back.
                return self.think(Mind::close);
            }
            // Those above are all of them.
            Part::Home | Part::Music | Part::Files | Part::Clips | Part::Timer | Part::Tasks | Part::Notes | Part::Agents => {}
            Part::Hide => { self.wait(None); self.quiet = self.media().map(|m| m.app.clone()).unwrap_or_default(); return self.leave_by(Mind::hide) }
            Part::Previous | Part::Next => self.watch.skip(part == Part::Next),
            Part::Play => self.watch.toggle_play(),
            Part::Shuffle => if let Some(on) = self.media().and_then(|m| m.shuffle) { self.watch.shuffle(!on) },
            Part::Repeat => if let Some(r) = self.media().and_then(|m| m.repeat) { self.watch.repeat(player::after(r)) },
            // Another panel opens and takes the keyboard, so nothing is given back here.
            Part::Sound => {
                let back = if self.mind.has_keys() { self.back } else { apps::front().map_or(0, |f| f.0) };
                self.out.push(Request::Sound(self.keyboard, back));
                return self.think(Mind::close);
            }
        }
        Ok(())
    }

    fn light(&mut self, to: Option<Part>, keyboard: bool) -> Result<()> {
        let types = to.filter(|p| keyboard && p.typed());
        if to == self.lit && keyboard == self.keyboard && (!keyboard || self.typing == types) { return Ok(()) }
        let told = self.keyboard || keyboard;
        (self.lit, self.keyboard) = (to, keyboard);
        if self.sure && to != Some(Part::DropNote) { self.sure = false; self.show()? }
        // The pointer may go anywhere without ending what is being typed.
        if keyboard && self.typing != types {
            self.typing = types;
            if let Some(Part::Row(n)) = types { let at = self.pad.rows().get(n as usize).map_or(0, |r| r.line.cursor()); self.pad.go(n as usize, at, false) }
            return self.show();
        }
        self.shine()?;
        if told { self.tell() }
        Ok(())
    }
    fn shine(&self) -> Result<()> {
        // The slider's handle and the closed notch itself are enough under the pointer. A field shows by itself that it has the keyboard.
        let item = self.lit.and_then(|p| self.items().iter().find(|i| i.part == p)).filter(|i| i.active() && i.part != Part::Open && !i.part.typed() && (self.keyboard || i.part != Part::Seek));
        let tab = item.is_some_and(|i| i.part.tab());
        for (n, l) in self.stage.layers.iter().enumerate() { l.glow.SetIsVisible(item.is_some() && !tab && self.stage.shown.is_some_and(|s| s as usize == n))? }
        self.stage.rail.glow.SetIsVisible(tab)?;
        let (Some(i), Some(shown)) = (item, self.stage.shown) else { return Ok(()) };
        let glow = if tab { &self.stage.rail.glow } else { &self.stage.layers[shown as usize].glow };
        let own = player::toned(&self.theme, i.tone);
        let (t, s) = (own.as_ref().unwrap_or(&self.theme), self.stage.monitor.scale);
        let ([l, top, w, h], r) = draw::glow(i, self.keyboard, s);
        glow.SetOffset(v3(l, top))?;
        glow.SetSize(v2(w, h))?;
        glow.SetBrush(&self.g.draw(w, h, |c| if self.keyboard { paint::ring(c, t, [0., 0., w, h], r, s) } else if i.part == Part::Source { draw::leads(c, t, [0., 0., w, h], self.pressed == Some(i.part), s) } else { paint::lit(c, t, [0., 0., w, h], r, self.pressed == Some(i.part), s) })?)
    }

    fn tell(&mut self) {
        let (s, at) = (self.stage.monitor.scale, self.stage.at);
        let c: Vec<_> = self.items().iter().filter(|i| i.part != Part::None).map(|i| {
            let [l, t, w, h] = i.area;
            let r = Rect::new((at.0 + l * s) as i32, (at.1 + t * s) as i32, (at.0 + (l + w) * s) as i32, (at.1 + (t + h) * s) as i32);
            Control::new(i.part.id(), i.label.clone(), i.role(), r).state(i.state.clone()).help(i.help).disabled(i.disabled)
        }).collect();
        let focus = self.typing.or(self.lit.filter(|_| self.keyboard)).map_or(0, |p| p.id());
        self.stage.access.set("Notch", Role::Toolbar, &c, focus);
    }
}
impl Drop for Notch { fn drop(&mut self) { for t in [TIMER_MIND, TIMER_NEWS, TIMER_SECOND, TIMER_SETTLE, TIMER_LINGER, TIMER_TIMES, TIMER_READY, TIMER_BACK, TIMER_CALL, TIMER_SAVE] { cancel_timer(self.control, t) } self.watch.notch(None); self.put_away(); for f in &self.files { f.write() } } }

fn toml_of(v: &impl serde::Serialize) -> std::result::Result<String, toml::ser::Error> { toml::to_string(v) }
fn in_area([l, t, w, h]: [f32; 4], [x, y]: [f32; 2]) -> bool { x >= l && x < l + w && y >= t && y < t + h }
/// The same thing was copied, whether or not it is pinned meanwhile.
fn same(a: &Clip, b: &Clip) -> bool { a.text == b.text && a.what == b.what }

impl Layer {
    fn new(g: &Gfx) -> Result<Self> {
        let root = g.comp.CreateContainerVisual()?;
        root.SetOpacity(0.)?;
        let glow = g.comp.CreateSpriteVisual()?;
        glow.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&glow)?;
        Ok(Self { root, glow, items: vec![], pictures: vec![], wide: 0., high: 0. })
    }
    /// Shows these items, reusing what is already there.
    fn fill(&mut self, g: &Gfx, t: &Theme, shape: &Shape, s: f32, (items, wide, high): Page) -> Result<()> {
        if (wide, high) != (self.wide, self.high) {
            (self.wide, self.high) = (wide, high);
            shape.hold(g, &self.root, wide * s)?;
            self.root.SetSize(v2((wide * s).round(), (high * s).round()))?;
            self.root.SetCenterPoint(v3((wide * s / 2.).round(), 0.))?;
        }
        self.put(g, t, s, items)
    }
    fn put(&mut self, g: &Gfx, t: &Theme, s: f32, items: Vec<Item>) -> Result<()> {
        if items == self.items { return Ok(()) }
        if items.len() == self.items.len() && items.iter().zip(&self.items).all(|(a, b)| a.same_place(b)) {
            for ((new, old), v) in items.iter().zip(&self.items).zip(&self.pictures) { if !new.same_look(old) { v.SetBrush(&draw::item(g, t, new, s)?)? } }
        } else {
            let all = self.root.Children()?;
            for p in self.pictures.drain(..) { all.Remove(&p)? }
            for i in &items {
                let v = g.comp.CreateSpriteVisual()?;
                let [mut l, top, mut w, mut h] = i.area.map(|n| (n * s).round());
                // The colour of the whole card goes further, as the shape swings past its final size.
                if i.look == Look::Player(player::Look::Paper) { let m = (SWING * s).round(); (l, w, h) = (l - m, w + 2. * m, h + m) }
                v.SetOffset(v3(l, top))?;
                v.SetSize(v2(w, h))?;
                if i.look != Look::Area { v.SetBrush(&draw::item(g, t, i, s)?)? }
                // Each on the one before, and the highlight above all.
                match self.pictures.last() { Some(under) => all.InsertAbove(&v, under)?, None => all.InsertAtBottom(&v)? }
                self.pictures.push(v);
            }
        }
        self.items = items;
        Ok(())
    }
}

impl Stage {
    fn new(g: &Gfx, l: &Looks) -> Result<Self> {
        let (picture, input) = (Surface::new(Kind::Picture, "Notch picture")?, Surface::new(Kind::Input, "Notch")?);
        // For copying and pasting, and for finding copied texts.
        input.keys(Keys::Typing);
        let (access, drops) = (Access::new(&input), Drops::new(&input)?);
        let news = (!l.bar).then(|| AppBar::new(&input));
        if let Some(n) = &news { n.listen() }
        picture.private(l.set.private);
        let scene = g.scene(&picture)?;
        let (s, r) = (l.monitor.scale, l.monitor.free);
        let own = draw::own(&l.theme);
        let shape = Shape::new(g, &own, l.set.floating, s)?;
        // Along the whole edge, so only the shape has to move.
        picture.place(Rect::new(r.left, r.top, r.right, r.top + ((MARGIN + MOST[1] + ROOM + SWING) * s).ceil() as i32));
        scene.root.Children()?.InsertAtTop(&shape.root)?;
        let layers = (0..LAYERS).map(|_| Layer::new(g)).collect::<Result<Vec<_>>>()?;
        let mut rail = Layer::new(g)?;
        rail.put(g, &own, s, content::rail(g, Part::Home, [0; 3]))?;
        shape.under_rail(g, &own, rail.items[0].area, s)?;
        shape.rail.Children()?.InsertAtTop(&rail.root)?;
        rail.root.SetOpacity(1.)?;
        Ok(Self { _news: news, access, drops, picture, _scene: scene, input, monitor: l.monitor, shape, layers, rail, all: vec![], region: vec![], shown: None, at: (0., 0.), mid: 0., free: [0., r.width() as f32], slide: None, hidden: true })
    }

    /// Width of the page that is shown, at 100% scaling.
    fn wide(&self) -> f32 { self.shown.map_or(0., |s| self.layers[s as usize].wide) }
    /// Length of the edge, in pixels.
    fn long(&self) -> f32 { self.monitor.free.width() as f32 }
    /// Brings what is shown to its place along the edge. Open, it lies on the bar, so only the screen limits it.
    fn along(&mut self, g: &Gfx, t: &Theme, at: Option<f32>) -> Result<()> {
        let free = if self.shown.is_some_and(Shown::open) { [0., self.long()] } else { self.free };
        self.mid = place(at, self.long(), free, ((self.wide() / 2. + EAR) * self.monitor.scale).ceil()).floor();
        self.shape.slide(g, t, self.mid, self.slide.is_some())
    }

    fn show(&mut self, g: &Gfx, t: &Theme, set: &Set, shown: Shown, page: Page, rail: Vec<Item>) -> Result<()> {
        let s = self.monitor.scale;
        let (wide, high) = (page.1, page.2);
        let paper = page.0.iter().find(|i| i.look == Look::Player(player::Look::Paper)).and_then(|i| player::toned(t, i.tone));
        self.shape.tint(g, paper.map_or(t.solid, |t| t.solid))?;
        self.all = page.0.iter().chain(&rail).cloned().collect();
        // What they lie on, to keep the pointer between them.
        let lies = rail.first().map(|i| i.area);
        if !rail.is_empty() { self.rail.put(g, t, s, rail)? }
        self.layers[shown as usize].fill(g, t, &self.shape, s, page)?;
        let open = shown.open();
        let r = if open && !t.contrast { t.radius.panel } else { CLOSED_ROUND };
        let r = if set.floating && !open && !t.contrast { high / 2. } else { r.min(high / 2.) };
        let (away, top) = (shown == Shown::Away, if set.floating { MARGIN } else { 0. });
        // Hidden, it waits above the edge of the screen, shadow and all.
        self.shape.go(g, t, Form { w: wide * s, h: high * s, r: r * s, top: if away { -(high + MARGIN) } else { top } * s })?;

        let was = self.shown.replace(shown);
        self.along(g, t, set.at)?;

        // Up to the edge of the screen, so throwing the pointer there works.
        let (r, ear) = (self.monitor.free, if open { 0. } else { EAR });
        let mid = r.left + self.mid as i32;
        let half = ((wide / 2. + ear) * s).round() as i32;
        // This also happens each second for a timer, so it mustn't come in front of the overview.
        let low = if away { FEELER } else { ((top + high) * s).round() as i32 };
        self.at = (half as f32 - (wide * s / 2.).round(), if away { 0. } else { (top * s).round() });
        // Beside the buttons for the pages, clicks belong to what is behind. The way down to them doesn't, or the notch would close on it.
        let mut parts = vec![Rect::new(0, 0, 2 * half, low)];
        if let Some([x, y, w, h]) = lies { let x = self.at.0 + x * s; parts.push(Rect::new(x as i32, low, (x + w * s).ceil() as i32, (self.at.1 + (y + h) * s).round() as i32)) }
        let end = parts.last().map_or(low, |p| p.bottom);
        // Limited to less first, the window never takes more than it should.
        if self.slide.is_none() {
            if self.region != parts { self.input.region(&parts); self.region = parts }
            self.input.resize(Rect::new(mid - half, r.top, mid + half, r.top + end));
        }

        if was == Some(shown) { return Ok(()) }
        let time = t.time;
        for (n, l) in self.layers.iter().enumerate() {
            let v: Visual = l.root.cast()?;
            let on = n == shown as usize;
            if !t.animate || was.is_none() { v.SetOpacity(if on { 1. } else { 0. })? }
            else if on {
                // It appears while the shape is on its way, and grows along with it.
                fade_later(&g.comp, &v, 1., time.open * 2 / 3, time.open / 3)?;
                if open && !was.is_some_and(Shown::open) { settle(&g.comp, &v, 0.93, t.springs.notch)? }
            } else if was.is_some_and(|w| w as usize == n) { fade(&g.comp, &v, 0., time.quick)? }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
