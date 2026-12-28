//! The dock: pinned and running apps on one screen edge.
//!
//! Two windows share the work. The *picture* window shows everything and ignores
//! input. The *input* window is invisible, covers only the dock (plus the enlarged
//! icon under the pointer), and reaches the screen edge so a hidden Windows taskbar
//! can't slide over the dock.
#![forbid(unsafe_code)]
mod peek;
mod visuals;

use platform::access::{Access, Control, Role};
use platform::files::Drops;
use platform::gfx::Gfx;
use platform::shell::{AppBar, Monitor, Moves, Slides, taskbar};
use platform::window::{Kind, Surface, cancel_timer, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Key, Rect, Result, WinId, With, apps, background};
use shell_core::apps::{App, Background, Click, Handle, Item, Window, click, items, pin_at};
use shell_core::attention::Waiting;
use shell_core::layout::{Metrics, Rest, Slot, fit_icon, hit, insertion, lift, rest};
use shell_core::pixels::{Dress, dress};
use shell_core::settings::{Edge, Hide, Mode, Settings};
use peek::Peek;
use std::{collections::HashMap, rc::Rc, time::{Duration, Instant}};
use ui::menu::{From, PICTURE, Picture};
use ui::{Menu, Outcome, Row, Theme};
use visuals::{GROWN, Mark, Visuals};

pub const TIMER_HIDE: usize = 10;
pub const TIMER_PEEK: usize = 11;
pub const TIMER_COVER: usize = 12;
pub const HOTKEY: i32 = 1;
const MARGIN: f32 = 8.;
/// How long a hidden dock shows itself when an app wants attention, in milliseconds.
const GLANCE: u32 = 4000;
/// Room to go up for a hidden taskbar that slides in. Those of Windows 11 are 48 high.
const CLIMB: f32 = 72.;

/// What the dock asks the app to do.
pub enum Request { Settings(Settings), Pins(Vec<App>), OpenSettings, OpenOverview, /** The Start button was used, with the keyboard or not. */ Start(bool), ShowTaskbar, Exit }

/// Stand for the Start button and the one for background apps in `of_slot`, where the others are numbers of items.
const START: usize = usize::MAX;
const BACKGROUND: usize = usize::MAX - 1;
/// What the Start button's menu leads to besides our own settings.
const TOOLS: [(&str, &str); 7] = [
    ("File Explorer", "explorer.exe"), ("Task Manager", "taskmgr.exe"), ("Windows settings", "ms-settings:"), ("Installed apps", "ms-settings:appsfeatures"),
    ("Device Manager", "devmgmt.msc"), ("Disk Management", "diskmgmt.msc"), ("About this PC", "ms-settings:about"),
];

#[derive(Clone)]
enum Act {
    Focus(Handle),
    Launch(App),
    Pin(App),
    Unpin(App),
    /// Swaps a pinned app with a neighbour.
    Shift(App, isize),
    OpenSettings,
    OpenOverview,
    Open(&'static str),
    ShowTaskbar,
    Close(Vec<Handle>),
    /// Opens the menu of an app in the list of background apps.
    Behind(Background),
    Quit(App),
    /// Asks before ending an app that didn't quit.
    AskForce(App),
    Force(App),
    Nothing,
    Edge(Edge),
    Magnify,
    Hide(Hide),
    Previews,
    Resize(f32),
    Mode(Mode),
    Taskbar,
    BackgroundButton,
    TopBar,
    Exit,
}

struct Press { index: usize, at: f32, dragging: bool }

pub struct Dock {
    g: Rc<Gfx>,
    worker: Worker,
    control: WinId,
    theme: Theme,
    set: Settings,
    monitor: Monitor,
    pins: Vec<App>,
    windows: Vec<Window>,
    items: Vec<Item>,
    bin: App,
    start: App,
    behind: App,
    /// The Windows taskbar is hidden, and the user wants a button for the apps that have an icon there.
    offers_background: bool,
    /// The apps with an icon on the taskbar, when last looked. Looked at whenever the dock is used.
    background: Vec<Background>,
    look: Look,
    /// The slot whose click waits for the list, whether it came from the keyboard, and when.
    awaited: Option<(usize, bool, Instant)>,
    /// Their small icons, for the size in use.
    small: HashMap<String, Picture>,
    /// Apps that were told to quit and didn't, by key, and whether the user hasn't seen that yet.
    stayed: Vec<String>,
    unseen: bool,
    /// The Start panel is open.
    started: bool,
    // These two must go before the window they belong to.
    bar: AppBar,
    drops: Drops,
    input: Surface,
    access: Access,
    v: Visuals,
    m: Metrics,
    slots: Vec<Slot>,
    /// For each slot, the item it shows. None for separators; `items.len()` is the bin, and [`START`] and [`BACKGROUND`] are the buttons.
    of_slot: Vec<Option<usize>>,
    rest: Rest,
    /// Last window in front that isn't ours.
    front: Handle,
    /// Windows that flashed and haven't been looked at since.
    waiting: Waiting,
    hover: Option<usize>,
    press: Option<Press>,
    focus: Option<usize>,
    menu: Option<Menu<Act>>,
    /// Where along the dock the menu is, and whether going back from it leads to the list of background apps.
    menu_at: f32,
    inner: bool,
    peek: Option<Peek>,
    /// The pointer is on the previews.
    on_peek: bool,
    /// Files are being dragged over the dock.
    files: bool,
    fullscreen: bool,
    /// Tells when windows move, for a dock that hides only under one.
    moves: Option<Moves>,
    covered: bool,
    tucked: bool,
    /// Tells when a hidden taskbar slides in, for a dock at the bottom.
    slides: Option<Slides>,
    /// How much of the taskbar was on the screen, and how far the dock went up for it.
    bar_seen: i32,
    up: i32,
    out: Vec<Request>,
}

/// Whether the list of background apps was brought up to date since the dock came into use.
#[derive(Clone, Copy, PartialEq)]
enum Look { Old, Asked, Done }

impl Dock {
    pub fn new(g: Rc<Gfx>, worker: Worker, control: WinId, theme: Theme, set: Settings, monitor: Monitor, pins: Vec<App>) -> Result<Self> {
        let input = Surface::new(Kind::Input, "Dock")?;
        let access = Access::new(&input);
        let (bar, drops) = (AppBar::new(&input), Drops::new(&input)?);
        let v = Visuals::new(&g, &theme, monitor.scale)?;
        let m = Metrics::new(set.dock.size, GROWN, monitor.scale);
        let mut d = Self {
            g, worker, control, theme, set, monitor, pins, windows: vec![], items: vec![], bin: apps::recycle_bin(), start: App::new("Start", Some("shell-layer:start"), None), behind: App::new("Background apps", Some("shell-layer:background"), None), offers_background: false, background: vec![], look: Look::Old, awaited: None, small: HashMap::new(), stayed: vec![], unseen: false, started: false, drops, input, access, bar, v, m,
            slots: vec![], of_slot: vec![], rest: Rest::default(), front: apps::front().map_or(0, |f| f.0), waiting: Waiting::default(), hover: None, press: None, focus: None, menu: None, menu_at: 0., inner: false, peek: None, on_peek: false, files: false,
            fullscreen: false, moves: None, covered: false, tucked: false, slides: None, bar_seen: 0, up: 0, out: vec![],
        };
        d.reset()?;
        Ok(d)
    }

    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }

