//! The launcher: one search line that grows when there is something to show.
#![forbid(unsafe_code)]
mod panel;
mod preview;

use panel::{MORE_ID, Panel, View, has_more};
use platform::finder::Finder;
use platform::gfx::Gfx;
use platform::shell::{Monitor, here, native};
use platform::worker::{Job, Worker};
use platform::window::timer;
use platform::system::{Power, power};
use platform::{Event, Key, Result, Value, WinId, With, apps, clipboard, files, system};
use shell_core::apps::{App, Handle, Window};
use shell_core::clips::Clips;
use shell_core::commands::{Command, State};
use shell_core::edit::Line;
use shell_core::options::{self, Offer, Options, Verb, is_program};
use shell_core::peek::{self, Peek, Refused, new_name, stem};
use shell_core::pointer::Pointer;
use shell_core::search::{Found, History, Hit, Kind, Look, Now, Open, encode, fewer, instant, listed, nothing, only_apps, with_files};
use shell_core::settings::Settings;
use shell_core::winkey::{Instead, Left};
use std::rc::Rc;
use ui::menu::From;
use ui::options::offers;
use ui::text::edit;
use ui::{Menu, Outcome, Row, Theme};

pub const HOTKEY: i32 = 3;
const TIMER_FIT: usize = 60;
/// How long an app list counts as fresh, in milliseconds.
const FRESH: u64 = 60_000;
const FILES: usize = 4;
/// So many always have room.
const ROOM: usize = 2;
/// Results when only one kind is asked for.
const ONLY: usize = 8;
/// Things opened lately, shown before anything is typed.
const RECENT: usize = 7;
/// Shown while a new name is typed.
const NAMING: &str = "Enter renames it. Esc leaves it as it is";
/// How far the pointer moves with the button down before it takes a file along, at 100% scaling.
const FAR: f32 = 6.;

pub enum Request {
    /// Store these. They changed.
    Apps(Vec<App>),
    History(History),
    /// Pin this to Start.
    Pin(App),
    /// What the launcher can't do by itself.
    Do(Command),
}

#[derive(Clone)]
enum Act { Open(Hit), Show(Hit), Take(Offer, Open), Pin(App), Dock(App), Uninstall, Peek, Copy(String), CopyPath(String), Rename(String, bool), Recycle(String), Power(Power), Nothing }

/// The menu of an app waits for Windows to say what the app offers.
struct Waiting { key: String, at: Option<(i32, i32)>, keyboard: bool }

/// A new name being typed for a file.
struct Naming { path: String, line: Line, /** Windows is at it. */ busy: bool }

pub struct Launcher {
    g: Rc<Gfx>,
    worker: Worker,
    control: WinId,
    finder: Finder,
    theme: Theme,
    set: Settings,
    screens: Vec<Monitor>,
    apps: Vec<App>,
    windows: Vec<Window>,
    /// The texts that were copied lately, while it is open.
    clips: Option<Rc<Clips>>,
    /// What can be done with the sound and the music now.
    state: State,
    listed: Option<u64>,
    history: History,
    panel: Option<Panel>,
    open: bool,
    /// The app to return to.
    back: Handle,
    line: Line,
    /// What to look for. Everything, each time it opens.
    kind: Kind,
    hits: Vec<Hit>,
    files: Vec<Found>,
    /// The index hasn't answered for the current text yet.
    waiting: bool,
    /// Enter was pressed before there was anything to open.
    eager: bool,
    /// None while the only thing to choose is a web search and files may still turn up.
    chosen: Option<usize>,
    /// The user picked a row, rather than leaving it at the first.
    moved: bool,
    pointer: Pointer,
    dragging: bool,
    /// The file the button went down on, and where.
    press: Option<(String, i32, i32)>,
    /// That file is on its way to somewhere else.
    carrying: bool,
    /// Shows what is in the chosen file. Off, each time it opens.
    peeking: bool,
    peek: Option<Peek>,
    naming: Option<Naming>,
    /// Windows moves something to the Recycle Bin, and may ask about it.
    binning: bool,
    /// What became of it, until something else is done.
    note: Option<String>,
    asked: Option<Waiting>,
    menu: Option<Menu<Act>>,
    left: Left,
    instead: Instead,
    out: Vec<Request>,
}

