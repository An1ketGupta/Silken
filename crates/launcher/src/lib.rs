//! The launcher: one search line that grows when there is something to show.
#![forbid(unsafe_code)]
mod panel;

use panel::{MORE_ID, Panel, has_more};
use platform::finder::Finder;
use platform::gfx::Gfx;
use platform::shell::{Monitor, here, native};
use platform::worker::{Job, Worker};
use platform::window::timer;
use platform::{Event, Key, Result, Value, WinId, With, apps, clipboard, system};
use shell_core::apps::{App, Handle};
use shell_core::edit::Line;
use shell_core::options::{self, Offer, Options, Verb, is_program};
use shell_core::pointer::Pointer;
use shell_core::search::{Found, History, Hit, Kind, Look, Open, encode, instant, listed, nothing, only_apps, with_files};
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
/// Results when only one kind is asked for.
const ONLY: usize = 8;
/// Things opened lately, shown before anything is typed.
const RECENT: usize = 7;

pub enum Request {
    /// Store these. They changed.
    Apps(Vec<App>),
    History(History),
    /// Pin this to Start.
    Pin(App),
}

#[derive(Clone)]
enum Act { Open(Hit), Show(Hit), Take(Offer, Open), Pin(App), Dock(App), Uninstall }

/// The menu of an app waits for Windows to say what the app offers.
struct Waiting { key: String, at: Option<(i32, i32)>, keyboard: bool }