    /// Rebuilds everything after a theme, settings or display change that affects the dock.
    pub fn update(&mut self, theme: Theme, set: Settings, monitor: Monitor) -> Result<()> {
        if self.theme == theme && self.set.dock == set.dock && (self.set.start.enabled, self.set.hide_taskbar) == (set.start.enabled, set.hide_taskbar) && self.monitor.same(&monitor) { self.set = set; return Ok(()) }
        (self.menu, self.awaited, self.look) = (None, None, Look::Old);
        self.small.clear();
        self.close_peek();
        (self.theme, self.set, self.monitor) = (theme, set, monitor);
        self.v = Visuals::new(&self.g, &self.theme, monitor.scale)?;
        (self.hover, self.press, self.focus) = (None, None, None);
        self.reset()
    }

    fn reset(&mut self) -> Result<()> {
        self.items = items(&self.pins, &self.windows, &self.items);
        // Elsewhere than at the bottom, Windows can't hide it.
        self.offers_background = self.set.hide_taskbar && self.set.dock.background && taskbar::at_bottom();
        self.arrange(false)?;
        self.moves = (self.set.dock.hide == Hide::Covered).then(Moves::new);
        self.covered = false;
        self.look_for_cover();
        self.tucked = self.hides();
        self.watch_taskbar();
        (self.bar_seen, self.up) = (0, 0);
        self.look_at_taskbar();
        self.place();
        self.v.tuck(&self.g, &self.theme, self.tucked, self.up, 0, false)?;
        self.region();
        self.refresh_fullscreen();
        self.show();
        Ok(())
    }

    /// Call after building, once on screen. Windows may drop our reserved space when
    /// Explorer restarts, so this can be repeated.
    pub fn reserve(&mut self) {
        self.watch_taskbar();
        // Registering also tells us about fullscreen apps, so auto-hide docks do it too.
        if self.set.dock.hide != Hide::Never { self.bar.listen() } else {
            let size = self.m.thickness() + 2. * MARGIN * self.monitor.scale;
            self.bar.reserve(Some(self.set.dock.edge), self.monitor.free, size as i32);
        }
        self.place();
    }

    /// Whether the dock should be away when nobody uses it.
    fn hides(&self) -> bool { match self.set.dock.hide { Hide::Never => false, Hide::Covered => self.covered, Hide::Always => true } }
    /// Finds out soon whether a window is where the dock would be.
    fn look_for_cover(&self) { if self.moves.is_some() { timer(self.control, TIMER_COVER, 120) } }

    /// Explorer may be another one than before.
    fn watch_taskbar(&mut self) { self.slides = if self.vertical() { None } else { Slides::new() } }
    /// Decides how far up the dock belongs, and tells whether that changed. A taskbar that is always there isn't in
    /// `free`, so it never counts.
    fn look_at_taskbar(&mut self) -> bool {
        let most = (CLIMB * self.monitor.scale) as i32;
        let (now, high) = if self.slides.is_some() { taskbar::at(self.monitor.free).unwrap_or_default() } else { (0, 0) };
        let up = lift(self.bar_seen, now, high, self.up).min(most);
        self.bar_seen = now;
        std::mem::replace(&mut self.up, up) != up
    }
    /// Where the dock is now, above its usual place. A hidden one waits at the edge of the screen.
    fn raised(&self) -> i32 { if self.tucked { 0 } else { self.up } }
    /// Makes way for a hidden taskbar that slides in, and goes back after it.
    fn follow_taskbar(&mut self) -> Result<()> {
        // An open menu takes the focus, so the taskbar leaves. The dock stays with its menu until that closes.
        if self.menu.is_some() || !self.look_at_taskbar() { return Ok(()) }
        // The previews would stay behind.
        self.close_peek();
        self.place();
        // Windows takes twice as long to hide its taskbar as to show it. Any faster, and the dock would land on it.
        let time = self.theme.time.travel * if self.up == 0 { 2 } else { 1 };
        self.v.tuck(&self.g, &self.theme, self.tucked, self.up, time, true)?;
        Ok(())
    }

    fn vertical(&self) -> bool { self.set.dock.edge != Edge::Bottom }
    fn axis(&self) -> f32 { (if self.vertical() { self.monitor.free.height() } else { self.monitor.free.width() }) as f32 }
    /// Where the resting dock starts along its axis, measured from the monitor's edge.
    fn origin(&self) -> f32 { ((self.axis() - self.rest.length) / 2.).round() }
    /// Room beside the dock for enlarged icons.
    fn headroom(&self) -> f32 { self.m.icon * self.m.amp }

    /// Works out slots and positions, and moves the icons there.
    fn arrange(&mut self, animate: bool) -> Result<()> {
        let (mut slots, mut of) = (vec![], vec![]);
        if self.set.start.enabled {
            slots.push(Slot::Icon);
            of.push(Some(START));
            if !self.items.is_empty() { slots.push(Slot::Separator); of.push(None) }
        }
        for (i, it) in self.items.iter().enumerate() {
            if i > 0 && !it.pinned && self.items[i - 1].pinned { slots.push(Slot::Separator); of.push(None) }
            slots.push(Slot::Icon);
            of.push(Some(i));
        }
        if !slots.is_empty() { slots.push(Slot::Separator); of.push(None) }
        if self.offers_background { slots.push(Slot::Icon); of.push(Some(BACKGROUND)) }
        slots.push(Slot::Icon);
        of.push(Some(self.items.len()));

        let s = self.monitor.scale;
        let amp = if self.set.dock.magnify && self.theme.animate { GROWN } else { 0. };
        let icon = fit_icon(&slots, self.set.dock.size, 32., amp, s, self.axis() * 0.9);
        self.m = Metrics::new(icon, amp, s);
        self.rest = rest(&slots, &self.m);
        (self.slots, self.of_slot) = (slots, of);
        self.place();
        let apps: Vec<Option<App>> = self.of_slot.iter().map(|o| o.map(|i| self.app(i).clone())).collect();
        let missing = self.v.arrange(&self.g, &self.theme, &self.m, self.set.dock.edge, self.origin(), &self.rest, &apps, animate && self.theme.animate)?;
        let (how, big) = (self.theme.dress(self.set.dock.tiles), self.icon_px());
        for a in missing {
            let picture = if a.key == self.start.key { start_picture } else if a.key == self.behind.key { background_picture } else { self.worker.send(Job::Dressed(a, big, how)); continue };
            let px = dress(&picture(&self.g, self.theme.accent)?, SKETCH as usize, big as usize, &how);
            self.v.set_icon(&self.g, &a.key, big, &px)?;
        }
        self.marks()?;
        self.region();
        Ok(())
    }

