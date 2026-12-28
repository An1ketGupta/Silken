//! The notch: a shape in the middle of the top edge, in the look of the other pieces. With nothing going on it is hidden.
//! It shows what is playing and a time that runs, and says for a moment when the battery or the headphones change. It
//! opens under the pointer for the card with the track.
//! Another page keeps files at hand: they are dropped on it, and dragged out where they are needed. A third one keeps
//! the texts that were copied, if the user wants that, one has a focus timer and a stopwatch, and the last shows what
//! Claude Code and Codex wait for, once the user has connected them.
#![forbid(unsafe_code)]
mod content;
mod draw;
mod shape;

use content::{CLIPS, Clocks, Copied, FIELD_TEXT, FIT_MORE, Helpers, Item, Look, MOST, Page, Part, THUMB, Thumb, Thumbs, Waiting};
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
use platform::worker::{Job, Worker};
use platform::{Event, Interface, Key, Rect, Result, Value, WinId, apps, system};
use shape::{CLOSED_ROUND, EAR, Form, Shape};
use shell_core::agents::{Agent, Agents, Link, Links, What};
use shell_core::attention::Waiting as Flashing;
use shell_core::apps::Handle;
use shell_core::clips::Clips;
use shell_core::edit::Line;
use shell_core::notch::{CLOSE_AFTER, COME_AFTER, LINGER, Mind, News, OPEN_HIDDEN, OPEN_NAMED, first_name, power};
use shell_core::panel::{step, value_at};
use shell_core::pointer::Pointer;
use shell_core::settings::Notch as Set;
use shell_core::shelf::{Shelf, window};
use shell_core::timer::{Times, Watched};
use std::{rc::Rc, sync::Arc};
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
/// The pointer has to go this far before a press becomes a drag.
const FAR: f32 = 6.;

/// Something only the app can do.
pub enum Request { /** Keep what is copied from now on. */ KeepCopies, /** Connect one that writes code. */ Connect(Agent), /** Apps' volume and the speakers: whether the keyboard asked, and the app that gets it back. */ Sound(bool, Handle) }

/// What the notch is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown { /** Nothing is going on, so nothing can be seen. */ Away, /** The same while the pointer is at the top edge: only the user's name. */ Named, Closed, News, Music, Files, Clips, Timer, Agents }
/// The pages, from left to right.
const PAGES: [(Shown, Part); 5] = [(Shown::Music, Part::Music), (Shown::Files, Part::Files), (Shown::Clips, Part::Clips), (Shown::Timer, Part::Timer), (Shown::Agents, Part::Agents)];
impl Shown { fn open(self) -> bool { !matches!(self, Shown::Away | Shown::Named | Shown::Closed | Shown::News) } }

/// What the menu of a file or of a copied text does.
#[derive(Clone, Copy)]
enum Act { Open, Folder, Copy, Remove, CopyText, Pin, Forget }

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
    layers: [Layer; 9],
    shown: Option<Shown>,
    /// Where the page begins inside the input window, in pixels.
    at: (f32, f32),
    hidden: bool,
}

pub struct Notch {
    g: Rc<Gfx>,
    worker: Worker,
    finder: Finder,
    watch: Watch,
    control: WinId,
    theme: Theme,
    set: Set,
    /// There is a bar behind it.
    bar: bool,
    /// The most width that the bar leaves, at 100% scaling.
    room: f32,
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
    /// The first file that is shown.
    first_file: usize,
    /// Files are being dragged over the notch.
    over: bool,
    /// What was pressed that can be dragged away, and where.
    grab: Option<(Vec<String>, i32, i32)>,
    /// Files from here are being dragged.
    carrying: bool,
    /// The text that was copied, and which of it fits what is typed.
    /// Lent to the launcher while that is open.
    clips: Rc<Clips>,
    found: Vec<usize>,
    /// The first text that is shown.
    first_clip: usize,
    line: Line,
    /// The field has the keyboard, wherever the pointer is.
    typing: bool,
    /// The pointer is choosing a part of the line.
    selecting: bool,
    times: Times,
    /// The menu, and the file or text it belongs to.
    menu: Option<(Menu<Act>, String)>,
    /// The open windows and the names of their apps, which of them flashed, and the one that the news is about.
    windows: Vec<(Handle, String)>,
    flashing: Flashing,
    asker: Handle,
    /// What Claude Code and Codex do, and where their requests come in and are answered.
    agents: Agents,
    links: Links,
    /// Codex was connected a moment ago and hasn't said anything.
    fresh: bool,
    ears: Option<agents::Agents>,
    /// The request that is in sight, and since when.
    seen: Option<(u64, i64)>,
    _shots: Option<Shots>,
    _copies: Option<Copies>,
    /// The app that gets the keyboard back.
    back: Handle,
    out: Vec<Request>,
}