impl Launcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: Rc<Gfx>, worker: Worker, finder: Finder, control: WinId, theme: Theme, set: Settings, screens: &[Monitor], apps: Vec<App>, history: History) -> Result<Self> {
        let mut l = Self {
            g, worker, control, finder, theme, set, screens: screens.to_vec(), apps, windows: vec![], clips: None, state: State::default(), listed: None, history, panel: None, open: false, back: 0, line: Line::default(), kind: Kind::All, hits: vec![], files: vec![],
            waiting: false, eager: false, chosen: None, moved: false, pointer: Pointer::default(), dragging: false, press: None, carrying: false, peeking: false, peek: None, naming: None, binning: false, note: None, asked: None, menu: None, left: Left::default(), instead: Instead::default(), out: vec![],
        };
        l.refresh_apps();
        // Built now, so the first use is as quick as the rest.
        l.prepare(screens.first().copied())?;
        Ok(l)
    }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }

    pub fn update(&mut self, theme: Theme, set: Settings, screens: &[Monitor]) -> Result<()> {
        self.close(false)?;
        (self.theme, self.set, self.screens, self.panel) = (theme, set, screens.to_vec(), None);
        self.prepare(screens.first().copied())
    }
    pub fn is_open(&self) -> bool { self.open }
    /// Call before each event with what was copied, or with nothing once it is closed.
    pub fn lend(&mut self, clips: Option<Rc<Clips>>) { self.clips = clips }
    /// Whether it closed a moment ago because something else came to the front.
    pub fn just_left(&self) -> bool { self.left.just(system::age()) }
    /// Call with whether Windows' own Start or Search is in front, whenever that may have changed.
    pub fn theirs(&mut self, front: bool) { self.left.front(system::age(), front) }
    /// The app the user was in before.
    pub fn back(&self) -> Handle { self.back }
    /// Closes because something else came to the front, and remembers when.
    pub fn leave(&mut self) -> Result<()> { self.left = Left::at(system::age()); self.close(false) }
    /// Notes what was opened elsewhere, such as from Start.
    pub fn opened(&mut self, open: &Open) { self.history.note(open, system::now()); self.out.push(Request::History(self.history.clone())) }
    /// Opens with text that was typed elsewhere. `back` is the app that gets the keyboard back.
    pub fn open_with(&mut self, text: &str, back: Handle) -> Result<()> {
        if !self.open { self.toggle()? }
        if back != 0 { self.back = back }
        if text.is_empty() { return Ok(()) }
        self.line.insert(text);
        self.typed()
    }
    pub fn forget(&mut self) { self.history = History::default(); self.out.push(Request::History(History::default())) }

    fn refresh_apps(&mut self) {
        if self.listed.is_none_or(|t| system::age() > t + FRESH) { self.finder.apps() }
    }
    fn prepare(&mut self, m: Option<Monitor>) -> Result<()> {
        let Some(m) = m.filter(|m| self.panel.as_ref().is_none_or(|p| !p.monitor.same(m))) else { return Ok(()) };
        self.panel = Some(Panel::new(&self.g, &self.theme, m)?);
        Ok(())
    }

    /// Opens in place of Windows' Search, which has just closed.
    pub fn open_instead(&mut self) -> Result<()> {
        if self.open { return Ok(()) }
        self.toggle()?;
        self.instead = Instead::at(system::age());
        Ok(())
    }
    /// Whether it has just lost the keyboard to the app from before without anyone asking, and got it back.
    fn retake(&mut self) -> bool {
        let front = apps::front().map(|f| f.0);
        let app = native().is_none() && front.is_none_or(|f| f == self.back);
        self.open && self.menu.is_none() && self.instead.retake(system::age(), app) && self.panel.as_ref().is_some_and(Panel::take_over)
    }
    /// Opens on the screen the user is working on, or closes if it is already open.
    pub fn toggle(&mut self) -> Result<()> {
        if self.open { return self.close(true) }
        let (x, y) = here();
        let m = self.screens.iter().find(|m| m.rect.contains(x, y)).or(self.screens.first()).copied();
        self.prepare(m)?;
        self.look_back();
        self.finder.wake();
        // Titles change without a word.
        self.worker.send(Job::ListWindows);
        self.kind = Kind::All;
        (self.open, self.pointer, self.dragging, self.left, self.instead) = (true, Pointer::default(), false, Left::default(), Instead::default());
        self.typed()?;
        if let Some(p) = &mut self.panel { p.show(&self.g, &self.theme)? }
        if self.recent() { self.finder.missing(self.history.files()) }
        self.refresh_apps();
        Ok(())
    }
    /// Whether it lists what was opened lately.
    fn recent(&self) -> bool { self.set.launcher.recent && self.kind == Kind::All && self.line.text().trim().is_empty() }
    fn look(&self) -> Look { Look { text: self.line.text().trim().into(), kind: self.kind } }
    /// The kinds to choose from, once there is something to choose. They are about files.
    fn kinds(&self) -> Option<Kind> { (self.set.launcher.files && (self.kind != Kind::All || !self.line.text().trim().is_empty())).then_some(self.kind) }
    fn turn(&mut self, kind: Kind) -> Result<()> {
        if !self.set.launcher.files || kind == self.kind { return Ok(()) }
        self.kind = kind;
        self.files.clear();
        self.typed()
    }
    /// Remembers the app in front. Our own menus don't count, and between two windows there may be none.
    fn look_back(&mut self) { if let Some((f, _)) = apps::front() { self.back = f } }
    fn close(&mut self, give_back: bool) -> Result<()> {
        if !std::mem::take(&mut self.open) { return Ok(()) }
        (self.asked, self.menu) = (None, None);
        (self.press, self.carrying, self.peeking, self.peek, self.naming, self.note) = (None, false, false, None, None, None);
        if let Some(p) = &mut self.panel { p.hide()? }
        self.line.clear();
        (self.hits, self.files) = (vec![], vec![]);
        self.finder.rest();
        if give_back && self.back != 0 { apps::focus(self.back) }
        Ok(())
    }

    /// Call when the text changed.
    fn typed(&mut self) -> Result<()> {
        let look = self.look();
        let q = &look.text;
        (self.moved, self.eager, self.asked, self.note) = (false, false, None, None);
        // One letter fits nearly everything. Of one kind, the latest are of use even without any.
        self.waiting = self.set.launcher.files && match self.kind { Kind::All | Kind::Inside => q.chars().filter(|c| c.is_alphanumeric()).count() > 1, Kind::Apps => false, _ => true };
        if self.waiting { self.finder.files(&look) } else { self.files.clear() }
        self.list(q);
        self.choose_first();
        self.draw()
    }
    fn choose_first(&mut self) {
        // What was opened lately is an offer. Enter alone shouldn't open any of it.
        if self.recent() { self.chosen = None; return }
        if self.kind != Kind::All {
            // What is offered instead of a result has to be picked. The files found inside may still be those for the text before.
            let real = self.hits.first().is_some_and(|h| matches!(h.open, Open::App(_) | Open::File { .. }));
            self.chosen = (real && !(self.kind == Kind::Inside && self.waiting)).then_some(0);
            return;
        }
        let last = self.hits.first().is_some_and(|h| h.open.is_last());
        self.chosen = (!self.hits.is_empty() && !(last && self.waiting)).then_some(0);
    }
    fn list(&mut self, q: &str) {
        if self.recent() {
            let id = self.chosen.filter(|_| self.moved).and_then(|i| self.hits.get(i)).map(Hit::id);
            self.hits = self.history.recent(&self.apps, system::now(), RECENT);
            while self.panel.as_ref().is_some_and(|p| !p.fits(&self.hits, true, false)) && self.hits.pop().is_some() {}
            self.chosen = id.and_then(|id| self.hits.iter().position(|h| h.id() == id));
            return;
        }
        let day = system::days() as u32;
        let chosen = self.chosen.filter(|_| self.moved).and_then(|i| self.hits.get(i)).map(Hit::id);
        let kinds = self.kinds().is_some();
        if self.kind != Kind::All {
            self.hits = match self.kind {
                Kind::Apps => only_apps(q, &self.apps, &self.history, day, ONLY),
                Kind::Inside => listed(&self.files, ONLY),
                _ if q.is_empty() => listed(&self.files, ONLY),
                _ => with_files(q, vec![], &self.files, &self.history, day, None, ONLY),
            };
            if self.hits.is_empty() && !self.waiting { self.hits = nothing(&self.look()) }
            while self.panel.as_ref().is_some_and(|p| !p.fits(&self.hits, false, kinds)) && self.hits.pop().is_some() {}
            if let Some(id) = chosen { self.chosen = self.hits.iter().position(|h| h.id() == id) }
            return;
        }
        let state = State { dark: self.theme.dark, overview: self.set.overview.enabled, ..self.state };
        let now = Now { windows: &self.windows, back: self.back, clips: self.clips.as_deref(), state: Some(state), at: system::now_ms() };
        let mut base = instant(q, &self.apps, &self.history, day, &now);
        // On a low screen there is less of everything, but always room for two files, so nothing moves when they turn up.
        let spare = [(); ROOM].map(|_| Found::default());
        let spare = if self.set.launcher.files && q.chars().filter(|c| c.is_alphanumeric()).count() > 1 { &spare[..] } else { &[] };
        while self.panel.as_ref().is_some_and(|p| !p.fits(&with_room(&base, spare), false, kinds)) && fewer(&mut base, chosen.as_deref()) {}
        // Files take the room that is left, so the panel always fits the screen.
        let fits = |n: &usize| self.panel.as_ref().is_some_and(|p| p.fits(&with_files(q, base.clone(), &self.files, &self.history, day, chosen.as_deref(), *n), false, kinds));
        let most = (0..=FILES).rev().find(fits).unwrap_or(0);
        self.hits = with_files(q, base, &self.files, &self.history, day, chosen.as_deref(), most);
        if let Some(id) = chosen { self.chosen = self.hits.iter().position(|h| h.id() == id) }
    }
    fn draw(&mut self) -> Result<()> {
        let (recent, kind) = (self.recent(), self.kinds());
        let file = self.file().filter(|_| self.peeking).map(|f| f.0);
        let Some(p) = &mut self.panel else { return Ok(()) };
        if self.peek.as_ref().map(|p| &p.path) != file.as_ref() {
            self.peek = file.as_deref().map(Peek::new);
            if let (Some(f), Some(room)) = (&file, p.peek_room()) { self.finder.peek(f, room) }
        }
        let (line, naming) = self.naming.as_ref().map_or((&self.line, false), |n| (&n.line, true));
        let view = View { line, naming, kind, note: self.note.as_deref().or(naming.then_some(NAMING)), hits: &self.hits, recent, chosen: self.chosen, moved: self.moved, peek: self.peek.as_ref() };
        if p.draw(&self.g, &self.theme, view)? { timer(self.control, TIMER_FIT, self.theme.time.open + 20) }
        for (app, size) in p.wanted(&self.hits) { self.finder.picture(app, size) }
        Ok(())
    }

    /// The path of the chosen result, if it is a file or folder, and whether it is a folder.
    fn file(&self) -> Option<(String, bool)> { match &self.hits.get(self.chosen?)?.open { Open::File { path, folder } => Some((path.clone(), *folder)), _ => None } }
    /// Says something in place of the kinds.
    fn say(&mut self, what: impl Into<String>) -> Result<()> { self.note = Some(what.into()); self.draw() }
    /// Shows what is in the chosen file, or no longer.
    fn turn_peek(&mut self) -> Result<()> {
        self.note = None;
        if !self.peeking && self.panel.as_ref().is_none_or(|p| p.peek_room().is_none()) { return self.say("This screen is too narrow for a preview") }
        self.peeking = !self.peeking;
        self.draw()
    }
    /// Puts the file itself on the clipboard, or its path as a text.
    fn copy(&mut self, path: String, text: bool) -> Result<()> {
        if if text { clipboard::copy(&path) } else { files::copy(&[path]) } { return self.close(true) }
        self.resume();
        self.say("Windows couldn't copy it. It may no longer be there")
    }
    fn start_naming(&mut self, path: String, folder: bool) -> Result<()> {
        self.resume();
        let name = peek::name(&path);
        let mut line = Line::new(name);
        // The line has an end, and what doesn't fit would be lost.
        if line.text() != name { return self.say("This name is too long to change here. Try it in Explorer") }
        line.go_to(0, false);
        line.go_to(stem(name, folder), true);
        (self.naming, self.note, self.moved) = (Some(Naming { path, line, busy: false }), None, true);
        self.draw()
    }
    fn stop_naming(&mut self) -> Result<()> { (self.naming, self.note) = (None, None); self.draw() }
    fn name_key(&mut self, k: Key, with: With) -> Result<()> {
        let Some(n) = &mut self.naming else { return Ok(()) };
        if k == Key::Escape { return self.stop_naming() }
        if n.busy { return Ok(()) }
        if k == Key::Enter {
            return match new_name(n.line.text()).map(str::to_string) {
                Err(why) => self.say(why),
                Ok(new) if new == peek::name(&n.path) => self.stop_naming(),
                Ok(new) => { n.busy = true; self.finder.rename(n.path.clone(), new); Ok(()) }
            };
        }
        if edit(&mut n.line, k, with) == Some(true) { self.note = None }
        self.draw()
    }
    fn renamed(&mut self, path: &str, to: &std::result::Result<String, Refused>) -> Result<()> {
        let asked = self.naming.as_ref().is_some_and(|n| n.path == path);
        match to {
            Err(why) => {
                if !asked { return Ok(()) }
                if let Some(n) = &mut self.naming { n.busy = false }
                self.say(why.why())
            }
            Ok(to) => {
                if self.history.moved(path, to) { self.out.push(Request::History(self.history.clone())) }
                if !self.open { return Ok(()) }
                for f in &mut self.files { if let Some(p) = peek::moved(&f.path, path, to) { (f.name, f.path) = (peek::name(&p).into(), p) } }
                // The list stays as it is, even if the new name no longer fits what was typed.
                for h in &mut self.hits { if let Open::File { path: at, .. } = &mut h.open && let Some(p) = peek::moved(at, path, to) { (h.name, *at) = (peek::name(&p).into(), p) } }
                if asked { self.naming = None }
                self.say(format!("Renamed to \u{201C}{}\u{201D}", peek::name(to)))
            }
        }
    }
    fn recycled(&mut self, path: &str, done: &std::result::Result<(), Refused>) -> Result<()> {
        self.binning = false;
        if done.is_ok() {
            let gone: Vec<String> = self.history.files().into_iter().filter(|f| peek::holds(path, f)).collect();
            if self.history.drop_files(&gone) { self.out.push(Request::History(self.history.clone())) }
        }
        if !self.open { return Ok(()) }
        self.binned(path, done)?;
        // Windows may have asked something in a window of its own, and the user gone somewhere else since.
        if self.panel.as_ref().is_some_and(|p| p.id() == apps::foreground()) || native().is_none() && apps::front().is_none() { self.resume(); return Ok(()) }
        self.leave()
    }
    /// Takes what is gone off the list, and says how it went.
    fn binned(&mut self, path: &str, done: &std::result::Result<(), Refused>) -> Result<()> {
        if done.is_ok() {
            let stays = |p: &str| !peek::holds(path, p);
            self.files.retain(|f| stays(&f.path));
            self.hits.retain(|h| !matches!(&h.open, Open::File { path, .. } if !stays(path)));
            // The next one takes its place, but only a file. Enter mustn't start a web search now.
            self.chosen = self.chosen.filter(|_| !self.hits.is_empty()).map(|i| i.min(self.hits.len() - 1)).filter(|i| has_more(&self.hits[*i]));
        }
        self.say(match done { Ok(()) => format!("\u{201C}{}\u{201D} is in the Recycle Bin", peek::name(path)), Err(why) => why.why().into() })
    }

    fn step(&mut self, by: isize) -> Result<()> {
        let n = self.hits.len() as isize;
        if n == 0 { return Ok(()) }
        let to = match self.chosen { None => if by > 0 { 0 } else { n - 1 }, Some(i) => (i as isize + by).rem_euclid(n) };
        (self.chosen, self.moved, self.note) = (Some(to as usize), true, None);
        self.draw()
    }

    fn enter(&mut self, folder: bool) -> Result<()> {
        let Some(h) = self.chosen.and_then(|i| self.hits.get(i)).cloned() else { self.eager = self.waiting; return Ok(()) };
        self.go(h, folder)
    }
    /// Opens a result, or the folder it is in.
    fn go(&mut self, h: Hit, folder: bool) -> Result<()> {
        if matches!(h.open, Open::App(_) | Open::Page(_) | Open::File { .. }) { self.opened(&h.open) }
        if let Open::Do(c) = h.open { return self.carry_out(c) }
        let back = matches!(h.open, Open::Copy(_) | Open::Clip(_));
        match h.open {
            Open::Copy(s) => { clipboard::copy(&s); }
            Open::Clip(c) => { clipboard::copy(&c.text); }
            // It has to be out of the way before another window can come to the front.
            Open::Window { handle, .. } => { self.close(false)?; apps::focus(handle); return Ok(()) }
            Open::Do(_) => {}
            Open::App(a) => self.worker.send(Job::Launch(a)),
            Open::Page(p) => self.worker.send(Job::Open(p.into())),
            Open::File { path, .. } if folder => self.finder.show(&path),
            Open::File { path, .. } => self.worker.send(Job::Open(path)),
            Open::Site(a) => self.worker.send(Job::Open(a)),
            Open::Web(q) => self.worker.send(Job::Open(format!("{}{}", self.set.launcher.engine.address(), encode(&q)))),
        }
        self.close(back)
    }

    fn carry_out(&mut self, c: Command) -> Result<()> {
        // Work could be lost. "Cancel" comes first, so pressing Enter twice does nothing.
        let ask = |l: &mut Self, title, now, p| {
            l.moved = true;
            let at = l.panel.as_ref().and_then(|p| Some(p.below_row(l.chosen?)));
            l.open_menu(title, at, vec![Row::new("Cancel", Act::Nothing), Row::new(now, Act::Power(p))], true)
        };
        match c {
            Command::SignOut => return ask(self, "Sign out?", "Sign out now", Power::SignOut),
            Command::Restart => return ask(self, "Restart this PC?", "Restart now", Power::Restart),
            Command::ShutDown => return ask(self, "Shut down this PC?", "Shut down now", Power::ShutDown),
            _ => {}
        }
        // Windows gives the keyboard to whatever comes next.
        self.close(!matches!(c, Command::Desktop | Command::Overview | Command::Settings))?;
        match c {
            Command::Lock => power(Power::Lock),
            Command::Sleep => power(Power::Sleep),
            Command::Desktop => { self.worker.send(Job::Desktop); Ok(()) }
            _ => { self.out.push(Request::Do(c)); Ok(()) }
        }
    }

    /// Shows what else can be done with the chosen result, at a point on the screen or at its button.
    fn more(&mut self, at: Option<(i32, i32)>, keyboard: bool) -> Result<()> {
        let Some(h) = self.chosen.and_then(|i| self.hits.get(i)).filter(|h| has_more(h)).cloned() else { return Ok(()) };
        // Files that turn up now mustn't choose another one.
        self.moved = true;
        match &h.open {
            Open::App(a) => {
                self.asked = Some(Waiting { key: a.key.clone(), at, keyboard });
                self.finder.options(a.clone(), if self.set.launcher.recent { options::RECENT } else { 0 });
                Ok(())
            }
            Open::File { path, folder } => {
                let mut rows = vec![Row::new("Open", Act::Open(h.clone()))];
                if is_program(path) { rows.push(Row::new(Verb::Admin.label(), Act::Take(Offer::Do(App::new("", None, Some(path)), Verb::Admin), h.open.clone()))) }
                rows.extend([
                    Row::new("Show in its folder", Act::Show(h.clone())), Row::check("Preview", self.peeking, Act::Peek), Row::Line,
                    Row::new(if *folder { "Copy folder" } else { "Copy file" }, Act::Copy(path.clone())), Row::new("Copy path", Act::CopyPath(path.clone())), Row::Line,
                    Row::new("Rename", Act::Rename(path.clone(), *folder)), Row::new("Move to the Recycle Bin", Act::Recycle(path.clone())),
                ]);
                self.open_menu(&h.name, at, rows, keyboard)
            }
            _ => Ok(()),
        }
    }
    /// Windows said what an app offers.
    fn offered(&mut self, o: &Options) -> Result<()> {
        let Some(Waiting { at, keyboard, .. }) = self.asked.take_if(|a| a.key == o.key) else { return Ok(()) };
        let Some((i, h, a)) = self.hits.iter().enumerate().find_map(|(i, h)| match &h.open { Open::App(a) if a.key == o.key => Some((i, h.clone(), a.clone())), _ => None }) else { return Ok(()) };
        // The pointer may have moved on.
        if self.chosen != Some(i) { self.chosen = Some(i); self.draw()? }
        let mut rows = vec![Row::new("Open", Act::Open(h.clone()))];
        rows.extend(offers(&a, o, |x| Act::Take(x, h.open.clone())));
        rows.push(Row::Line);
        if self.set.start.enabled { rows.push(Row::new("Pin to Start", Act::Pin(a.clone()))) }
        if self.set.dock.enabled { rows.push(Row::new("Pin to dock", Act::Dock(a))) }
        rows.push(Row::new("Uninstall or change...", Act::Uninstall));
        self.open_menu(&h.name, at, rows, keyboard)
    }
    fn open_menu(&mut self, title: &str, at: Option<(i32, i32)>, rows: Vec<Row<Act>>, keyboard: bool) -> Result<()> {
        self.asked = None;
        let Some(p) = &self.panel else { return Ok(()) };
        self.menu = Some(Menu::open(&self.g, &self.theme, p.monitor.scale, title, at.unwrap_or_else(|| p.below_more()), From::Below, p.monitor.free, rows, keyboard)?);
        Ok(())
    }
    fn act(&mut self, a: Act) -> Result<()> {
        match a {
            Act::Open(h) => self.go(h, false),
            Act::Show(h) => self.go(h, true),
            Act::Take(o, what) => self.take_up(o, &what),
            Act::Pin(a) => { self.out.push(Request::Pin(a)); self.resume(); Ok(()) }
            Act::Dock(a) => { self.worker.send(Job::PinToDock(a)); self.resume(); Ok(()) }
            Act::Power(p) => { self.close(true)?; power(p) }
            Act::Nothing => { self.resume(); Ok(()) }
            Act::Peek => { self.resume(); self.turn_peek() }
            Act::Copy(p) => self.copy(p, false),
            Act::CopyPath(p) => self.copy(p, true),
            Act::Rename(p, folder) => self.start_naming(p, folder),
            Act::Recycle(p) => {
                self.resume();
                self.binning = true;
                self.finder.recycle(self.panel.as_ref().map_or(0, |p| p.id()), p);
                Ok(())
            }
            Act::Uninstall => { self.worker.send(Job::Open("ms-settings:appsfeatures".into())); self.close(false) }
        }
    }
    /// After a menu, the keyboard belongs to the search line again.
    fn resume(&self) { if let Some(p) = &self.panel { p.activate() } }
    fn take_up(&mut self, o: Offer, what: &Open) -> Result<()> {
        if o.starts() { self.opened(what) }
        self.resume();
        let asks = o.asks();
        self.finder.take_up(self.panel.as_ref().map_or(0, |p| p.id()), o);
        // Windows asks in front of this window. It closes with the answer.
        if asks { Ok(()) } else { self.close(false) }
    }
    /// Runs the chosen result as administrator, if it is something that can run.
    fn as_admin(&mut self) -> Result<()> {
        let Some(open) = self.chosen.and_then(|i| self.hits.get(i)).map(|h| h.open.clone()) else { return Ok(()) };
        let app = match &open { Open::App(a) => a.clone(), Open::File { path, .. } if is_program(path) => App::new("", None, Some(path)), _ => return Ok(()) };
        self.take_up(Offer::Do(app, Verb::Admin), &open)
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        if let Some(m) = &mut self.menu {
            let to_menu = match e { Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::RightUp { win, .. } | Event::Key { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } => *win == m.id(), _ => false };
            if to_menu {
                match m.handle(&self.g, e)? {
                    Outcome::Open => return Ok(()),
                    Outcome::Closed => {
                        self.menu = None;
                        if !matches!(e, Event::Deactivated { .. }) { self.resume(); return Ok(()) }
                        // The user clicked on the launcher, or somewhere else.
                        return if self.panel.as_ref().is_some_and(|p| p.id() == apps::foreground()) { Ok(()) } else { self.leave() };
                    }
                    Outcome::Picked(a) => { self.menu = None; return self.act(a) }
                }
            }
        }
        match e {
            Event::Options(o) if self.open => return self.offered(o),
            Event::Elevated(true) if self.open => return self.close(false),
            Event::Renamed { path, to } => return self.renamed(path, to),
            Event::Recycled { path, done } => return self.recycled(path, done),
            // An answer about a file that is no longer chosen comes too late.
            Event::Peek(p) if self.peek.as_ref().is_some_and(|x| x.path == p.path) => { self.peek = Some(p.clone()); return self.draw() }
            Event::Hotkey(HOTKEY) => return self.toggle(),
            Event::Timer(TIMER_FIT) => { if let Some(p) = &mut self.panel { p.settle() } return Ok(()) }
            Event::Foreground if !self.open => { self.look_back(); return Ok(()) }
            Event::Apps(all) => {
                self.listed = Some(system::age());
                if *all != self.apps {
                    let first = self.apps.is_empty();
                    self.apps = all.clone();
                    self.out.push(Request::Apps(all.clone()));
                    if first && self.open { return self.typed() }
                }
                return Ok(());
            }
            Event::WindowList(all) => {
                if *all == self.windows { return Ok(()) }
                self.windows = all.clone();
                // Whoever has chosen something already keeps the list as it is.
                if !self.open || self.moved || self.menu.is_some() || self.kind != Kind::All || self.recent() { return Ok(()) }
                self.list(&self.look().text);
                self.choose_first();
                return self.draw();
            }
            Event::Status(s) => {
                (self.state.muted, self.state.track) = (s.volume.map(|v| v.muted), s.media.as_ref().map(|m| (m.playing, m.previous, m.next)));
                return Ok(());
            }
            Event::Missing(gone) => {
                if !self.history.drop_files(gone) { return Ok(()) }
                self.out.push(Request::History(self.history.clone()));
                if !self.open || !self.recent() { return Ok(()) }
                self.list("");
                return self.draw();
            }
            Event::Picture { key, size, pixels } => {
                if let Some(p) = &mut self.panel { p.picture(&self.g, key, *size, pixels, &self.hits)? }
                return Ok(());
            }
            // Some files weren't known yet when they were asked for.
            Event::Listed => { if self.open && self.set.launcher.files && (self.kinds().is_some() && self.kind != Kind::Apps) { self.finder.files(&self.look()) } return Ok(()) }
            Event::Found { look, files } if self.open => {
                if *look != self.look() { return Ok(()) }
                (self.files, self.waiting) = (files.clone(), false);
                self.list(&look.text);
                if self.chosen.is_none() || !self.moved { self.choose_first() }
                // The early Enter was for an app or a file. A web search has to be picked.
                let web = self.chosen.and_then(|i| self.hits.get(i)).is_none_or(|h| h.open.is_last());
                if std::mem::take(&mut self.eager) && !web { return self.enter(false) }
                return self.draw();
            }
            _ => {}
        }
        let Some(p) = self.panel.as_ref().filter(|_| self.open) else { return Ok(()) };
        let me = p.id();
        // The menu belongs to the chosen row, so the pointer passes over the others on its way there.
        if self.menu.is_some() && matches!(e, Event::Move { win, .. } | Event::Deactivated { win } if *win == me) { return Ok(()) }
        match *e {
            Event::Typed { win, ref text } if win == me && self.naming.is_some() => {
                if let Some(n) = self.naming.as_mut().filter(|n| !n.busy) { n.line.insert(text); self.note = None }
                self.draw()
            }
            Event::Typed { win, ref text } if win == me => { self.line.insert(text); self.typed() }
            Event::Key { win, key, with } if win == me => self.key(key, with),
            Event::Move { win, x, y } if win == me => {
                // The pointer may rest where a row appears. Only real movement chooses it.
                let still = !self.pointer.moved(x, y);
                if self.dragging {
                    let line = self.naming.as_mut().map_or(&mut self.line, |n| &mut n.line);
                    let at = p.text_at(&self.g, line, x);
                    line.go_to(at, true);
                    return self.draw();
                }
                if self.naming.is_some() { return Ok(()) }
                let far = FAR * p.monitor.scale;
                if let Some((path, ..)) = self.press.take_if(|d| ((x - d.1) as f32).hypot((y - d.2) as f32) > far) {
                    self.carrying = true;
                    files::drag(me, vec![path]);
                    return Ok(());
                }
                let row = p.row(x, y);
                if still || row.is_none() || row == self.chosen { return Ok(()) }
                (self.chosen, self.moved) = (row, true);
                self.draw()
            }
            Event::Down { win, x, y } if win == me => {
                if !p.in_field(x, y) {
                    let path = p.row(x, y).filter(|_| self.naming.is_none() && !p.on_more(x, y)).and_then(|i| match &self.hits.get(i)?.open { Open::File { path, .. } => Some(path.clone()), _ => None });
                    self.press = path.map(|path| (path, x, y));
                    return Ok(());
                }
                self.dragging = true;
                let line = self.naming.as_mut().map_or(&mut self.line, |n| &mut n.line);
                let at = p.text_at(&self.g, line, x);
                line.go_to(at, false);
                self.draw()
            }
            Event::Up { win, x, y } if win == me => {
                self.press = None;
                if std::mem::take(&mut self.dragging) { return Ok(()) }
                // A click beside a new name only leaves it.
                if self.naming.is_some() && !p.in_field(x, y) { return self.stop_naming() }
                if let Some(k) = p.kind_at(x, y) { return self.turn(k) }
                let (row, more) = (p.row(x, y), p.on_more(x, y));
                if more { return self.more(None, false) }
                if row.is_some() { self.chosen = row; self.enter(false) } else if p.outside(x, y) { self.close(true) } else { Ok(()) }
            }
            Event::RightUp { win, x, y } if win == me => {
                let (Some(row), at) = (p.row(x, y), p.on_screen(x, y)) else { return Ok(()) };
                (self.chosen, self.moved, self.naming, self.note) = (Some(row), true, None, None);
                self.draw()?;
                self.more(Some(at), false)
            }
            // It stays until the file is somewhere else, so letting go too early does nothing.
            // Its window goes on a little around what is seen, and would be in the way of a drop there.
            Event::DragOver { win, x, y } if win == me => if self.carrying && p.outside(x, y) { self.close(false) } else { Ok(()) },
            Event::DragLeave { win } if win == me => if self.carrying && p.left() { self.close(false) } else { Ok(()) },
            Event::Dragged { win, .. } if win == me => { self.carrying = false; Ok(()) }
            Event::Deactivated { win } if win == me => if self.binning || self.retake() { Ok(()) } else { self.leave() },
            Event::Close { win } if win == me => self.close(true),
            Event::Access { win, id: MORE_ID, focus } if win == me => if focus { Ok(()) } else { self.more(None, true) },
            Event::Access { win, id, focus } if win == me => {
                if let Some(k) = Panel::kind_of(id) { return if focus { Ok(()) } else { self.turn(k) } }
                let Some(i) = Panel::row_of(id).filter(|i| *i < self.hits.len()) else { return Ok(()) };
                (self.chosen, self.moved) = (Some(i), true);
                if focus { self.draw() } else { self.enter(false) }
            }
            Event::Set { win, value: Value::Text(ref s), .. } if win == me && self.naming.is_some() => { if let Some(n) = self.naming.as_mut().filter(|n| !n.busy) { n.line = Line::new(s) } self.draw() }
            Event::Set { win, value: Value::Text(ref s), .. } if win == me => { self.line = Line::new(s); self.typed() }
            _ => Ok(()),
        }
    }

    fn key(&mut self, k: Key, with: With) -> Result<()> {
        if self.naming.is_some() { return self.name_key(k, with) }
        let changed = match k {
            Key::Down => return self.step(1),
            Key::Up => return self.step(-1),
            Key::Tab if self.set.launcher.files => return self.turn(self.kind.step(if with.shift { -1 } else { 1 })),
            Key::Tab => return self.step(if with.shift { -1 } else { 1 }),
            // Takes one thing off the list of what was opened lately.
            Key::Delete if self.recent() && self.moved && self.line.is_empty() => {
                let Some((i, id)) = self.chosen.and_then(|i| Some((i, self.hits.get(i)?.id()))) else { return Ok(()) };
                self.history.remove(&id);
                self.out.push(Request::History(self.history.clone()));
                self.list("");
                self.chosen = (!self.hits.is_empty()).then(|| i.min(self.hits.len() - 1));
                return self.draw();
            }
            Key::Menu => return self.more(None, true),
            Key::Peek => return self.turn_peek(),
            Key::Rename => return match self.file() { Some((path, folder)) => self.start_naming(path, folder), None => Ok(()) },
            // With nothing selected in the text, this is about the result.
            Key::Copy if with.shift || self.line.selected().is_empty() => return match self.file() { Some((path, _)) => self.copy(path, with.shift), None => Ok(()) },
            // At the end of the text, where it has nothing else to do.
            Key::Right if with == With::default() && self.line.selection() == (self.line.text().len(), self.line.text().len()) => return self.more(None, true),
            Key::Enter if with.ctrl && with.shift => return self.as_admin(),
            Key::Enter => return self.enter(with.ctrl),
            Key::Escape if self.peek.is_some() => return self.turn_peek(),
            Key::Escape if self.line.is_empty() && self.kind != Kind::All => return self.turn(Kind::All),
            Key::Escape if self.line.is_empty() => return self.close(true),
            Key::Escape => { self.line.clear(); true }
            _ => edit(&mut self.line, k, with).unwrap_or(false),
        };
        if changed { self.typed() } else { self.draw() }
    }
}

/// The list with some made-up files, to see whether they would fit.
fn with_room(hits: &[Hit], files: &[Found]) -> Vec<Hit> {
    let mut all = hits.to_vec();
    let at = all.iter().position(|h| h.open.is_last()).unwrap_or(all.len());
    all.splice(at..at, listed(files, files.len()));
    all
}

#[cfg(test)]
mod tests;