    fn icon_px(&self) -> u32 { Visuals::picture_size(&self.m) }
    fn app(&self, i: usize) -> &App { match i { START => return &self.start, BACKGROUND => return &self.behind, _ => {} } self.items.get(i).map_or(&self.bin, |x| &x.app) }

    fn place(&self) {
        let (r, s) = (self.monitor.free, self.monitor.scale);
        let deep = self.m.thickness() + MARGIN * s + self.headroom();
        let label = if self.vertical() { 300. * s } else { 48. * s };
        // The picture has room to slide up in. Only the input window moves.
        let climb = if self.vertical() { 0. } else { CLIMB * s };
        let strip = |d: f32, from: i32, to: i32, up: i32| {
            let d = d.ceil() as i32;
            match self.set.dock.edge {
                Edge::Bottom => Rect::new(r.left + from, r.bottom - d - up, r.left + to, r.bottom - up),
                Edge::Left => Rect::new(r.left, r.top + from, r.left + d, r.top + to),
                Edge::Right => Rect::new(r.right - d, r.top + from, r.right, r.top + to),
            }
        };
        self.v.place(strip(deep + label + climb, 0, self.axis() as i32, 0));
        self.input.place(strip(deep, self.origin() as i32, (self.origin() + self.rest.length) as i32, self.raised()));
    }

    /// Beside the Start button, for its panel. None if there is no button.
    pub fn start_place(&self) -> Option<(Monitor, (i32, i32), From)> {
        let n = self.of_slot.iter().position(|o| *o == Some(START))?;
        let (at, from) = self.beside(self.rest.centers[n], 0.);
        Some((self.monitor, at, from))
    }
    /// Its upper side, for the companion to stand on: left, right and top. None while there is nothing at the bottom.
    pub fn top(&self) -> Option<[f32; 3]> {
        if self.set.dock.edge != Edge::Bottom || self.tucked || self.fullscreen { return None }
        let r = self.resting();
        Some([r.left as f32, r.right as f32, r.top as f32 - self.raised() as f32])
    }
    /// The Start panel opened or closed. The dock stays while it is open.
    pub fn started(&mut self, on: bool) -> Result<()> {
        self.started = on;
        self.marks()?;
        if !on { self.plan_to_tuck(); return Ok(()) }
        self.close_peek();
        self.tuck(false)
    }

    /// Comes in front of the taskbar again, if the pointer reached the dock's part of the bottom edge.
    pub fn touched(&self, (x, y): (i32, i32)) {
        let r = self.resting();
        if self.set.dock.edge == Edge::Bottom && (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y) { self.place() }
    }

    /// Where the dock is on the screen when it isn't hidden.
    fn resting(&self) -> Rect {
        let (r, far) = (self.monitor.free, (self.m.thickness() + MARGIN * self.monitor.scale) as i32);
        let (a, b) = (self.origin() as i32, (self.origin() + self.rest.length) as i32);
        match self.set.dock.edge {
            Edge::Bottom => Rect::new(r.left + a, r.bottom - far, r.left + b, r.bottom),
            Edge::Left => Rect::new(r.left, r.top + a, r.left + far, r.top + b),
            Edge::Right => Rect::new(r.right - far, r.top + a, r.right, r.top + b),
        }
    }

    /// Splits input-window coordinates into (along the dock, distance from the screen edge).
    fn split(&self, x: i32, y: i32) -> (f32, f32) {
        let deep = (self.m.thickness() + MARGIN * self.monitor.scale + self.headroom()).ceil();
        match self.set.dock.edge { Edge::Bottom => (x as f32, deep - y as f32), Edge::Left => (y as f32, x as f32), Edge::Right => (y as f32, deep - x as f32) }
    }
    /// The reverse, for a box in input-window coordinates.
    fn area(&self, a: f32, b: f32, near: f32, far: f32) -> Rect {
        let deep = (self.m.thickness() + MARGIN * self.monitor.scale + self.headroom()).ceil();
        let r = |l: f32, t: f32, r: f32, b: f32| Rect::new(l as i32, t as i32, r.ceil() as i32, b.ceil() as i32);
        match self.set.dock.edge { Edge::Bottom => r(a, deep - far, b, deep - near), Edge::Left => r(near, a, far, b), Edge::Right => r(deep - far, a, deep - near, b) }
    }

    fn region(&self) {
        let full = self.m.thickness() + MARGIN * self.monitor.scale;
        if self.tucked { return self.input.region(&[self.area(0., self.rest.length, 0., 2.)]) }
        let mut parts = vec![self.area(0., self.rest.length, 0., full)];
        if let Some(i) = self.hover {
            let half = (self.m.icon + self.m.gap) / 2.;
            parts.push(self.area(self.rest.centers[i] - half, self.rest.centers[i] + half, 0., full + self.headroom()));
        }
        self.input.region(&parts);
    }

    /// Updates running and active marks, and what screen readers see.
    fn marks(&mut self) -> Result<()> {
        let full = self.m.thickness() + MARGIN * self.monitor.scale;
        let half = self.m.icon / 2.;
        let mut controls = vec![];
        for (n, o) in self.of_slot.iter().enumerate() {
            let Some(i) = *o else { continue };
            let mark = self.items.get(i).map_or(Mark::None, |x| {
                if self.waiting.among(&x.windows).is_some() { Mark::Waiting } else if x.windows.contains(&self.front) { Mark::Active } else if x.windows.is_empty() { Mark::None } else { Mark::Running }
            });
            let mark = if i == START && self.started { Mark::Active } else if i == BACKGROUND && self.unseen { Mark::Waiting } else { mark };
            let app = self.app(i).clone();
            self.v.mark(&self.g, &self.theme, &app.key, mark)?;
            let state = match mark { _ if i == START => "", Mark::Waiting => ", wants attention", Mark::Active => ", active", Mark::Running => ", running", Mark::None => "" };
            let c = self.rest.centers[n];
            controls.push(Control::new(n as u64 + 1, format!("{}{state}", app.name), Role::Button, self.area(c - half, c + half, MARGIN * self.monitor.scale, full)));
        }
        self.access.set("Dock", Role::Toolbar, &controls, self.focus.map_or(0, |n| n as u64 + 1));
        Ok(())
    }