/// What the app decides about the notch.
#[derive(Clone, Debug, PartialEq)]
pub struct Looks { pub theme: Theme, pub set: Set, /** There is a bar behind it. */ pub bar: bool, /** How things stand with Claude Code and Codex. */ pub links: Links, pub monitor: Monitor }

impl Notch {
    pub fn new(g: Rc<Gfx>, worker: Worker, finder: Finder, watch: Watch, control: WinId, l: Looks) -> Result<Self> {
        watch.notch(Some(false));
        watch.resend();
        let stage = Stage::new(&g, &l)?;
        let shots = l.set.shots.then(Shots::watch).flatten();
        let copies = l.set.clips.then(Copies::watch).flatten();
        let mut n = Self { g, worker, finder, watch, control, theme: l.theme, set: l.set, bar: l.bar, room: f32::MAX, status: None, lingers: false, stage, mind: Mind::default(), name: String::new(), called: false, along: false, news: None, quiet: String::new(), lit: None, keyboard: false, pressed: None, pointer: Pointer::default(), drag: false, held: None, shelf: Shelf::default(), thumbs: Thumbs::new(), tab: Shown::Music, first_file: 0, over: false, grab: None, carrying: false, clips: Rc::default(), found: vec![], first_clip: 0, line: Line::default(), typing: false, selecting: false, times: Times::default(), menu: None, windows: vec![], flashing: Flashing::default(), asker: 0, agents: Agents::default(), links: Links::default(), fresh: false, ears: None, seen: None, _shots: shots, _copies: copies, back: 0, out: vec![] };
        n.connect(l.links);
        n.finder.person();
        n.show()?;
        n.refresh_fullscreen();
        n.raise();
        Ok(n)
    }
    /// What was copied lately, for the launcher to look through.
    pub fn copies(&self) -> Rc<Clips> { self.clips.clone() }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }

    /// Call when a setting, the look or the monitors changed.
    pub fn update(&mut self, l: Looks) -> Result<()> {
        let rebuild = self.theme != l.theme || self.bar != l.bar || !self.stage.monitor.same(&l.monitor) || (self.set.floating, self.set.private) != (l.set.floating, l.set.private);
        if rebuild {
            self.stage = Stage::new(&self.g, &l)?;
            // The pointer has to come into the new window first.
            self.forget();
            self.room = f32::MAX;
            // Another scaling needs other pictures.
            self.thumbs.clear();
            self.look_at_files();
        }
        if self.set.shots != l.set.shots { self._shots = l.set.shots.then(Shots::watch).flatten() }
        if self.set.clips != l.set.clips {
            self._copies = l.set.clips.then(Copies::watch).flatten();
            // Turning it off forgets everything, pinned or not.
            if !l.set.clips { self.clips = Rc::default(); self.line.clear(); self.find() }
        }
        (self.theme, self.set, self.bar) = (l.theme, l.set, l.bar);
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
        let (agent, project, before) = (said.agent, said.project.clone(), self.agents.waiting().len());
        let done = self.agents.hear(id, said.clone(), system::now_ms());
        ears.keep(&self.waiting_ids());
        self.hush();
        // Who looks at its window knows already.
        let seen = said.window != 0 && apps::foreground() == said.window;
        match said.what {
            // This comes with everything it does, and mostly changes nothing.
            What::Did(_) if !first && before == self.agents.waiting().len() && self.stage.shown != Some(Shown::Agents) => return Ok(()),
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
        if matches!(self.news, Some(News::Waits(..) | News::Finished(..) | News::Time(_))) { return Ok(()) }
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

    /// The middle of the bar that its other groups leave free, in pixels.
    pub fn beside(&mut self, room: f32) -> Result<()> {
        let room = (room / self.stage.monitor.scale).floor();
        if room == self.room { return Ok(()) }
        self.room = room;
        self.show()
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
        if self.mind.is_open() { self.closed() }
        self.mind.forget();
        (self.news, self.pointer, self.over, self.grab, self.menu, self.called) = (None, Pointer::default(), false, None, None, false);
    }
    /// The bar reaches across the whole screen and takes clicks, so the notch has to be in front of it.
    pub fn raise(&self) { if !self.stage.hidden { self.stage.picture.raise(); self.stage.input.raise() } }

    fn page(&self, what: Shown, ready: bool) -> Page {
        let body = self.theme.size.body;
        // Pixels at this scaling are close enough to measure text by.
        match (what, &self.news) {
            (Shown::Away, _) => content::away(self.shelf.len()),
            (Shown::Named, _) => content::named_after(&self.g, body, &self.name, self.room),
            (Shown::Music, _) => content::music(self.media(), self.held, system::now_ms()),
            (Shown::Files, _) => Waiting { shelf: &self.shelf, thumbs: &self.thumbs, first: self.first_file, over: self.over, shots: self.set.shots }.page(),
            (Shown::News, Some(n)) => content::news(&self.g, body, n, self.shelf.all().first().and_then(|e| self.thumbs.get(&e.path)).cloned()),
            (Shown::Clips, _) => Copied { clips: &self.clips, found: &self.found, first: self.first_clip, line: &self.line, typing: self.typing, on: self.set.clips, now: system::now_ms() }.page(),
            (Shown::Timer, _) => Clocks { times: &self.times, now: system::ticks() }.page(),
            (Shown::Agents, _) => Helpers { agents: &self.agents, links: self.links, fresh: self.fresh, ready, now: system::now_ms() }.page(&self.g),
            _ => content::closed(&self.g, body, self.playing(), self.agents.waiting().first().map(|w| w.agent), &self.times.short(system::ticks()).filter(|t| t.2 || self.playing().is_some()), self.room),
        }
    }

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
            Shown::Agents => !self.agents.waiting().is_empty() || !self.agents.sessions().is_empty(),
            _ => false,
        }
    }
    /// The page to open: what the closed notch shows, or else the last one, or else any with something on it.
    fn choose_page(&self) -> Shown {
        let first = match self.news {
            _ if self.over => Shown::Files,
            Some(News::Shot) => Shown::Files,
            Some(News::Copied) => Shown::Clips,
            Some(News::Time(_)) => Shown::Timer,
            Some(News::Waits(..) | News::Finished(..)) => Shown::Agents,
            // Someone who waits comes before the music.
            _ if !self.agents.waiting().is_empty() => Shown::Agents,
            _ if self.playing().is_some() => Shown::Music,
            _ if self.times_run() => Shown::Timer,
            _ => self.tab,
        };
        // What just ended is worth a look, too.
        if matches!(self.news, Some(News::Time(_))) { return first }
        std::iter::once(first).chain(PAGES.map(|p| p.0)).find(|p| self.useful(*p)).unwrap_or(Shown::Music)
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
        let page = self.page(shown, ready);
        let (t, set) = (self.theme.clone(), self.set.clone());
        self.stage.show(&self.g, &t, &set, shown, page)?;
        let gone = self.lit.filter(|l| !self.items().iter().any(|i| i.active() && i.part == *l));
        if gone.is_some() { self.lit = if self.keyboard { self.first() } else { None } }
        self.shine()?;
        self.tell();
        let runs = shown == Shown::Music && self.media().is_some_and(|m| m.playing && m.time.is_some());
        if runs { timer(self.control, TIMER_SECOND, 1000) } else { cancel_timer(self.control, TIMER_SECOND) }
        self.arm();
        // Where the letters appear that are still being put together, as in Japanese.
        if self.typing && let Some(x) = self.field() {
            let s = self.stage.monitor.scale;
            let caret = self.g.text_at(self.line.text(), Font::Text, self.theme.size.body * s, self.line.cursor()) - draw::shift(&self.g, &self.theme, &self.line, s);
            self.stage.input.typing_at((x + caret) as i32, (self.stage.at.1 + (content::TOP + 20.) * s) as i32);
        }
        Ok(())
    }
    /// Wakes up when a time that can be seen changes, or the focus timer is over.
    fn arm(&self) {
        let how = match self.stage.shown {
            _ if self.stage.hidden => Watched::No,
            Some(Shown::Timer) => Watched::Seconds,
            Some(Shown::Closed | Shown::News) => Watched::Minutes,
            _ => Watched::No,
        };
        match self.times.wait(system::ticks(), how) { Some(ms) => timer(self.control, TIMER_TIMES, ms), None => cancel_timer(self.control, TIMER_TIMES) }
    }
    fn tick(&mut self) -> Result<()> {
        if self.times.focus.ring(system::ticks()) {
            if self.set.sound { system::chime() }
            self.say(News::Time(self.times.focus.length()))?;
        }
        self.show()
    }
    /// Where the text of the field begins inside the input window, in pixels.
    fn field(&self) -> Option<f32> { self.items().iter().find(|i| i.part == Part::Search).map(|i| self.stage.at.0 + (i.area[0] + FIELD_TEXT[0]) * self.stage.monitor.scale) }
    /// The texts or what is typed changed.
    fn find(&mut self) {
        self.found = self.clips.find(self.line.text());
        self.first_clip = window(self.first_clip, self.found.len(), CLIPS).start;
    }
    fn typed(&mut self) -> Result<()> { self.first_clip = 0; self.find(); self.show() }
    fn clip(&self, i: u16) -> Option<usize> { self.found.get(i as usize).copied() }
    fn pin(&mut self, at: usize) -> Result<()> {
        let Some(text) = self.clips.get(at).map(|c| c.text.clone()) else { return Ok(()) };
        Rc::make_mut(&mut self.clips).pin(at);
        self.find();
        // Pinned ones come first, so it went somewhere else. The keyboard goes along.
        if self.keyboard && let Some(to) = self.found.iter().position(|i| self.clips.get(*i).is_some_and(|c| c.text == text)) {
            if !window(self.first_clip, self.found.len(), CLIPS).contains(&to) { self.first_clip = window(to, self.found.len(), CLIPS).start }
            self.lit = Some(match self.lit { Some(Part::Pin(_)) => Part::Pin(to as u16), _ => Part::Clip(to as u16) });
        }
        self.show()
    }
    /// Puts a text on the clipboard again, and gets out of the way.
    fn copy_text(&mut self, text: &str) -> Result<()> {
        let done = clipboard::copy(text);
        self.leave()?;
        if done { self.say(News::Copied) } else { Ok(()) }
    }

    fn items(&self) -> &[Item] { self.stage.shown.map_or(&[], |s| &self.stage.layers[s as usize].items) }
    /// Where the keyboard starts: on what the page is for.
    fn first(&self) -> Option<Part> {
        let has = |p: Part| self.items().iter().any(|i| i.active() && i.part == p);
        // Never on an answer, so that one more press of Enter doesn't give it.
        if self.stage.shown == Some(Shown::Agents) { return Some(Part::Agents) }
        [Part::Play, Part::Search, Part::File(self.first_file as u8), Part::Focus, Part::TurnOn].into_iter().find(|p| has(*p)).or(self.items().iter().find(|i| i.active()).map(|i| i.part))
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
                if self.tab == Shown::Files { self.check_files() }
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
        (self.lit, self.keyboard, self.pressed, self.drag, self.held, self.first_file) = (None, false, None, false, None, 0);
        (self.typing, self.selecting, self.first_clip) = (false, false, 0);
        if !self.line.is_empty() { self.line.clear(); self.find() }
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
            if let (Some(a), Some(b)) = (charge(&was), charge(s)) && let Some(n) = power(a, b) { return self.say(n) }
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
        let all = self.shelf.len();
        self.first_file = if all <= FIT_MORE + 1 { 0 } else { window(self.first_file, all, FIT_MORE).start };
        self.look_at_files();
        self.show()
    }
    /// The files that a part stands for.
    fn paths(&self, p: Part) -> Vec<String> {
        match p {
            Part::File(i) => self.shelf.all().get(i as usize).map(|e| vec![e.path.clone()]).unwrap_or_default(),
            Part::All => self.shelf.paths(),
            Part::Open if self.news == Some(News::Shot) => self.shelf.all().first().map(|e| vec![e.path.clone()]).unwrap_or_default(),
            _ => vec![],
        }
    }
    fn take(&mut self, paths: &[String]) -> Result<()> {
        self.shelf.add(paths);
        self.first_file = 0;
        self.filed()
    }
    fn turn(&mut self, to: Shown) -> Result<()> {
        if self.tab == to { return Ok(()) }
        self.tab = to;
        (self.first_file, self.first_clip, self.typing) = (0, 0, false);
        if to == Shown::Files { self.check_files() }
        let keyboard = self.keyboard;
        self.show()?;
        // The keyboard stays on the button that was pressed.
        if keyboard { self.light(PAGES.iter().find(|p| p.0 == to).map(|p| p.1), true) } else { Ok(()) }
    }
    fn page_by(&mut self, by: isize) -> Result<()> {
        if self.tab == Shown::Clips {
            let to = window(self.first_clip.saturating_add_signed(by), self.found.len(), CLIPS).start;
            if to == self.first_clip { return Ok(()) }
            self.first_clip = to;
            return self.show();
        }
        let all = self.shelf.len();
        let to = window(self.first_file.saturating_add_signed(by), all, FIT_MORE).start;
        if self.tab != Shown::Files || all <= FIT_MORE + 1 || to == self.first_file { return Ok(()) }
        self.first_file = to;
        self.show()
    }

    fn open_menu(&mut self, part: Part, keyboard: bool) -> Result<()> {
        let clip = if let Part::Clip(i) = part { self.clip(i).and_then(|c| self.clips.get(c)).cloned() } else { None };
        let of = clip.as_ref().map(|c| c.text.clone()).or(self.paths(part).pop());
        let (Some(of), Some(i)) = (of, self.items().iter().find(|i| i.part == part)) else { return Ok(()) };
        let s = self.stage.monitor.scale;
        let r = self.monitor_middle();
        let at = (r + ((i.area[0] - self.stage.wide() / 2. + 8.) * s) as i32, self.stage.monitor.free.top + (self.stage.at.1 + (i.area[1] + i.area[3] - 20.) * s) as i32);
        // Opened with the pointer, the notch doesn't have the keyboard, so another app has.
        if !self.mind.has_keys() { self.back = apps::front().map_or(0, |f| f.0) }
        // The notch stays while its menu is open.
        let ms = self.mind.hold(true);
        self.wait(ms);
        let rows = if let Some(c) = &clip { vec![Row::new("Copy", Act::CopyText), Row::new(if c.pinned { "Unpin" } else { "Pin" }, Act::Pin), Row::Line, Row::new("Remove from notch", Act::Forget)] }
            else { vec![Row::new("Open", Act::Open), Row::new("Show in folder", Act::Folder), Row::new("Copy", Act::Copy), Row::Line, Row::new("Remove from notch", Act::Remove)] };
        self.menu = Some((Menu::open(&self.g, &self.theme, s, if clip.is_some() { "Copied text" } else { "File" }, at, From::Below, self.stage.monitor.free, rows, keyboard)?, of));
        Ok(())
    }
    fn monitor_middle(&self) -> i32 { let r = self.stage.monitor.free; (r.left + r.right) / 2 }
    fn close_menu(&mut self, give_back: bool) -> Result<()> {
        self.menu = None;
        if self.mind.has_keys() { if give_back { self.stage.input.activate(); } else { return self.think(Mind::close) } }
        else if give_back && self.back != 0 && !apps::minimized(self.back) { apps::focus(self.back) }
        let ms = self.mind.hold(false);
        self.wait(ms);
        Ok(())
    }
    fn act(&mut self, a: Act, path: String) -> Result<()> {
        // More may have been copied while the menu was open.
        let clip = self.found.iter().copied().find(|i| self.clips.get(*i).is_some_and(|c| c.text == path));
        match a {
            Act::CopyText => self.copy_text(&path),
            Act::Pin => clip.map_or(Ok(()), |i| self.pin(i)),
            Act::Forget => self.forget_clip(clip),
            Act::Open => { self.worker.send(Job::Open(path)); self.think(Mind::close) }
            Act::Folder => { self.finder.show(&path); self.think(Mind::close) }
            Act::Copy => { files::copy(&[path]); Ok(()) }
            Act::Remove => { self.shelf.remove(&path); self.filed() }
        }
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
                    Outcome::Picked(a) => { let path = self.menu.take().map(|m| m.1).unwrap_or_default(); self.close_menu(true)?; return self.act(a, path) }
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
            Event::Timer(TIMER_TIMES) | Event::ClockChanged => return self.tick(),
            Event::Copied(ref s) => {
                // One may still have been on its way when the user turned it off.
                if !self.set.clips { return Ok(()) }
                if let Some(s) = s { Rc::make_mut(&mut self.clips).add(s.clone(), system::now_ms()); self.find() }
                if self.mind.is_open() { return if self.tab == Shown::Clips { self.show() } else { Ok(()) } }
                // Unlike a text that was picked here, this can be turned off. It never takes the place of something else:
                // a screenshot, for one, is copied and saved at the same time.
                let quiet = self.mind.is_away() || !self.set.news || !matches!(self.news, None | Some(News::Copied));
                return if quiet { Ok(()) } else { self.say(News::Copied) };
            }
            Event::Screenshot(ref path) => {
                self.shelf.shot(path);
                self.filed()?;
                return self.say(News::Shot);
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
                if !self.mind.inside() {
                    // A click on the name of an app goes there, so the notch must not open first.
                    // Where it is hidden, the pointer may have come for something else. A click still opens it, whatever is in it.
                    let idle = self.idle();
                    let ms = self.mind.enter(self.set.hover && !matches!(self.news, Some(News::Attention(_))) && (!idle || PAGES.iter().any(|p| self.useful(p.0))));
                    self.wait(ms.map(|ms| if self.mind.is_away() { OPEN_HIDDEN } else if idle { OPEN_NAMED } else { ms }));
                    timer(self.control, TIMER_CALL, COME_AFTER);
                }
                if self.drag { let v = self.value(x); return self.choose(v) }
                if self.selecting { let at = self.letter(x); self.line.go_to(at, true); return self.show() }
                // It may open under a resting pointer. Only real movement takes over from the keyboard.
                if self.pointer.moved(x, y) { let at = self.at(x, y); self.light(at, false)? }
                Ok(())
            }
            // During a drag, the drag says where the pointer is.
            Event::Leave { .. } if self.over || self.carrying => Ok(()),
            // Files from here go somewhere else, so the notch gets out of the way.
            Event::DragOver { .. } if self.carrying => Ok(()),
            Event::DragOver { .. } => {
                self.stage.drops.accept(true);
                if self.over { return Ok(()) }
                self.over = true;
                self.wait(None);
                if self.mind.is_open() { (self.tab, self.typing) = (Shown::Files, false); self.mind.enter(true); return self.show() }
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
            Event::RightUp { x, y, .. } => match self.at(x, y) { Some(p @ (Part::File(_) | Part::Clip(_))) => self.open_menu(p, false), _ => Ok(()) },
            Event::Wheel { by, .. } => self.page_by(if by > 0. { -1 } else { 1 }),
            // On the page with copied texts, letters look for one wherever the keyboard is. The space bar presses a button.
            Event::Typed { ref text, .. } if self.typing || text != " " && self.items().iter().any(|i| i.part == Part::Search) => {
                if !self.typing { self.light(Some(Part::Search), true)? }
                self.line.insert(text);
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
                if at == Some(Part::Search) {
                    self.take_keys()?;
                    self.light(at, true)?;
                    let to = self.letter(x);
                    self.line.go_to(to, false);
                    self.selecting = true;
                    return self.show();
                }
                self.pressed = at;
                self.grab = at.map(|p| (self.paths(p), x, y)).filter(|g| !g.0.is_empty());
                self.light(at, false)?;
                self.shine()
            }
            Event::Up { x, y, .. } => {
                self.grab = None;
                if std::mem::take(&mut self.selecting) { return Ok(()) }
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
            Event::Set { value: Value::Text(ref s), id, .. } if id == Part::Search.id() => { self.line = Line::new(s); self.typed() }
            // First what is typed goes, then the notch.
            Event::Key { key: Key::Escape, .. } if self.typing && !self.line.is_empty() => { self.line.clear(); self.typed() }
            Event::Key { key: Key::Escape, .. } => self.leave(),
            Event::Key { key: Key::Tab, with, .. } if with.ctrl => {
                let at = PAGES.iter().position(|p| p.0 == self.tab).unwrap_or(0);
                self.turn(PAGES[(at + if with.shift { PAGES.len() - 1 } else { 1 }) % PAGES.len()].0)?;
                let first = self.first();
                self.light(first, true)
            }
            // The first text that fits is the one that was meant.
            Event::Key { key: Key::Enter, .. } if self.typing => self.press(Part::Clip(0)),
            Event::Key { key, with, .. } if self.typing && !matches!(key, Key::Tab | Key::Up | Key::Down | Key::Menu) => match ui::text::edit(&mut self.line, key, with) {
                Some(true) => self.typed(),
                _ => self.show(),
            },
            Event::Key { key, with, .. } => {
                // The pointer may have been somewhere else meanwhile.
                if self.typing { self.lit = Some(Part::Search) }
                let slider = self.lit == Some(Part::Seek);
                let by = match key {
                    Key::Left if slider => return self.nudge(-STEP),
                    Key::Right if slider => return self.nudge(STEP),
                    Key::Home if slider => return self.choose(0),
                    Key::End if slider => return self.choose(100),
                    Key::Menu => return match self.lit { Some(p @ (Part::File(_) | Part::Clip(_))) => self.open_menu(p, true), _ => Ok(()) },
                    Key::Copy if matches!(self.lit, Some(Part::Clip(_))) => return self.lit.map_or(Ok(()), |p| self.press(p)),
                    Key::Copy => { let p = self.lit.map(|p| self.paths(p)).unwrap_or_default(); if !p.is_empty() { files::copy(&p); } return Ok(()) }
                    Key::Paste => { let p = files::paste(); if !p.is_empty() { self.tab = Shown::Files; self.take(&p)?; let first = self.first(); return self.light(first, true) } return Ok(()) }
                    Key::Delete | Key::Back if matches!(self.lit, Some(Part::Clip(_))) => { let at = if let Some(Part::Clip(i)) = self.lit { self.clip(i) } else { None }; return self.forget_clip(at) }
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

    fn at(&self, x: i32, y: i32) -> Option<Part> {
        let s = self.stage.monitor.scale;
        let (x, y) = ((x as f32 - self.stage.at.0) / s, (y as f32 - self.stage.at.1) / s);
        // A pin lies on its card.
        let hit = self.items().iter().filter(|i| i.active() && i.contains(x, y)).map(|i| i.part).max_by_key(|p| matches!(p, Part::Pin(_)));
        // The title above the cover leads to the same place.
        let title = |i: &&Item| matches!(i.look, Look::Player(player::Look::Headline { .. })) && i.contains(x, y);
        let hit = hit.or_else(|| self.items().iter().find(title).and_then(|_| self.items().iter().find(|i| i.part == Part::Source)).map(|i| i.part));
        // The closed notch is one button, up to the edge of the screen.
        hit.or((!self.stage.shown.is_some_and(Shown::open)).then_some(Part::Open))
    }
    /// Where in the line the pointer is.
    fn letter(&self, x: i32) -> usize {
        let px = self.theme.size.body * self.stage.monitor.scale;
        self.g.text_hit(self.line.text(), Font::Text, px, x as f32 - self.field().unwrap_or(0.) + draw::shift(&self.g, &self.theme, &self.line, self.stage.monitor.scale))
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
            Part::None | Part::Said(_) | Part::Seek => {}
            Part::Open if matches!(self.news, Some(News::Attention(_))) => {
                (self.news, self.pointer) = (None, Pointer::default());
                cancel_timer(self.control, TIMER_NEWS);
                self.go_to(self.asker)?;
                return self.show();
            }
            Part::Open => { self.wait(None); return self.think(Mind::press) }
            Part::Music | Part::Files | Part::Clips | Part::Timer | Part::Agents => if let Some(p) = PAGES.iter().find(|p| p.1 == part) { return self.turn(p.0) },
            Part::Search => { self.take_keys()?; return self.light(Some(part), true) }
            Part::TurnOn => self.out.push(Request::KeepCopies),
            Part::Connect => self.out.push(Request::Connect(Agent::Claude)),
            Part::ConnectCodex => self.out.push(Request::Connect(Agent::Codex)),
            Part::Allow | Part::Deny => return self.answer(part == Part::Allow),
            Part::Show => if let Some(w) = self.agents.waiting().first().map(|w| w.window) { return self.go_to(w) },
            Part::Session(i) => if let Some(w) = self.agents.sessions().get(i as usize).map(|s| s.window) { return self.go_to(w) },
            Part::Clip(i) => if let Some(t) = self.clip(i).and_then(|c| self.clips.get(c)).map(|c| c.text.clone()) { return self.copy_text(&t) },
            Part::Pin(i) => if let Some(c) = self.clip(i) { return self.pin(c) },
            Part::Clear if self.tab == Shown::Clips => { Rc::make_mut(&mut self.clips).clear(); self.find(); return self.show() }
            Part::Focus => { self.times.focus.toggle(system::ticks()); return self.show() }
            Part::FocusReset => { self.times.focus.reset(); return self.show() }
            Part::Minutes(n) => { self.times.focus.set(n.into()); return self.show() }
            Part::Shorter | Part::Longer => { self.times.focus.change(part == Part::Longer); return self.show() }
            Part::Watch => { self.times.watch.toggle(system::ticks()); return self.show() }
            Part::WatchReset => { self.times.watch.reset(); return self.show() }
            Part::File(_) => { if let Some(p) = self.paths(part).pop() { self.worker.send(Job::Open(p)) } return self.think(Mind::close) }
            Part::All => { files::copy(&self.shelf.paths()); }
            Part::Clear => { self.shelf.clear(); return self.filed() }
            Part::Earlier | Part::Later => { let n = if self.tab == Shown::Clips { CLIPS } else { FIT_MORE } as isize; return self.page_by(if part == Part::Later { n } else { -n }) }
            Part::Source => {
                if let Some(m) = self.media() { platform::player::show(&m.app, &m.title) }
                // Another window gets the keyboard, so nothing is given back.
                return self.think(Mind::close);
            }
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
        if to == self.lit && keyboard == self.keyboard && (!keyboard || self.typing == (to == Some(Part::Search))) { return Ok(()) }
        let told = self.keyboard || keyboard;
        (self.lit, self.keyboard) = (to, keyboard);
        // The pointer may go anywhere without ending what is being typed.
        if keyboard && self.typing != (to == Some(Part::Search)) { self.typing ^= true; return self.show() }
        self.shine()?;
        if told { self.tell() }
        Ok(())
    }
    fn shine(&self) -> Result<()> {
        // The slider's handle and the closed notch itself are enough under the pointer. The field shows by itself that it has the keyboard.
        let item = self.lit.and_then(|p| self.items().iter().find(|i| i.part == p)).filter(|i| !matches!(i.part, Part::Open | Part::Search) && (self.keyboard || i.part != Part::Seek));
        for (n, l) in self.stage.layers.iter().enumerate() { l.glow.SetIsVisible(item.is_some() && self.stage.shown.is_some_and(|s| s as usize == n))? }
        let (Some(i), Some(shown)) = (item, self.stage.shown) else { return Ok(()) };
        let glow = &self.stage.layers[shown as usize].glow;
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
        let focus = if self.typing { Some(Part::Search) } else { self.lit.filter(|_| self.keyboard) }.map_or(0, |p| p.id());
        self.stage.access.set("Notch", Role::Toolbar, &c, focus);
    }
}
impl Drop for Notch { fn drop(&mut self) { for t in [TIMER_MIND, TIMER_NEWS, TIMER_SECOND, TIMER_SETTLE, TIMER_LINGER, TIMER_TIMES, TIMER_READY, TIMER_BACK, TIMER_CALL] { cancel_timer(self.control, t) } self.watch.notch(None) } }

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
        let shape = Shape::new(g, &l.theme, l.set.floating, s)?;
        let half = ((MOST[0] / 2. + ROOM + SWING) * s).ceil() as i32;
        let mid = (r.left + r.right) / 2;
        picture.place(Rect::new(mid - half, r.top, mid + half, r.top + ((MARGIN + MOST[1] + ROOM + SWING) * s).ceil() as i32));
        shape.root.SetOffset(v3(half as f32, 0.))?;
        scene.root.Children()?.InsertAtTop(&shape.root)?;
        let layers = [Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?, Layer::new(g)?];
        Ok(Self { _news: news, access, drops, picture, _scene: scene, input, monitor: l.monitor, shape, layers, shown: None, at: (0., 0.), hidden: true })
    }

    /// Width of the page that is shown, at 100% scaling.
    fn wide(&self) -> f32 { self.shown.map_or(0., |s| self.layers[s as usize].wide) }

    fn show(&mut self, g: &Gfx, t: &Theme, set: &Set, shown: Shown, page: Page) -> Result<()> {
        let s = self.monitor.scale;
        let (wide, high) = (page.1, page.2);
        let paper = page.0.iter().find(|i| i.look == Look::Player(player::Look::Paper)).and_then(|i| player::toned(t, i.tone));
        self.shape.tint(g, paper.map_or(t.solid, |t| t.solid))?;
        self.layers[shown as usize].fill(g, t, &self.shape, s, page)?;
        let open = shown.open();
        let r = if open && !t.contrast { t.radius.panel } else { CLOSED_ROUND };
        let r = if set.floating && !open && !t.contrast { high / 2. } else { r.min(high / 2.) };
        let (away, top) = (shown == Shown::Away, if set.floating { MARGIN } else { 0. });
        // Hidden, it waits above the edge of the screen, shadow and all.
        self.shape.go(g, t, Form { w: wide * s, h: high * s, r: r * s, top: if away { -(high + MARGIN) } else { top } * s })?;

        // Up to the edge of the screen, so throwing the pointer there works.
        let (r, ear) = (self.monitor.free, if open { 0. } else { EAR });
        let mid = (r.left + r.right) / 2;
        let half = ((wide / 2. + ear) * s).round() as i32;
        // This also happens each second for a timer, so it mustn't come in front of the overview.
        self.input.resize(Rect::new(mid - half, r.top, mid + half, r.top + if away { FEELER } else { ((top + high) * s).round() as i32 }));
        self.at = (half as f32 - (wide * s / 2.).round(), if away { 0. } else { (top * s).round() });

        let was = self.shown.replace(shown);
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
