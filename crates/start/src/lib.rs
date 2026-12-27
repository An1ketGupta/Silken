//! Our own Start: pinned apps, recent files, every app by name, and the ways to leave the PC.
//! Typing hands over to the launcher.
#![forbid(unsafe_code)]
mod panel;

use panel::{Facts, Panel, Pictures, spot_of};
pub use panel::Place;
use platform::finder::Finder;
use platform::gfx::Gfx;
use platform::system::{self, Power, power};
use platform::window::timer;
use platform::worker::{Job, Worker};
use platform::{Event, Key, Result, WinId, With, apps, clipboard};
use shell_core::apps::{App, Handle, pin_at};
use shell_core::options::{self, Offer, Options};
use shell_core::overview::Way;
use shell_core::pointer::Pointer;
use shell_core::search::Open;
use shell_core::settings::Settings;
use shell_core::start::{FILES, File, List, PHONE, Shape, Spot, usual};
use shell_core::winkey::Left;
use std::rc::Rc;
use ui::menu::From;
use ui::options::offers;
use ui::{Menu, Outcome, Row, Theme};

const TIMER_GONE: usize = 70;
/// How long an app list counts as fresh, in milliseconds.
const FRESH: u64 = 60_000;
/// How far one notch of the wheel goes, at 100% scaling.
const NOTCH: f32 = 114.;

pub enum Request {
    /// Store these. They changed.
    Pins(Vec<App>),
    /// Search for this, or show the empty launcher.
    Search(String),
    /// The user opened this.
    Opened(Open),
    /// The panel came or went.
    Shown(bool),
}

#[derive(Clone)]
enum Act { Launch(App), Take(App, Offer), OpenFile(String), ShowFile(String), Pin(App), Unpin(App), Shift(App, isize), First(App), Dock(App), Uninstall, Account, Ask(Power), Do(Power), Nothing }

/// The menu of an app waits for Windows to say what the app offers.
struct Waiting { app: App, spot: Spot, at: Option<(i32, i32)>, keyboard: bool }

pub struct Start {
    g: Rc<Gfx>,
    worker: Worker,
    finder: Finder,
    control: WinId,
    theme: Theme,
    set: Settings,
    list: List,
    listed: Option<u64>,
    /// What the user pinned, or None while it is still our choice.
    chosen: Option<Vec<App>>,
    pins: Vec<App>,
    files: Vec<File>,
    person: String,
    pictures: Pictures,
    /// The app that gets the keyboard back.
    back: Handle,
    panel: Option<Panel>,
    /// Fading out.
    closing: Option<Panel>,
    menu: Option<Menu<Act>>,
    asked: Option<Waiting>,
    pointer: Pointer,
    /// When it last closed because something else came to the front, by the age of the program.
    left: Left,
    out: Vec<Request>,
}