    fn show(&mut self) {
        let on = !self.fullscreen;
        if !on { self.close_peek() }
        self.v.show(on);
        self.input.show(on);
    }
    fn refresh_fullscreen(&mut self) -> bool {
        let now = apps::fullscreen_on(self.monitor.rect);
        std::mem::replace(&mut self.fullscreen, now) != now
    }

    fn set_hover(&mut self, n: Option<usize>) -> Result<()> {
        if n == self.hover { return Ok(()) }
        self.hover = n;
        self.region();
        let app = n.and_then(|n| self.of_slot[n]).map(|i| self.app(i).clone());
        let text = app.as_ref().map_or(String::new(), |a| if self.files { format!("Open with {}", a.name) } else { a.name.clone() });
        // Rest on an icon to open its previews; once open, they follow the pointer quickly.
        if self.set.dock.previews && !self.files && self.press.is_none() { timer(self.control, TIMER_PEEK, match (n, &self.peek) { (Some(_), None) => 450, (Some(_), _) => 120, _ => 300 }) }
        self.v.label(&self.g, &self.theme, app.as_ref().filter(|_| !self.files || self.takes_files()), &text)
    }
    /// Whether files dropped at the pointer would open.
    fn takes_files(&self) -> bool { self.hover.and_then(|n| self.of_slot[n]).is_some_and(|i| i < self.items.len()) }

    /// Follows windows that opened or closed while their previews are showing.
    fn recheck_peek(&mut self) {
        let open = |w: &Handle| self.windows.iter().any(|x| x.handle == *w);
        if self.peek.as_ref().is_some_and(|p| !p.windows.iter().all(open)) { self.close_peek() }
    }
    fn close_peek(&mut self) {
        cancel_timer(self.control, TIMER_PEEK);
        (self.peek, self.on_peek) = (None, false);
    }
    /// Shows the previews for the icon under the pointer, or removes them.
    fn peek(&mut self) -> Result<()> {
        if self.on_peek || self.menu.is_some() || self.press.is_some() { return Ok(()) }
        let Some((n, it)) = self.hover.and_then(|n| Some((n, self.items.get(self.of_slot[n]?)?))).filter(|(_, i)| !i.windows.is_empty()) else { self.close_peek(); return Ok(()) };
        if self.peek.as_ref().is_some_and(|p| p.windows.iter().all(|w| it.windows.contains(w)) && it.windows.iter().take(p.windows.len()).eq(&p.windows)) { return Ok(()) }
        let (at, from) = self.beside(self.rest.centers[n], self.headroom() + (peek::EDGE - 10.) * self.monitor.scale);
        self.peek = Some(Peek::open(&self.g, &self.theme, self.monitor.scale, &it.app.name, at, from, self.monitor.free, &it.windows, self.v.icon(&it.app.key))?);
        // The previews carry their own titles.
        self.v.label(&self.g, &self.theme, None, "")
    }