pub struct Launcher {
    g: Rc<Gfx>,
    worker: Worker,
    control: WinId,
    finder: Finder,
    theme: Theme,
    set: Settings,
    screens: Vec<Monitor>,
    apps: Vec<App>,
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
            g, worker, control, finder, theme, set, screens: screens.to_vec(), apps, listed: None, history, panel: None, open: false, back: 0, line: Line::default(), kind: Kind::All, hits: vec![], files: vec![],
            waiting: false, eager: false, chosen: None, moved: false, pointer: Pointer::default(), dragging: false, asked: None, menu: None, left: Left::default(), instead: Instead::default(), out: vec![],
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
        (self.moved, self.eager, self.asked) = (false, false, None);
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
        let only_web = self.hits.first().is_some_and(|h| matches!(h.open, Open::Web(_)));
        self.chosen = (!self.hits.is_empty() && !(only_web && self.waiting)).then_some(0);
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
        let base = instant(q, &self.apps, &self.history, day);
        // Files take the room that is left, so the panel always fits the screen.
        let fits = |n: &usize| self.panel.as_ref().is_some_and(|p| p.fits(&with_files(q, base.clone(), &self.files, &self.history, day, chosen.as_deref(), *n), false, kinds));
        let most = (0..=FILES).rev().find(fits).unwrap_or(0);
        self.hits = with_files(q, base, &self.files, &self.history, day, chosen.as_deref(), most);
        if let Some(id) = chosen { self.chosen = self.hits.iter().position(|h| h.id() == id) }
    }
    fn draw(&mut self) -> Result<()> {
        let (recent, kinds) = (self.recent(), self.kinds());
        let Some(p) = &mut self.panel else { return Ok(()) };
        if p.draw(&self.g, &self.theme, &self.line, kinds, &self.hits, recent, self.chosen, self.moved)? { timer(self.control, TIMER_FIT, self.theme.time.open + 20) }
        for (app, size) in p.wanted(&self.hits) { self.finder.picture(app, size) }
        Ok(())
    }

    fn step(&mut self, by: isize) -> Result<()> {
        let n = self.hits.len() as isize;
        if n == 0 { return Ok(()) }
        let to = match self.chosen { None => if by > 0 { 0 } else { n - 1 }, Some(i) => (i as isize + by).rem_euclid(n) };
        (self.chosen, self.moved) = (Some(to as usize), true);
        self.draw()
    }

    fn enter(&mut self, folder: bool) -> Result<()> {
        let Some(h) = self.chosen.and_then(|i| self.hits.get(i)).cloned() else { self.eager = self.waiting; return Ok(()) };
        self.go(h, folder)
    }
    /// Opens a result, or the folder it is in.
    fn go(&mut self, h: Hit, folder: bool) -> Result<()> {
        if matches!(h.open, Open::App(_) | Open::Page(_) | Open::File { .. }) { self.opened(&h.open) }
        let back = matches!(h.open, Open::Copy(_));
        match h.open {
            Open::Copy(s) => { clipboard::copy(&s); }
            Open::App(a) => self.worker.send(Job::Launch(a)),
            Open::Page(p) => self.worker.send(Job::Open(p.into())),
            Open::File { path, .. } if folder => self.finder.show(&path),
            Open::File { path, .. } => self.worker.send(Job::Open(path)),
            Open::Site(a) => self.worker.send(Job::Open(a)),
            Open::Web(q) => self.worker.send(Job::Open(format!("{}{}", self.set.launcher.engine.address(), encode(&q)))),
        }
        self.close(back)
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
            Open::File { path, .. } => {
                let mut rows = vec![Row::new("Open", Act::Open(h.clone()))];
                if is_program(path) { rows.push(Row::new(Verb::Admin.label(), Act::Take(Offer::Do(App::new("", None, Some(path)), Verb::Admin), h.open.clone()))) }
                rows.push(Row::new("Show in its folder", Act::Show(h.clone())));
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
                let web = self.chosen.and_then(|i| self.hits.get(i)).is_none_or(|h| matches!(h.open, Open::Web(_)));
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
            Event::Typed { win, ref text } if win == me => { self.line.insert(text); self.typed() }
            Event::Key { win, key, with } if win == me => self.key(key, with),
            Event::Move { win, x, y } if win == me => {
                // The pointer may rest where a row appears. Only real movement chooses it.
                let still = !self.pointer.moved(x, y);
                if self.dragging { let at = p.text_at(&self.g, &self.line, x); self.line.go_to(at, true); return self.draw() }
                let row = p.row(x, y);
                if still || row.is_none() || row == self.chosen { return Ok(()) }
                (self.chosen, self.moved) = (row, true);
                self.draw()
            }
            Event::Down { win, x, y } if win == me => {
                if !p.in_field(x, y) { return Ok(()) }
                let at = p.text_at(&self.g, &self.line, x);
                self.dragging = true;
                self.line.go_to(at, false);
                self.draw()
            }
            Event::Up { win, x, y } if win == me => {
                if std::mem::take(&mut self.dragging) { return Ok(()) }
                if let Some(k) = p.kind_at(x, y) { return self.turn(k) }
                let (row, more) = (p.row(x, y), p.on_more(x, y));
                if more { return self.more(None, false) }
                if row.is_some() { self.chosen = row; self.enter(false) } else if p.outside(x, y) { self.close(true) } else { Ok(()) }
            }
            Event::RightUp { win, x, y } if win == me => {
                let (Some(row), at) = (p.row(x, y), p.on_screen(x, y)) else { return Ok(()) };
                (self.chosen, self.moved) = (Some(row), true);
                self.draw()?;
                self.more(Some(at), false)
            }
            Event::Deactivated { win } if win == me => if self.retake() { Ok(()) } else { self.leave() },
            Event::Close { win } if win == me => self.close(true),
            Event::Access { win, id: MORE_ID, focus } if win == me => if focus { Ok(()) } else { self.more(None, true) },
            Event::Access { win, id, focus } if win == me => {
                if let Some(k) = Panel::kind_of(id) { return if focus { Ok(()) } else { self.turn(k) } }
                let Some(i) = Panel::row_of(id).filter(|i| *i < self.hits.len()) else { return Ok(()) };
                (self.chosen, self.moved) = (Some(i), true);
                if focus { self.draw() } else { self.enter(false) }
            }
            Event::Set { win, value: Value::Text(ref s), .. } if win == me => { self.line = Line::new(s); self.typed() }
            _ => Ok(()),
        }
    }

    fn key(&mut self, k: Key, with: With) -> Result<()> {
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
            // At the end of the text, where it has nothing else to do.
            Key::Right if with == With::default() && self.line.selection() == (self.line.text().len(), self.line.text().len()) => return self.more(None, true),
            Key::Enter if with.ctrl && with.shift => return self.as_admin(),
            Key::Enter => return self.enter(with.ctrl),
            Key::Escape if self.line.is_empty() && self.kind != Kind::All => return self.turn(Kind::All),
            Key::Escape if self.line.is_empty() => return self.close(true),
            Key::Escape => { self.line.clear(); true }
            _ => edit(&mut self.line, k, with).unwrap_or(false),
        };
        if changed { self.typed() } else { self.draw() }
    }
}

#[cfg(test)]
mod tests;