impl Start {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: Rc<Gfx>, worker: Worker, finder: Finder, control: WinId, theme: Theme, set: Settings, all: &[App], chosen: Option<Vec<App>>) -> Self {
        finder.person();
        // The launcher asks for these too, if there is one.
        if !set.launcher.enabled || all.is_empty() { finder.apps() }
        let mut s = Self { g, worker, finder, control, theme, set, list: List::default(), listed: None, chosen, pins: vec![], files: vec![], person: String::new(), pictures: Pictures::new(), back: 0, panel: None, closing: None, menu: None, asked: None, pointer: Pointer::default(), left: Left::default(), out: vec![] };
        s.know(all);
        if s.set.start.files { s.finder.recent(FILES) }
        s.look_back();
        s
    }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }
    pub fn is_open(&self) -> bool { self.panel.is_some() }
    /// Whether it closed a moment ago because something else came to the front.
    pub fn just_left(&self) -> bool { self.left.just(system::age()) }
    /// Call with whether Windows' own Start or Search is in front, whenever that may have changed.
    pub fn theirs(&mut self, front: bool) { self.left.front(system::age(), front) }
    /// The app the user was in before.
    pub fn back(&self) -> Handle { self.back }

    pub fn update(&mut self, theme: Theme, set: Settings) -> Result<()> {
        self.close(false)?;
        if self.theme != theme || self.set.dock.tiles != set.dock.tiles { self.closing = None; self.pictures.clear() }
        if !set.start.files { self.files.clear() } else if !self.set.start.files { self.finder.recent(FILES) }
        (self.theme, self.set) = (theme, set);
        Ok(())
    }

    /// Takes note of the installed apps.
    fn know(&mut self, all: &[App]) {
        self.list = List::new(all);
        self.pins = self.chosen.clone().unwrap_or_else(|| usual(&self.list.apps));
    }
    fn look_back(&mut self) { if let Some((f, _)) = apps::front() { self.back = f } }
    fn phone(&self) -> Option<&App> { self.list.apps.iter().find(|a| a.key == PHONE) }

    /// Opens the panel, or closes it if it is open. Says whether it is open now and has the keyboard.
    pub fn toggle(&mut self, place: Place) -> Result<bool> {
        if self.panel.is_some() { self.close(true)?; return Ok(false) }
        self.look_back();
        (self.closing, self.pointer, self.left) = (None, Pointer::default(), Left::default());
        let shape = Shape { search: self.set.launcher.enabled, files: self.set.start.files, phone: self.phone().is_some() };
        self.panel = Some(Panel::new(&self.g, &self.theme, place, shape)?);
        self.fill()?;
        if place.keyboard { self.go(Some(Spot::Pin(0)))? }
        let p = self.panel.as_ref().unwrap();
        p.sheet.grow(&self.g, &self.theme, p.opener())?;
        if !p.show() { self.panel = None; return Ok(false) }
        self.out.push(Request::Shown(true));
        if self.listed.is_none_or(|t| system::age() > t + FRESH) { self.finder.apps() }
        if self.set.start.files { self.finder.recent(FILES) }
        Ok(true)
    }
    pub fn close(&mut self, give_back: bool) -> Result<()> {
        (self.menu, self.asked) = (None, None);
        let Some(p) = self.panel.take() else { return Ok(()) };
        self.out.push(Request::Shown(false));
        if give_back && self.back != 0 && !apps::minimized(self.back) { apps::focus(self.back) }
        if self.theme.animate {
            p.sheet.shrink(&self.g, &self.theme, p.opener())?;
            self.closing = Some(p);
            timer(self.control, TIMER_GONE, self.theme.time.close + 10);
        }
        Ok(())
    }

    /// Does something with the open panel and what it shows.
    fn with<T>(&mut self, f: impl FnOnce(&mut Panel, &Gfx, &Theme, &Facts, &Pictures) -> Result<T>) -> Result<Option<T>> {
        let Some(p) = &mut self.panel else { return Ok(None) };
        let facts = Facts { list: &self.list, pins: &self.pins, files: &self.files, person: &self.person, now: system::now() };
        f(p, &self.g, &self.theme, &facts, &self.pictures).map(Some)
    }
    fn fill(&mut self) -> Result<()> { self.with(|p, g, t, f, x| p.fill(g, t, f, x))?; self.ask(); Ok(()) }

    /// Asks for the pictures that are missing.
    fn ask(&mut self) {
        let Some(p) = &self.panel else { return };
        let [large, small] = p.sizes();
        for a in &self.pins { if self.pictures.insert_new(&a.key, large) { self.worker.send(Job::Dressed(a.clone(), large, self.theme.dress(self.set.dock.tiles))) } }
        for f in &self.files { let a = App::new("", None, Some(&f.path)); if self.pictures.insert_new(&a.key, small) { self.finder.picture(a, small) } }
        // Only what is in view, and some around it for scrolling. All of them would keep the launcher waiting for its own.
        let (from, seen) = (p.scroll[1], p.plan.apps[3]);
        for i in (0..self.list.apps.len()).filter(|i| (from - seen..from + 3. * seen).contains(&self.list.top(*i))) { let a = &self.list.apps[i]; if self.pictures.insert_new(&a.key, small) { self.finder.picture(a.clone(), small) } }
    }

    /// Moves the keyboard somewhere, and scrolls there.
    fn go(&mut self, to: Option<Spot>) -> Result<()> {
        self.with(|p, g, t, f, x| {
            let Some(to) = to.filter(|s| p.map(f).place(*s).is_some()).or_else(|| p.map(f).start()) else { return Ok(()) };
            p.bring(g, t, f, x, to)?;
            p.light(g, t, f, Some(to), true)
        })?;
        self.ask();
        Ok(())
    }
    fn light(&mut self, to: Option<Spot>, keyboard: bool) -> Result<()> { self.with(|p, g, t, f, _| if (p.lit, p.keyboard) == (to, keyboard) { Ok(()) } else { p.light(g, t, f, to, keyboard) })?; Ok(()) }

    fn press(&mut self, s: Spot, keyboard: bool) -> Result<()> {
        match s {
            Spot::Search => self.search(String::new()),
            Spot::Pin(i) => match self.pins.get(i).cloned() { Some(a) => self.act(Act::Launch(a)), None => Ok(()) },
            Spot::App(i) => match self.list.apps.get(i).cloned() { Some(a) => self.act(Act::Launch(a)), None => Ok(()) },
            Spot::File(i) => match self.files.get(i).cloned() { Some(f) => self.act(Act::OpenFile(f.path)), None => Ok(()) },
            Spot::Phone => match self.phone().cloned() { Some(a) => self.act(Act::Launch(a)), None => Ok(()) },
            Spot::Settings => { self.worker.send(Job::Open("ms-settings:".into())); self.close(false) }
            Spot::Person => self.open_menu("Your account", s, None, vec![Row::new("Account settings", Act::Account), Row::Line, Row::new("Lock", Act::Do(Power::Lock)), Row::new("Sign out...", Act::Ask(Power::SignOut))], keyboard),
            Spot::Power => self.open_menu("Power", s, None, vec![
                Row::new("Lock", Act::Do(Power::Lock)), Row::new("Sleep", Act::Do(Power::Sleep)), Row::Line,
                Row::new("Sign out...", Act::Ask(Power::SignOut)), Row::new("Restart...", Act::Ask(Power::Restart)), Row::new("Shut down...", Act::Ask(Power::ShutDown)),
            ], keyboard),
        }
    }
    fn search(&mut self, text: String) -> Result<()> { self.close(false)?; self.out.push(Request::Search(text)); Ok(()) }

    fn context(&mut self, s: Spot, at: Option<(i32, i32)>, keyboard: bool) -> Result<()> {
        let app = match s { Spot::Pin(i) => self.pins.get(i), Spot::App(i) => self.list.apps.get(i), _ => None }.cloned();
        if let Some(app) = app {
            self.finder.options(app.clone(), if self.set.start.files { options::RECENT } else { 0 });
            self.asked = Some(Waiting { app, spot: s, at, keyboard });
            return Ok(());
        }
        let Spot::File(i) = s else { return Ok(()) };
        let Some(f) = self.files.get(i).cloned() else { return Ok(()) };
        self.open_menu(&f.name, s, at, vec![Row::new("Open", Act::OpenFile(f.path.clone())), Row::new("Show in its folder", Act::ShowFile(f.path))], keyboard)
    }
    /// Windows said what an app offers.
    fn offered(&mut self, o: &Options) -> Result<()> {
        let Some(Waiting { app: a, spot: s, at, keyboard }) = self.asked.take_if(|x| x.app.key == o.key) else { return Ok(()) };
        // The pointer may have moved on.
        self.light(Some(s), keyboard)?;
        let mut rows = vec![Row::new("Open", Act::Launch(a.clone()))];
        rows.extend(offers(&a, o, |x| Act::Take(a.clone(), x)));
        rows.push(Row::Line);
        match self.pins.iter().position(|p| p.key == a.key) {
            Some(n) => {
                rows.push(Row::new("Unpin from Start", Act::Unpin(a.clone())));
                if matches!(s, Spot::Pin(_)) {
                    if n > 0 { rows.extend([Row::new("Move to front", Act::First(a.clone())), Row::new("Move left", Act::Shift(a.clone(), -1))]) }
                    if n + 1 < self.pins.len() { rows.push(Row::new("Move right", Act::Shift(a.clone(), 1))) }
                }
            }
            None => rows.push(Row::new("Pin to Start", Act::Pin(a.clone()))),
        }
        if self.set.dock.enabled { rows.push(Row::new("Pin to dock", Act::Dock(a.clone()))) }
        rows.extend([Row::Line, Row::new("Uninstall or change...", Act::Uninstall)]);
        self.open_menu(&a.name, s, at, rows, keyboard)
    }

    fn open_menu(&mut self, title: &str, s: Spot, at: Option<(i32, i32)>, rows: Vec<Row<Act>>, keyboard: bool) -> Result<()> {
        self.asked = None;
        let (g, t) = (self.g.clone(), self.theme.clone());
        self.menu = self.with(|p, _, _, f, _| {
            let [x, y, w, h] = p.map(f).place(s).unwrap_or_default();
            let low = matches!(s, Spot::Person | Spot::Power);
            let (at, from) = match at { Some(a) => (a, From::Below), None => (p.on_screen(if low { (x + w / 2., y - 4.) } else { (x + w / 2., y + h * 0.7) }), if low { From::Above } else { From::Below }) };
            Menu::open(&g, &t, p.scale(), title, at, from, p.place.monitor.free, rows, keyboard)
        })?;
        Ok(())
    }

    fn act(&mut self, a: Act) -> Result<()> {
        match a {
            Act::Launch(app) => { self.out.push(Request::Opened(Open::App(app.clone()))); self.worker.send(Job::Launch(app)); self.close(false) }
            Act::Take(app, o) => {
                if o.starts() { self.out.push(Request::Opened(Open::App(app))) }
                self.resume()?;
                let asks = o.asks();
                self.finder.take_up(self.panel.as_ref().map_or(0, |p| p.id()), o);
                // Windows asks in front of this window. It closes with the answer.
                if asks { Ok(()) } else { self.close(false) }
            }
            Act::OpenFile(path) => { self.out.push(Request::Opened(Open::File { path: path.clone(), folder: false })); self.worker.send(Job::Open(path)); self.close(false) }
            Act::ShowFile(path) => { self.finder.show(&path); self.close(false) }
            Act::Uninstall => { self.worker.send(Job::Open("ms-settings:appsfeatures".into())); self.close(false) }
            Act::Account => { self.worker.send(Job::Open("ms-settings:yourinfo".into())); self.close(false) }
            Act::Dock(app) => { self.worker.send(Job::PinToDock(app)); self.resume() }
            Act::Pin(app) => { let n = self.pins.len(); self.pin(app, n) }
            Act::First(app) => self.pin(app, 0),
            Act::Shift(app, by) => { let n = self.pins.iter().position(|p| p.key == app.key).unwrap_or(0); self.pin(app, n.saturating_add_signed(by)) }
            Act::Unpin(app) => { self.pins.retain(|p| p.key != app.key); self.pinned() }
            Act::Ask(p) => {
                let (now, title) = match p { Power::SignOut => ("Sign out now", "Sign out?"), Power::Restart => ("Restart now", "Restart this PC?"), _ => ("Shut down now", "Shut down this PC?") };
                // "Cancel" comes first, so pressing Enter twice can't do it.
                self.open_menu(title, Spot::Power, None, vec![Row::new("Cancel", Act::Nothing), Row::new(now, Act::Do(p))], true)
            }
            Act::Do(p) => { self.close(true)?; power(p) }
            Act::Nothing => self.resume(),
        }
    }
    fn pin(&mut self, app: App, at: usize) -> Result<()> { pin_at(&mut self.pins, app, at); self.pinned() }
    /// Pins an app that was chosen elsewhere. The pins to store, if they changed.
    pub fn add(&mut self, app: App) -> Result<Option<Vec<App>>> {
        if self.pins.iter().any(|p| p.key == app.key) { return Ok(None) }
        self.pins.push(app);
        self.chosen = Some(self.pins.clone());
        self.fill()?;
        Ok(self.chosen.clone())
    }
    fn pinned(&mut self) -> Result<()> {
        self.chosen = Some(self.pins.clone());
        self.out.push(Request::Pins(self.pins.clone()));
        self.fill()?;
        self.resume()
    }
    /// After a menu, the keyboard belongs to the panel again.
    fn resume(&mut self) -> Result<()> { if let Some(p) = &self.panel { p.activate() } Ok(()) }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        if let Some(m) = &mut self.menu {
            let to_menu = match e { Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::Key { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } => *win == m.id(), _ => false };
            if to_menu {
                match m.handle(&self.g, e)? {
                    Outcome::Open => return Ok(()),
                    Outcome::Closed => {
                        self.menu = None;
                        if !matches!(e, Event::Deactivated { .. }) { return self.resume() }
                        // The user clicked on the panel, or somewhere else.
                        return if self.panel.as_ref().is_some_and(|p| p.id() == apps::foreground()) { Ok(()) } else { self.leave() };
                    }
                    Outcome::Picked(a) => { self.menu = None; return self.act(a) }
                }
            }
        }
        match e {
            Event::Options(o) => return self.offered(o),
            Event::Elevated(true) if self.panel.is_some() => return self.close(false),
            Event::Timer(TIMER_GONE) => { self.closing = None; return Ok(()) }
            Event::Foreground if self.panel.is_none() => { self.look_back(); return Ok(()) }
            Event::Apps(all) => {
                self.listed = Some(system::age());
                let was = (self.list.clone(), self.pins.clone());
                self.know(all);
                return if was != (self.list.clone(), self.pins.clone()) { self.fill() } else { Ok(()) };
            }
            Event::Recent(files) => { if self.set.start.files && *files != self.files { self.files = files.clone(); return self.fill() } return Ok(()) }
            Event::Person(name) => { self.person = name.clone(); return self.fill() }
            Event::Icon { app, size, pixels, dressed: Some(how) } if *how == self.theme.dress(self.set.dock.tiles) => return self.picture(&app.key, *size, pixels),
            Event::Picture { key, size, pixels } => return self.picture(key, *size, pixels),
            _ => {}
        }
        // Letters typed while the launcher was coming up still belong to the search.
        if let (None, Some(p), Event::Typed { win, text }) = (&self.panel, &self.closing, e) && p.id() == *win && self.set.launcher.enabled { self.out.push(Request::Search(text.clone())); return Ok(()) }
        let Some(p) = &mut self.panel else { return Ok(()) };
        let me = p.id();
        match *e {
            Event::Typed { win, ref text } if win == me => {
                if text == " " && p.keyboard && let Some(s) = p.lit { return self.press(s, true) }
                if text.trim().is_empty() { return Ok(()) }
                if self.set.launcher.enabled { return self.search(text.clone()) }
                // Without the launcher, a letter goes to the first app that starts with it.
                let to = self.list.starts(text);
                if to.is_some() { self.go(to.map(Spot::App)) } else { Ok(()) }
            }
            Event::Key { win, key, with } if win == me => self.key(key, with),
            Event::Move { win, x, y } if win == me => {
                p.pointer = p.inside(x, y);
                // The pointer may rest where the panel appears. Only real movement chooses.
                if self.pointer.moved(x, y) { self.hover() } else { Ok(()) }
            }
            Event::Leave { win } if win == me => { p.pressed = None; if p.keyboard { Ok(()) } else { self.light(None, false) } }
            Event::Down { win, x, y } if win == me => {
                p.pointer = p.inside(x, y);
                self.with(|p, g, t, f, _| { let at = p.map(f).at(p.pointer.0, p.pointer.1); p.pressed = at; p.light(g, t, f, at, false) })?;
                Ok(())
            }
            Event::Up { win, x, y } if win == me => {
                if p.outside(x, y) && p.pressed.is_none() { return self.close(true) }
                p.pointer = p.inside(x, y);
                let was = p.pressed.take();
                let at = self.with(|p, g, t, f, _| { let at = p.map(f).at(p.pointer.0, p.pointer.1); p.light(g, t, f, at, false)?; Ok(at) })?.flatten();
                match at { Some(s) if was == at => self.press(s, false), _ => Ok(()) }
            }
            Event::RightUp { win, x, y } if win == me => {
                p.pointer = p.inside(x, y);
                let point = p.on_screen(p.pointer);
                self.hover()?;
                match self.panel.as_ref().and_then(|p| p.lit) { Some(s) => self.context(s, Some(point), false), None => Ok(()) }
            }
            Event::Wheel { win, by } if win == me => {
                // Over the pins it scrolls those, if there are more, and anywhere else the app list.
                let on_pins = p.pointer.0 < p.plan.apps[0];
                self.with(|p, g, t, f, x| { let moved = on_pins && p.scroll_by(g, t, f, x, 0, -by * NOTCH)?; if moved || on_pins { Ok(moved) } else { p.scroll_by(g, t, f, x, 1, -by * NOTCH) } })?;
                self.ask();
                self.hover()
            }
            Event::Deactivated { win } if win == me => if self.menu.is_some() { Ok(()) } else { self.leave() },
            Event::Close { win } if win == me => self.close(true),
            Event::Access { win, id, focus } if win == me => match spot_of(id) { Some(s) if focus => self.go(Some(s)), Some(s) => self.press(s, true), None => Ok(()) },
            _ => Ok(()),
        }
    }
    /// Something else came to the front.
    /// Closes because something else came to the front, and remembers when.
    pub fn leave(&mut self) -> Result<()> { self.left = Left::at(system::age()); self.close(false) }
    /// Highlights what is under the pointer.
    fn hover(&mut self) -> Result<()> {
        let at = self.with(|p, _, _, f, _| Ok(p.map(f).at(p.pointer.0, p.pointer.1)))?.flatten();
        self.light(at, false)
    }
    fn picture(&mut self, key: &str, size: u32, pixels: &[u8]) -> Result<()> {
        let at = (key.to_string(), size);
        if !self.pictures.contains_key(&at) { return Ok(()) }
        self.pictures.insert(at, Some(self.g.image(size, pixels)?));
        self.with(|p, g, t, f, x| p.pictured(g, t, f, x, key))?;
        Ok(())
    }

    fn key(&mut self, k: Key, with: With) -> Result<()> {
        let lit = self.panel.as_ref().and_then(|p| p.lit);
        let way = match k { Key::Left => Way::Left, Key::Right => Way::Right, Key::Up => Way::Up, Key::Down => Way::Down, _ => {
            return match k {
                Key::Tab => { let to = self.with(|p, _, _, f, _| Ok(p.map(f).tab(lit, with.shift)))?.flatten(); self.go(to) }
                Key::Home | Key::End => { let to = self.with(|p, _, _, f, _| Ok(p.map(f).end(lit, k == Key::End)))?.flatten(); if to.is_some() { self.go(to) } else { Ok(()) } }
                Key::Enter => match lit { Some(s) => self.press(s, true), None => Ok(()) },
                Key::Menu => match lit { Some(s) => self.context(s, None, true), None => Ok(()) },
                Key::Escape => self.close(true),
                Key::Paste if self.set.launcher.enabled => match clipboard::paste() { Some(s) => self.search(s), None => Ok(()) },
                _ => Ok(()),
            }
        } };
        match self.with(|p, _, _, f, _| Ok(p.map(f).arrow(lit, way)))?.flatten() { Some(to) => self.go(Some(to)), None => Ok(()) }
    }
}

trait Asked { fn insert_new(&mut self, key: &str, size: u32) -> bool; }
impl Asked for Pictures {
    /// Whether this one hasn't been asked for before.
    fn insert_new(&mut self, key: &str, size: u32) -> bool { let at = (key.to_string(), size); if self.contains_key(&at) { return false } self.insert(at, None); true }
}

#[cfg(test)]
mod tests;