    fn tuck(&mut self, on: bool) -> Result<()> {
        if self.tucked == on { return Ok(()) }
        self.tucked = on;
        self.region();
        if self.up != 0 { self.place() }
        self.v.tuck(&self.g, &self.theme, on, self.up, self.theme.time.travel, true)
    }
    fn plan_to_tuck(&self) { if self.hides() && !self.started && self.menu.is_none() && self.focus.is_none() && !self.on_peek { timer(self.control, TIMER_HIDE, if self.up == 0 { 300 } else { 800 }) } }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        if let Some(m) = &mut self.menu {
            let to_menu = match e {
                Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::RightUp { win, .. } | Event::Key { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } => *win == m.id(),
                _ => false,
            };
            if to_menu {
                match m.handle(&self.g, e)? {
                    Outcome::Open => return Ok(()),
                    Outcome::Closed if self.inner && matches!(e, Event::Key { .. }) => return self.background_menu(self.menu_at, true),
                    Outcome::Closed => return self.close_menu(!matches!(e, Event::Deactivated { .. })),
                    // These lead to another menu, which takes the place of this one and keeps the keyboard.
                    Outcome::Picked(Act::Behind(b)) => return self.behind_menu(b, !matches!(e, Event::Up { .. } | Event::RightUp { .. })),
                    Outcome::Picked(Act::AskForce(app)) => return self.ask_force(app),
                    Outcome::Picked(a) => { self.close_menu(true)?; return self.act(a) }
                }
            }
        }
        if let Some(p) = self.peek.as_mut() {
            let ours = match e { Event::Move { win, .. } | Event::Leave { win } | Event::Up { win, .. } | Event::Access { win, .. } => *win == p.id(), _ => false };
            if ours {
                let chosen = p.handle(e)?;
                match e {
                    Event::Move { .. } => { self.on_peek = true; cancel_timer(self.control, TIMER_PEEK); cancel_timer(self.control, TIMER_HIDE) }
                    Event::Leave { .. } => { self.on_peek = false; timer(self.control, TIMER_PEEK, 300); self.plan_to_tuck() }
                    _ => {}
                }
                if let Some(w) = chosen { self.close_peek(); self.plan_to_tuck(); apps::focus(w) }
                return Ok(());
            }
        }
        let me = self.input.id();
        match *e {
            Event::WindowList(ref w) => {
                self.windows = w.clone();
                self.look_for_cover();
                // A new window comes to the front before it is visible, so look again now.
                self.waiting.keep(w);
                if let Some((f, _)) = apps::front() { self.front = f; self.waiting.seen(f) }
                let next = items(&self.pins, w, &self.items);
                let same = next.len() == self.items.len() && next.iter().zip(&self.items).all(|(a, b)| a.app.key == b.app.key && a.pinned == b.pinned);
                self.items = next;
                // The icon under a dragged file may have moved away: refuse drops until the pointer moves again.
                if !same && self.files { self.drops.accept(false) }
                if same { self.marks()?; if self.peek.is_some() { self.recheck_peek() } } else if self.press.is_none() { self.hover = None; self.close_peek(); self.v.label(&self.g, &self.theme, None, "")?; self.arrange(true)? }
            }
            Event::WindowsMoved => self.look_for_cover(),
            Event::TaskbarMoved => self.follow_taskbar()?,
            Event::Timer(TIMER_COVER) => if self.moves.is_some() { self.worker.send(Job::Covered(self.resting())) },
            Event::Covered(on) => if self.moves.is_some() && on != self.covered {
                self.covered = on;
                if !on { self.tuck(false)? } else if self.hover.is_none() && self.press.is_none() && !self.files { self.plan_to_tuck() }
            },
            Event::Foreground => {
                if let Some(m) = &mut self.moves { m.follow() }
                self.look_for_cover();
                if let Some((f, _)) = apps::front() { self.front = f; self.waiting.seen(f); self.marks()? }
                if self.refresh_fullscreen() { self.show() }
            }
            Event::PinToDock(ref app) => {
                let there = self.pins.iter().any(|p| p.key == app.key || p.exe.is_some() && p.exe == app.exe);
                if !there { let n = self.pins.len(); pin_at(&mut self.pins, app.clone(), n); self.pins_changed()? }
            }
            Event::Attention(w) => if self.waiting.ask(w, apps::front().map_or(0, |f| f.0)) { self.notice(w)? },
            Event::Fullscreen { win, .. } if win == me => if self.refresh_fullscreen() { self.show() },
            Event::Icon { ref app, size, ref pixels, dressed: Some(how) } if size == self.icon_px() && how == self.theme.dress(self.set.dock.tiles) => self.v.set_icon(&self.g, &app.key, size, pixels)?,
            Event::Icon { ref app, size, ref pixels, dressed: Some(how) } if how == BARE && size == self.small_px() && self.background.iter().any(|b| b.app.key == app.key) => {
                let p: Picture = Rc::new((size, pixels.clone()));
                if let Some(m) = &mut self.menu { m.set_picture(&self.g, &p, |a| matches!(a, Act::Behind(b) if b.app.key == app.key))? }
                self.small.insert(app.key.clone(), p);
            }
            Event::Background(ref all) => self.background_found(all.clone())?,
            Event::Quitted { ref app, gone } => self.quitted(app, gone)?,
            Event::Timer(TIMER_HIDE) => if self.hides() && !self.started && self.hover.is_none() && self.press.is_none() && self.menu.is_none() && self.focus.is_none() { self.tuck(true)? },
            Event::Timer(TIMER_PEEK) => self.peek()?,
            Event::DragOver { win, x, y } if win == me => {
                if !self.files { self.files = true; self.close_peek(); self.hover = None }
                self.moved(x, y)?;
                self.drops.accept(self.takes_files());
            }
            Event::DragLeave { win } if win == me => { self.files = false; self.left()? }
            Event::Files { win, ref paths, .. } if win == me => {
                if let Some(it) = self.hover.and_then(|n| self.of_slot[n]).and_then(|i| self.items.get(i)) { self.worker.send(Job::OpenWith(it.app.clone(), paths.clone())) }
                self.files = false;
                self.left()?;
            }
            Event::Move { win, x, y } if win == me => self.moved(x, y)?,
            Event::Leave { win } if win == me => if !self.press.as_ref().is_some_and(|p| p.dragging) { self.left()? },
            Event::Down { win, x, y } if win == me => {
                self.close_peek();
                let at = self.split(x, y).0;
                self.press = hit(&self.slots, &self.rest, &self.m, at).map(|index| Press { index, at, dragging: false });
                self.give(true)?;
            }
            Event::Up { win, x, y } if win == me => if self.press.is_some() {
                self.give(false)?;
                let p = self.press.take().unwrap();
                let (at, _) = self.split(x, y);
                if p.dragging { self.dropped(p.index, at)? } else if hit(&self.slots, &self.rest, &self.m, at) == Some(p.index) { self.clicked(p.index, false)? }
            },
            Event::RightUp { win, x, y } if win == me => {
                self.close_peek();
                let at = self.split(x, y).0;
                match hit(&self.slots, &self.rest, &self.m, at) { Some(n) => self.app_menu(n, false)?, None => self.dock_menu(at, false)? }
            }
            Event::Hotkey(HOTKEY) => {
                self.look();
                self.tuck(false)?;
                self.input.activate();
                self.set_focus(Some(0))?;
            }
            Event::Deactivated { win } if win == me => { self.look_again(); self.set_focus(None)?; self.plan_to_tuck() }
            Event::Key { win, key, with } if win == me => self.key(key, with)?,
            Event::Access { win, id, focus } if win == me && id > 0 && (id as usize) <= self.slots.len() => {
                if focus { self.set_focus(Some(id as usize - 1))? } else { self.clicked(id as usize - 1, true)? }
            }
            _ => {}
        }
        Ok(())
    }

    /// An app wants to be looked at. It hops twice, and a hidden dock comes out for a moment to show it.
    fn notice(&mut self, window: Handle) -> Result<()> {
        self.marks()?;
        let Some(key) = self.items.iter().find(|i| i.windows.contains(&window)).map(|i| i.app.key.clone()) else { return Ok(()) };
        if self.press.is_none() { self.v.hop(&self.g, &self.theme, &key, 2)? }
        if self.tucked && !self.fullscreen { self.tuck(false)?; timer(self.control, TIMER_HIDE, GLANCE) }
        Ok(())
    }

    /// Brings the list of background apps up to date, once each time the dock is used. By the time of a click it is there.
    fn look(&mut self) {
        if self.look == Look::Old { self.look = Look::Asked; self.worker.send(Job::ListBackground) }
    }
    /// The dock is no longer in use.
    fn look_again(&mut self) { if self.look == Look::Done { self.look = Look::Old } }
    fn background_found(&mut self, all: Vec<Background>) -> Result<()> {
        self.stayed.retain(|k| all.iter().any(|b| b.app.key == *k));
        if self.stayed.is_empty() && std::mem::take(&mut self.unseen) { self.marks()? }
        self.background = all;
        if self.look == Look::Asked { self.look = Look::Done }
        let size = self.small_px();
        for b in &self.background { if !self.small.contains_key(&b.app.key) { self.worker.send(Job::Dressed(b.app.clone(), size, BARE)) } }
        // The dock may have changed since the click, or the user has gone on to something else.
        let still = |a: &(usize, bool, Instant)| self.menu.is_none() && a.2.elapsed() < Duration::from_secs(2) && self.of_slot.get(a.0) == Some(&Some(BACKGROUND));
        match self.awaited.take().filter(still) { Some((slot, keyboard, _)) => self.background_menu(self.rest.centers[slot], keyboard), None => Ok(()) }
    }
    fn quitted(&mut self, app: &App, gone: bool) -> Result<()> {
        // So that it leaves the list.
        self.worker.send(Job::ListBackground);
        self.stayed.retain(|k| *k != app.key);
        if gone { return Ok(()) }
        self.stayed.push(app.key.clone());
        self.unseen = self.offers_background;
        self.marks()?;
        // Nobody waits at the menu, so the dock shows that something is left to decide.
        let key = if self.offers_background { Some(self.behind.key.clone()) } else { self.items.iter().find(|i| i.app.is(app)).map(|i| i.app.key.clone()) };
        if let Some(k) = key.filter(|_| self.press.is_none()) { self.v.hop(&self.g, &self.theme, &k, 2)? }
        if self.tucked && !self.fullscreen { self.tuck(false)?; timer(self.control, TIMER_HIDE, GLANCE) }
        Ok(())
    }

    fn moved(&mut self, x: i32, y: i32) -> Result<()> {
        self.look();
        cancel_timer(self.control, TIMER_HIDE);
        self.tuck(false)?;
        let (at, _) = self.split(x, y);
        if let Some(p) = &mut self.press {
            // The buttons and the bin stay where they are.
            let fixed = self.of_slot[p.index].is_none_or(|i| i >= self.items.len());
            if !p.dragging && !fixed && (at - p.at).abs() > 6. * self.monitor.scale { p.dragging = true; self.v.pointer(&self.g, &self.theme, None)?; self.hover = None; self.v.label(&self.g, &self.theme, None, "")? }
        }
        if let Some(Press { index, dragging: true, .. }) = self.press {
            let key = self.app(self.of_slot[index].unwrap()).key.clone();
            self.v.drag(&key, self.origin() + at)?;
            return self.make_room(index, at);
        }
        self.v.pointer(&self.g, &self.theme, Some(self.origin() + at))?;
        self.set_hover(hit(&self.slots, &self.rest, &self.m, at))
    }

    /// Shows that the icon under the button is pressed, or no longer.
    fn give(&self, down: bool) -> Result<()> {
        let Some(i) = self.press.as_ref().and_then(|p| self.of_slot[p.index]) else { return Ok(()) };
        self.v.press(&self.g, &self.theme, &self.app(i).key, down)
    }

    fn left(&mut self) -> Result<()> {
        self.give(false)?;
        self.look_again();
        self.press = None;
        self.v.pointer(&self.g, &self.theme, None)?;
        self.set_hover(None)?;
        self.plan_to_tuck();
        Ok(())
    }

    /// Which pin position a drop at `at` means, if any.
    fn landing(&self, slot: usize, at: f32) -> Option<usize> {
        let i = self.of_slot[slot]?;
        let others: Vec<f32> = self.pin_slots(i).map(|n| self.rest.centers[n]).collect();
        let end = others.last().map_or(0., |c| c + self.m.icon);
        (self.items[i].pinned || at < end).then(|| insertion(&others, at))
    }
    /// Slots of the pinned apps other than item `i`.
    fn pin_slots(&self, i: usize) -> impl Iterator<Item = usize> {
        (0..self.slots.len()).filter(move |n| self.of_slot[*n].is_some_and(|j| j != i && self.items.get(j).is_some_and(|x| x.pinned)))
    }

    /// Slides the other pins aside to show where the dragged icon would land.
    fn make_room(&self, slot: usize, at: f32) -> Result<()> {
        let i = self.of_slot[slot].unwrap();
        let to = self.landing(slot, at);
        let step = self.m.icon + self.m.gap;
        for (k, n) in self.pin_slots(i).enumerate() {
            let left_behind = if self.items[i].pinned && n > slot { -step } else { 0. };
            let pushed = if to.is_some_and(|t| k >= t) { step } else { 0. };
            let shift = if self.items[i].pinned { left_behind + pushed } else { 0. };
            self.v.nudge(&self.g, &self.theme, &self.app(self.of_slot[n].unwrap()).key, self.origin() + self.rest.centers[n] + shift)?;
        }
        Ok(())
    }

    /// Dropping among the pins pins the app there. Anywhere else, it goes back.
    fn dropped(&mut self, slot: usize, at: f32) -> Result<()> {
        let i = self.of_slot[slot].unwrap();
        if let Some(to) = self.landing(slot, at) {
            pin_at(&mut self.pins, self.items[i].app.clone(), to);
            self.out.push(Request::Pins(self.pins.clone()));
        }
        self.items = items(&self.pins, &self.windows, &self.items);
        self.arrange(true)?;
        self.plan_to_tuck();
        Ok(())
    }

    fn clicked(&mut self, slot: usize, keyboard: bool) -> Result<()> {
        let Some(i) = self.of_slot[slot] else { return Ok(()) };
        if i == START { self.out.push(Request::Start(keyboard)); return Ok(()) }
        if i == BACKGROUND {
            if self.look == Look::Done { return self.background_menu(self.rest.centers[slot], keyboard) }
            self.awaited = Some((slot, keyboard, Instant::now()));
            self.look();
            return Ok(());
        }
        let app = self.app(i).clone();
        // Whoever wants attention gets it, without choosing from a list first.
        let todo = self.items.get(i).map_or(Click::Launch, |x| self.waiting.among(&x.windows).map_or_else(|| click(x, self.front), Click::Focus));
        match todo {
            Click::Launch => return self.act(Act::Launch(app)),
            Click::Focus(w) => apps::focus(w),
            // Windows can be minimised without the foreground having moved on yet.
            Click::Minimize(w) if self.windows.iter().any(|x| x.handle == w && x.minimized) => apps::focus(w),
            Click::Minimize(w) => apps::minimize(w),
            Click::Choose => {
                let rows = self.window_rows(i);
                self.open_menu(&app.name, self.rest.centers[slot], rows, keyboard)?;
            }
        }
        Ok(())
    }

    fn window_rows(&self, i: usize) -> Vec<Row<Act>> {
        let w = self.items.get(i).map_or(&[][..], |x| &x.windows);
        w.iter().map(|h| { let t = apps::title(*h); Row::check(if t.is_empty() { self.app(i).name.clone() } else { t }, *h == self.front, Act::Focus(*h)) }).collect()
    }

    fn app_menu(&mut self, slot: usize, keyboard: bool) -> Result<()> {
        let i = self.of_slot[slot].unwrap();
        if i == START {
            let mut rows: Vec<Row<Act>> = TOOLS.iter().map(|t| Row::new(t.0, Act::Open(t.1))).collect();
            // For the few icons there that have no other home.
            if self.set.hide_taskbar { rows.extend([Row::Line, Row::new("Show Windows taskbar", Act::ShowTaskbar)]) }
            rows.extend([Row::Line, Row::new("Dock settings", Act::OpenSettings)]);
            return self.open_menu("Start", self.rest.centers[slot], rows, keyboard);
        }
        if i == BACKGROUND {
            let rows = vec![Row::new("Show Windows taskbar", Act::ShowTaskbar), Row::new("Taskbar settings in Windows", Act::Open("ms-settings:taskbar")), Row::Line, Row::new("Remove this button", Act::BackgroundButton)];
            return self.open_menu("Background apps", self.rest.centers[slot], rows, keyboard);
        }
        let app = self.app(i).clone();
        let mut rows = self.window_rows(i);
        if !rows.is_empty() { rows.push(Row::Line) }
        rows.push(Row::new(if rows.is_empty() { "Open" } else { "Open new window" }, Act::Launch(app.clone())));
        if let Some(it) = self.items.get(i) {
            rows.push(Row::Line);
            rows.push(if it.pinned { Row::new("Unpin from dock", Act::Unpin(app.clone())) } else { Row::new("Pin to dock", Act::Pin(app.clone())) });
            // The same as dragging, for people who use the keyboard.
            if let Some(n) = self.pins.iter().position(|p| p.key == app.key) {
                let (back, on) = if self.vertical() { ("Move up", "Move down") } else { ("Move left", "Move right") };
                if n > 0 { rows.push(Row::new(back, Act::Shift(app.clone(), -1))) }
                if n + 1 < self.pins.len() { rows.push(Row::new(on, Act::Shift(app.clone(), 1))) }
            }
            if !it.windows.is_empty() { rows.push(Row::new(if it.windows.len() > 1 { "Close all windows" } else { "Close" }, Act::Close(it.windows.clone()))) }
            // Closing its windows leaves it running behind its icon.
            if let Some(b) = self.background.iter().find(|b| b.quits && b.app.is(&it.app)) { self.quit_rows(&b.app, &mut rows) }
        }
        self.open_menu(&app.name, self.rest.centers[slot], rows, keyboard)
    }

    /// The apps with an icon on the hidden taskbar.
    fn background_menu(&mut self, at: f32, keyboard: bool) -> Result<()> {
        if std::mem::take(&mut self.unseen) { self.marks()? }
        let mut rows: Vec<Row<Act>> = self.background.iter().map(|b| {
            let label = if self.stayed.contains(&b.app.key) { format!("{} (didn't quit)", b.app.name) } else { b.app.name.clone() };
            Row::picture(label, self.small.get(&b.app.key).cloned(), Act::Behind(b.clone()))
        }).collect();
        if rows.is_empty() { rows.push(Row::new("No background apps", Act::Nothing)) }
        // Their own menus, such as the one of a VPN, are only there.
        rows.extend([Row::Line, Row::new("Show Windows taskbar", Act::ShowTaskbar)]);
        self.open_menu("Background apps", at, rows, keyboard)
    }
    fn behind_menu(&mut self, b: Background, keyboard: bool) -> Result<()> {
        let mut rows = vec![Row::new(format!("Open {}", b.app.name), Act::Launch(b.app.clone()))];
        if b.quits { self.quit_rows(&b.app, &mut rows) }
        self.open_menu(&b.app.name, self.menu_at, rows, keyboard)?;
        self.inner = true;
        Ok(())
    }
    fn quit_rows(&self, app: &App, rows: &mut Vec<Row<Act>>) {
        rows.push(Row::new(format!("Quit {}", app.name), Act::Quit(app.clone())));
        if self.stayed.contains(&app.key) { rows.push(Row::new("Force quit...", Act::AskForce(app.clone()))) }
    }
    fn ask_force(&mut self, app: App) -> Result<()> {
        let title = format!("Force quit {}?", app.name);
        self.open_menu(&title, self.menu_at, vec![Row::new("Cancel", Act::Nothing), Row::new(format!("Force quit {} without saving", app.name), Act::Force(app))], true)
    }
    fn small_px(&self) -> u32 { (PICTURE * self.monitor.scale).round() as u32 }

    fn dock_menu(&mut self, at: f32, keyboard: bool) -> Result<()> {
        let d = &self.set.dock;
        let edge = |l, e| Row::check(l, d.edge == e, Act::Edge(e));
        let mode = |l, m| Row::check(l, self.set.mode == m, Act::Mode(m));
        let mut rows = vec![
            edge("Bottom", Edge::Bottom), edge("Left", Edge::Left), edge("Right", Edge::Right), Row::Line,
            Row::new("Larger icons", Act::Resize(8.)), Row::new("Smaller icons", Act::Resize(-8.)),
            Row::check("Magnification", d.magnify, Act::Magnify), Row::check("Hide dock automatically", d.hide == Hide::Always, Act::Hide(Hide::Always)), Row::check("Hide dock when covered", d.hide == Hide::Covered, Act::Hide(Hide::Covered)), Row::check("Window previews", d.previews, Act::Previews), Row::Line,
            mode("Match Windows colours", Mode::Auto), mode("Light", Mode::Light), mode("Dark", Mode::Dark), Row::Line,
            Row::check("Show top bar", self.set.bar.enabled, Act::TopBar), Row::check("Auto-hide Windows taskbar", self.set.hide_taskbar, Act::Taskbar), Row::Line, Row::new("All settings", Act::OpenSettings), Row::new("Exit", Act::Exit),
        ];
        // Usually in the Start button's menu.
        if self.set.hide_taskbar && !self.set.start.enabled { rows.push(Row::new("Show Windows taskbar", Act::ShowTaskbar)) }
        if self.set.overview.enabled { rows.insert(0, Row::Line); rows.insert(0, Row::new("Window overview", Act::OpenOverview)) }
        self.open_menu("Dock settings", at, rows, keyboard)
    }

    fn open_menu(&mut self, title: &str, at: f32, rows: Vec<Row<Act>>, keyboard: bool) -> Result<()> {
        self.v.label(&self.g, &self.theme, None, "")?;
        self.close_peek();
        (self.menu_at, self.inner, self.awaited) = (at, false, None);
        let (at, from) = self.beside(at, if keyboard { 0. } else { self.headroom() });
        self.menu = Some(Menu::open(&self.g, &self.theme, self.monitor.scale, title, at, from, self.monitor.free, rows, keyboard)?);
        Ok(())
    }
    /// A point beside the dock at `at` along it, `extra` further out than usual.
    fn beside(&self, at: f32, extra: f32) -> ((i32, i32), From) {
        let (r, s) = (self.monitor.free, self.monitor.scale);
        let away = (self.m.thickness() + (MARGIN + 10.) * s + extra) as i32;
        let along = (self.origin() + at) as i32;
        match self.set.dock.edge {
            Edge::Bottom => ((r.left + along, r.bottom - away - self.raised()), From::Above),
            Edge::Left => ((r.left + away, r.top + along), From::RightOf),
            Edge::Right => ((r.right - away, r.top + along), From::LeftOf),
        }
    }

    /// Gives the keyboard back to the app that had it, unless the user went elsewhere.
    fn close_menu(&mut self, give_back: bool) -> Result<()> {
        self.menu = None;
        if give_back && self.front != 0 && !self.windows.iter().any(|w| w.handle == self.front && w.minimized) { apps::focus(self.front) }
        self.follow_taskbar()?;
        self.plan_to_tuck();
        Ok(())
    }

    fn act(&mut self, a: Act) -> Result<()> {
        let mut s = self.set.clone();
        match a {
            Act::Focus(w) => { apps::focus(w); return Ok(()) }
            Act::Launch(app) => {
                if self.items.iter().any(|i| i.app.key == app.key && i.windows.is_empty()) { self.v.hop(&self.g, &self.theme, &app.key, 3)? }
                self.worker.send(Job::Launch(app));
                return Ok(());
            }
            Act::Close(w) => { w.into_iter().for_each(apps::close); return Ok(()) }
            Act::Quit(app) => { background::quit(app, false); return Ok(()) }
            Act::Force(app) => { background::quit(app, true); return Ok(()) }
            Act::Nothing => return Ok(()),
            // Handled before the menu closes.
            Act::Behind(b) => return self.behind_menu(b, true),
            Act::AskForce(app) => return self.ask_force(app),
            Act::Pin(app) => { let n = self.pins.len(); pin_at(&mut self.pins, app, n); return self.pins_changed() }
            Act::Shift(app, by) => {
                let Some(n) = self.pins.iter().position(|p| p.key == app.key) else { return Ok(()) };
                pin_at(&mut self.pins, app, n.saturating_add_signed(by));
                return self.pins_changed();
            }
            Act::OpenOverview => { self.out.push(Request::OpenOverview); return Ok(()) }
            Act::Open(what) => { self.worker.send(Job::Open(what.into())); return Ok(()) }
            Act::ShowTaskbar => { self.out.push(Request::ShowTaskbar); return Ok(()) }
            Act::OpenSettings => { self.out.push(Request::OpenSettings); return Ok(()) }
            Act::Unpin(app) => { self.pins.retain(|p| p.key != app.key); return self.pins_changed() }
            Act::Exit => { self.out.push(Request::Exit); return Ok(()) }
            Act::Edge(e) => s.dock.edge = e,
            Act::Magnify => s.dock.magnify ^= true,
            // Choosing the one that is on turns it off.
            Act::Hide(h) => s.dock.hide = if s.dock.hide == h { Hide::Never } else { h },
            Act::Previews => s.dock.previews ^= true,
            Act::Resize(by) => s.dock.size += by,
            Act::Mode(m) => s.mode = m,
            Act::Taskbar => s.hide_taskbar ^= true,
            Act::BackgroundButton => s.dock.background ^= true,
            Act::TopBar => s.bar.enabled ^= true,
        }
        self.out.push(Request::Settings(s.tidy()));
        Ok(())
    }

    fn pins_changed(&mut self) -> Result<()> {
        self.out.push(Request::Pins(self.pins.clone()));
        self.items = items(&self.pins, &self.windows, &self.items);
        self.hover = None;
        self.arrange(true)
    }

    fn set_focus(&mut self, n: Option<usize>) -> Result<()> {
        self.focus = n;
        let app = n.and_then(|n| self.of_slot[n]).map(|i| self.app(i).clone());
        self.v.focus(&self.g, &self.theme, app.as_ref())?;
        self.marks()
    }

    fn key(&mut self, k: Key, with: With) -> Result<()> {
        let Some(at) = self.focus else { return Ok(()) };
        let n = self.slots.len() as isize;
        let go = |mut i: isize, by: isize| { loop { i = i.rem_euclid(n); if self.slots[i as usize] == Slot::Icon { return i as usize } i += by } };
        match k {
            Key::Tab if with.shift => { let i = go(at as isize - 1, -1); self.set_focus(Some(i))? }
            Key::Right | Key::Down | Key::Tab => { let i = go(at as isize + 1, 1); self.set_focus(Some(i))? }
            Key::Left | Key::Up => { let i = go(at as isize - 1, -1); self.set_focus(Some(i))? }
            Key::Home => { let i = go(0, 1); self.set_focus(Some(i))? }
            Key::End => { let i = go(-1, -1); self.set_focus(Some(i))? }
            Key::Enter => self.clicked(at, true)?,
            Key::Menu => self.app_menu(at, true)?,
            Key::Escape => apps::focus(self.front),
            _ => {}
        }
        Ok(())
    }
}

