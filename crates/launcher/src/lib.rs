//! The launcher: one search line that grows when there is something to show.
#![forbid(unsafe_code)]
mod panel;

use panel::Panel;
use platform::finder::Finder;
use platform::gfx::Gfx;
use platform::shell::{Monitor, here};
use platform::worker::{Job, Worker};
use platform::window::timer;
use platform::{Event, Key, Result, Value, WinId, With, apps, clipboard, system};
use shell_core::apps::{App, Handle};
use shell_core::edit::Line;
use shell_core::pointer::Pointer;
use shell_core::search::{Found, History, Hit, Open, encode, instant, with_files};
use shell_core::settings::Settings;
use shell_core::winkey::Left;
use std::rc::Rc;
use ui::Theme;
use ui::text::edit;

pub const HOTKEY: i32 = 3;
const TIMER_FIT: usize = 60;
/// How long an app list counts as fresh, in milliseconds.
const FRESH: u64 = 60_000;
const FILES: usize = 4;
/// Things opened lately, shown before anything is typed.
const RECENT: usize = 7;

pub enum Request {
    /// Store these. They changed.
    Apps(Vec<App>),
    History(History),
}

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
    left: Left,
    out: Vec<Request>,
}

impl Launcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: Rc<Gfx>, worker: Worker, finder: Finder, control: WinId, theme: Theme, set: Settings, screens: &[Monitor], apps: Vec<App>, history: History) -> Result<Self> {
        let mut l = Self {
            g, worker, control, finder, theme, set, screens: screens.to_vec(), apps, listed: None, history, panel: None, open: false, back: 0, line: Line::default(), hits: vec![], files: vec![],
            waiting: false, eager: false, chosen: None, moved: false, pointer: Pointer::default(), dragging: false, left: Left::default(), out: vec![],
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

    /// Opens on the screen the user is working on, or closes if it is already open.
    pub fn toggle(&mut self) -> Result<()> {
        if self.open { return self.close(true) }
        let (x, y) = here();
        let m = self.screens.iter().find(|m| m.rect.contains(x, y)).or(self.screens.first()).copied();
        self.prepare(m)?;
        self.look_back();
        (self.open, self.pointer, self.dragging, self.left) = (true, Pointer::default(), false, Left::default());
        self.typed()?;
        if let Some(p) = &mut self.panel { p.show(&self.g, &self.theme)? }
        if self.recent() { self.finder.missing(self.history.files()) }
        self.refresh_apps();
        Ok(())
    }
    /// Whether it lists what was opened lately.
    fn recent(&self) -> bool { self.set.launcher.recent && self.line.text().trim().is_empty() }
    /// Remembers the app in front. Our own menus don't count, and between two windows there may be none.
    fn look_back(&mut self) { if let Some((f, _)) = apps::front() { self.back = f } }
    fn close(&mut self, give_back: bool) -> Result<()> {
        if !std::mem::take(&mut self.open) { return Ok(()) }
        if let Some(p) = &mut self.panel { p.hide()? }
        self.line.clear();
        (self.hits, self.files) = (vec![], vec![]);
        if give_back && self.back != 0 { apps::focus(self.back) }
        Ok(())
    }

    /// Call when the text changed.
    fn typed(&mut self) -> Result<()> {
        let q = self.line.text().trim().to_string();
        (self.moved, self.eager) = (false, false);
        self.waiting = self.set.launcher.files && q.chars().filter(|c| c.is_alphanumeric()).count() > 1;
        if self.waiting { self.finder.files(&q) } else { self.files.clear() }
        self.list(&q);
        self.choose_first();
        self.draw()
    }
    fn choose_first(&mut self) {
        // What was opened lately is an offer. Enter alone shouldn't open any of it.
        if self.recent() { self.chosen = None; return }
        let only_web = self.hits.first().is_some_and(|h| matches!(h.open, Open::Web(_)));
        self.chosen = (!self.hits.is_empty() && !(only_web && self.waiting)).then_some(0);
    }
    fn list(&mut self, q: &str) {
        if self.recent() {
            let id = self.chosen.filter(|_| self.moved).and_then(|i| self.hits.get(i)).map(Hit::id);
            self.hits = self.history.recent(&self.apps, system::now(), RECENT);
            while self.panel.as_ref().is_some_and(|p| !p.fits(&self.hits, true)) && self.hits.pop().is_some() {}
            self.chosen = id.and_then(|id| self.hits.iter().position(|h| h.id() == id));
            return;
        }
        let day = system::days() as u32;
        let chosen = self.chosen.filter(|_| self.moved).and_then(|i| self.hits.get(i)).map(Hit::id);
        let base = instant(q, &self.apps, &self.history, day);
        // Files take the room that is left, so the panel always fits the screen.
        let fits = |n: &usize| self.panel.as_ref().is_some_and(|p| p.fits(&with_files(q, base.clone(), &self.files, &self.history, day, chosen.as_deref(), *n), false));
        let most = (0..=FILES).rev().find(fits).unwrap_or(0);
        self.hits = with_files(q, base, &self.files, &self.history, day, chosen.as_deref(), most);
        if let Some(id) = chosen { self.chosen = self.hits.iter().position(|h| h.id() == id) }
    }
    fn draw(&mut self) -> Result<()> {
        let recent = self.recent();
        let Some(p) = &mut self.panel else { return Ok(()) };
        if p.draw(&self.g, &self.theme, &self.line, &self.hits, recent, self.chosen, self.moved)? { timer(self.control, TIMER_FIT, self.theme.time.open + 20) }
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
        if matches!(h.open, Open::App(_) | Open::Page(_) | Open::File { .. }) { self.opened(&h.open) }
        let back = matches!(h.open, Open::Copy(_));
        match h.open {
            Open::Copy(s) => { clipboard::copy(&s); }
            Open::App(a) => self.worker.send(Job::Launch(a)),
            Open::Page(p) => self.worker.send(Job::Open(p.into())),
            Open::File { path, .. } if folder => self.finder.show(&path),
            Open::File { path, .. } => self.worker.send(Job::Open(path)),
            Open::Web(q) => self.worker.send(Job::Open(format!("{}{}", self.set.launcher.engine.address(), encode(&q)))),
        }
        self.close(back)
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        match e {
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
            Event::Found { query, files } if self.open => {
                let q = self.line.text().trim().to_string();
                if *query != q { return Ok(()) }
                (self.files, self.waiting) = (files.clone(), false);
                self.list(&q);
                if self.chosen.is_none() { self.choose_first() }
                // The early Enter was for an app or a file. A web search has to be picked.
                let web = self.chosen.and_then(|i| self.hits.get(i)).is_none_or(|h| matches!(h.open, Open::Web(_)));
                if std::mem::take(&mut self.eager) && !web { return self.enter(false) }
                return self.draw();
            }
            _ => {}
        }
        let Some(p) = self.panel.as_ref().filter(|_| self.open) else { return Ok(()) };
        let me = p.id();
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
                let row = p.row(x, y);
                if row.is_some() { self.chosen = row; self.enter(false) } else if p.outside(x, y) { self.close(true) } else { Ok(()) }
            }
            Event::Deactivated { win } if win == me => self.leave(),
            Event::Close { win } if win == me => self.close(true),
            Event::Access { win, id, focus } if win == me => {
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
            Key::Enter => return self.enter(with.ctrl),
            Key::Escape if self.line.is_empty() => return self.close(true),
            Key::Escape => { self.line.clear(); true }
            _ => edit(&mut self.line, k, with).unwrap_or(false),
        };
        if changed { self.typed() } else { self.draw() }
    }
}