/// Icons in the list of background apps: the same size, with nothing around them.
const BARE: Dress = Dress { tile: None, shadow: 0. };
/// Width of the drawing below, before it gets the size and tile of the other icons.
const SKETCH: u32 = 128;
/// The Start button's own sign: four shapes, one of them round.
fn start_picture(g: &Gfx, c: [f32; 4]) -> Result<Vec<u8>> {
    g.pixels(SKETCH, SKETCH, |p| {
        for (x, y, round) in [(8., 8., 14.), (68., 8., 26.), (8., 68., 14.), (68., 68., 14.)] { p.fill([x, y, 52., 52.], round, c)? }
        Ok(())
    })
}
/// The button for background apps: an arrow like the one on the taskbar.
fn background_picture(g: &Gfx, c: [f32; 4]) -> Result<Vec<u8>> { g.pixels(SKETCH, SKETCH, |p| p.line(&[[20., 86.], [64., 42.], [108., 86.]], 14., c)) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Draws the two buttons into `target/pictures`, without a window: cargo test -p dock pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures() {
        let _session = platform::window::start().unwrap().expect("another copy is running");
        let g = Gfx::new().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let (n, looks) = (160, [(true, true), (true, false), (false, true), (false, false)]);
        let wide = n * looks.len() * 2;
        let mut all = vec![0u8; n * wide * 4];
        for (i, (dark, tiles)) in looks.into_iter().enumerate() {
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Settings::default());
            for (j, picture) in [start_picture, background_picture].into_iter().enumerate() {
                let px = dress(&picture(&g, t.accent).unwrap(), SKETCH as usize, n, &t.dress(tiles));
                for y in 0..n { for x in 0..n {
                    let (from, to) = ((y * n + x) * 4, (y * wide + (i * 2 + j) * n + x) * 4);
                    let rest = 1. - px[from + 3] as f32 / 255.;
                    for k in 0..3 { all[to + k] = (px[from + k] as f32 + t.solid[2 - k] * 255. * rest).min(255.) as u8 }
                    all[to + 3] = 255;
                } }
            }
        }
        let mut f = b"BM".to_vec();
        for v in [54 + all.len() as u32, 0, 54, 40, wide as u32, (n as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(all);
        std::fs::write(dir.join("dock-buttons.bmp"), f).unwrap();
    }
}
