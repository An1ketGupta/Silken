//! The settings window and the first-run questions. Built when opened, and gone when closed.
#![forbid(unsafe_code)]
mod pages;

use pages::{Act, Facts, Item, PAGES, STEPS, apply};
pub use pages::{Known, Page};
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba, Scene};
use platform::shell::Monitor;
use platform::startup::Startup;
use platform::worker::{Job, Scene as Small, Worker};
use platform::window::{Keys, Kind, Surface, cancel_timer, timer};
use platform::{Event, Key, Rect, Result, Value, WinId, With};
use shell_core::product::NAME;
use shell_core::companion::Mood;
use shell_core::settings::{Friend, Layout, Mode, Settings, parse_color};
use ui::friend;
use std::collections::HashMap;
use std::rc::Rc;
use ui::look::Look;
use ui::themes::find;
use ui::motion::{v2, v3};
use ui::{Theme, paint::{lit, outline, picked, ring, soft}};
use ui::text::wrap;

/// Resizing the dock moves other windows, so wait until the slider rests.
pub const TIMER_APPLY: usize = 30;

const SIDE: f32 = 204.;
const WIDE: f32 = 800.;
const HIGH: f32 = 600.;
const SETUP: (f32, f32) = (640., 500.);
const MARGIN: f32 = 24.;
/// Between a card's border and what is in it.
const PAD: f32 = 16.;
const SMALL: f32 = 12.;
const NORMAL: f32 = 13.;

pub enum Request {
    Settings(Settings),
    Startup(bool),
    StartupApps,
    TaskbarPage,
    /// Free our shortcuts while a new one is being chosen, or take them again.
    Recording(bool),
    Forget,
    /// The questions were answered or skipped.
    Welcomed,
    /// Leave safe mode.
    Normal,
    Exit,
    Close,
    EmailReport,
    CopyReport,
    DeleteReport,
    /// Show the licences of the parts others wrote.
    Licences,
    /// Show the ambient screen.
    Ambient,
    /// Open the page in Windows that says when screens turn off.
    ScreenTimes,
    /// Open the source code.
    Source,
    /// Open a form on GitHub, by its file name.
    Form(&'static str),
    /// Open a page about the app, by its file name.
    Read(&'static str),
    /// Open the page with new versions.
    Releases,
    /// Put everything back, exit, and open the page where Windows uninstalls apps.
    Uninstall,
}

/// What the window opens with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start { Page(Page), Setup }

/// Something that can be pressed. Those with the same `group` act as one stop for Tab.
struct Spot { id: u64, group: u64, area: [f32; 4], act: Act, label: String, help: String, role: Role, state: State, disabled: bool }

pub struct Window {
    g: Rc<Gfx>,
    worker: Worker,
    control: WinId,
    access: Access,
    _scene: Scene,
    surface: Surface,
    back: SpriteVisual,
    side: SpriteVisual,
    view: ContainerVisual,
    content: SpriteVisual,
    ring: SpriteVisual,
    theme: Theme,
    scale: f32,
    set: Settings,
    startup: Option<Startup>,
    known: Known,
    page: Page,
    /// Which first-run question is showing.
    step: Option<usize>,
    recording: bool,
    spots: Vec<Spot>,
    texts: Vec<(Role, String, [f32; 4])>,
    focus: u64,
    /// The keyboard was used last, so show where it is.
    keyboard: bool,
    hover: u64,
    pressed: u64,
    scroll: f32,
    tall: f32,
    pending: bool,
    /// Small wallpapers for what is on the page. Those that the worker still makes are empty.
    walls: Walls,
    out: Vec<Request>,
}
type Walls = HashMap<Small, Vec<u8>>;

fn inside([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
/// Content controls are numbered from here, 20 to a row. The pages in the side list come first.
const FIRST: u64 = 100;

impl Window {
    #[allow(clippy::too_many_arguments)]
    pub fn open(g: Rc<Gfx>, worker: Worker, control: WinId, theme: Theme, set: Settings, monitor: Monitor, start: Start, known: Known) -> Result<Self> {
        let w = Self::build(g, worker, control, theme, set, monitor, start, known)?;
        w.surface.show(true);
        w.surface.activate();
        Ok(w)
    }
    /// Everything but showing it.
    #[allow(clippy::too_many_arguments)]
    fn build(g: Rc<Gfx>, worker: Worker, control: WinId, theme: Theme, set: Settings, monitor: Monitor, start: Start, known: Known) -> Result<Self> {
        let surface = Surface::new(Kind::Window, &title(start == Start::Setup))?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let sprite = || g.comp.CreateSpriteVisual();
        let (back, side, view, content, ring) = (sprite()?, sprite()?, g.comp.CreateContainerVisual()?, sprite()?, sprite()?);
        back.SetRelativeSizeAdjustment(v2(1., 1.))?;
        view.SetClip(&g.comp.CreateInsetClip()?)?;
        view.Children()?.InsertAtTop(&content)?;
        for v in [&back, &side] { scene.root.Children()?.InsertAtTop(v)? }
        scene.root.Children()?.InsertAtTop(&view)?;
        scene.root.Children()?.InsertAtTop(&ring)?;
        let mut w = Self {
            g, worker, control, access, _scene: scene, surface, back, side, view, content, ring, theme, scale: monitor.scale, set, startup: None, known, page: if let Start::Page(p) = start { p } else { Page::General }, step: (start == Start::Setup).then_some(0), recording: false,
            spots: vec![], texts: vec![], focus: 0, keyboard: false, hover: 0, pressed: 0, scroll: 0., tall: 0., pending: false, walls: Walls::new(), out: vec![],
        };
        w.place(monitor);
        w.start_focus();
        w.draw()?;
        w.focus_next()?;
        Ok(w)
    }
    pub fn id(&self) -> WinId { self.surface.id() }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }
    pub fn show(&self) { self.surface.activate(); }
    /// Turns to a page, unless the window is busy with something else.
    pub fn go(&mut self, p: Page) -> Result<()> {
        if self.plain() { return Ok(()) }
        self.act(Act::Go(p))?;
        self.start_focus();
        self.mark()
    }

    /// Settings can also change from the dock's and bar's menus.
    pub fn update(&mut self, theme: Theme, set: Settings, known: Known) -> Result<()> {
        let size = self.set.dock.size;
        (self.theme, self.set, self.known) = (theme, set, known);
        if self.pending { self.set.dock.size = size }
        self.draw()
    }

    /// Only a page, without the list at the side.
    fn plain(&self) -> bool { self.step.is_some() }

    fn place(&self, m: Monitor) {
        let (w, h) = if self.plain() { SETUP } else { (WIDE, HIGH) };
        // Leave room for the title bar on small screens. The page then scrolls.
        let (w, h) = ((w * m.scale) as i32, ((h * m.scale) as i32).min(m.work.height() - (56. * m.scale) as i32));
        let (left, top) = (m.work.left + (m.work.width() - w) / 2, m.work.top + (m.work.height() - h) / 2);
        let top = top.max(m.work.top + (32. * m.scale) as i32);
        // Arriving on a screen with other scaling makes Windows resize it, so the size is set again.
        for _ in 0..2 { self.surface.place_inside(Rect::new(left, top, left + w, top + h), m.scale) }
    }
    fn start_focus(&mut self) { self.focus = if self.plain() { 0 } else { 1 + PAGES.iter().position(|p| p.0 == self.page).unwrap_or(0) as u64 } }

    /// The area pages are shown in, at 100% scaling.
    fn viewport(&self) -> [f32; 4] {
        let (w, h) = self.surface.inside();
        let left = if self.plain() { 0. } else { SIDE };
        [left, 0., w as f32 / self.scale - left, h as f32 / self.scale]
    }

    fn draw(&mut self) -> Result<()> {
        let (g, t, s) = (self.g.clone(), self.theme.clone(), self.scale);
        self.surface.dark_title(t.text[0] > 0.5);
        self.back.SetBrush(&g.solid(t.solid)?)?;
        let facts = Facts { set: &self.set, startup: self.startup, recording: self.recording, known: &self.known };
        let items = match self.step { Some(n) => facts.step(n), None => facts.page(self.page) };
        let [left, _, w, h] = self.viewport();
        let (mut spots, mut texts) = (vec![], vec![]);

        if !self.plain() {
            for (i, (page, name, _)) in PAGES.iter().enumerate() {
                spots.push(Spot { id: i as u64 + 1, group: 1, area: [12., 16. + i as f32 * 42., SIDE - 20., 38.], act: Act::Go(*page), label: name.to_string(), help: String::new(), role: Role::Tab, state: State::Chosen(*page == self.page), disabled: false });
            }
            self.side.SetSize(v2(SIDE * s, h * s))?;
            let hover = self.hover;
            self.side.SetBrush(&g.draw(SIDE * s, h * s, |c| {
                for (spot, (page, name, icon)) in spots.iter().zip(PAGES) {
                    let [x, y, w, h] = spot.area.map(|v| v * s);
                    let on = page == self.page;
                    if on { picked(c, &t, [x, y, w, h], false, s)? } else if hover == spot.id { lit(c, &t, [x, y, w, h], t.radius.small * s, false, s)? }
                    let ink = if on { t.on_pick } else { t.text };
                    c.text(icon, Font::Icon, 16. * s, [x + 14. * s, y, 20. * s, h], Align::Left, ink)?;
                    c.text(name, if on { Font::Bold } else { Font::Text }, t.size.list * s, [x + 45. * s, y, w - 50. * s, h], Align::Left, ink)?;
                }
                Ok(())
            })?)?;
        }
        self.side.SetIsVisible(!self.plain())?;

        let paint = lay_out(&g, s, w, h, &items, self.plain(), self.step, (find(&self.set.theme), t.dark), left, &mut spots, &mut texts);
        self.tall = paint.tall;
        self.scroll = self.scroll.clamp(0., (self.tall - h).max(0.));
        self.view.SetOffset(v3((left * s).round(), 0.))?;
        self.view.SetSize(v2(w * s, h * s))?;
        self.content.SetOffset(v3(0., -(self.scroll * s).round()))?;
        self.content.SetSize(v2(w * s, self.tall * s))?;
        // Only what this page shows is kept, and the worker makes what is missing.
        let needed: Vec<(Small, &Look)> = paint.parts.iter().filter_map(|p| match p { Paint::Spot(i, Draw::Look(l, m)) => Some((spots[*i].area, *l, *m)), Paint::Spot(i, Draw::Ambient(l, _)) => Some((spots[*i].area, *l, Mode::Dark)), _ => None })
            .flat_map(|(area, l, m)| [false, true].into_iter().filter(move |dark| m == Mode::Auto || (m == Mode::Dark) == *dark).map(move |dark| ((l.id, dark, pictured(area, s)), l))).collect();
        self.walls.retain(|k, _| needed.iter().any(|n| n.0 == *k));
        let mut missing = vec![];
        for (k, l) in needed { self.walls.entry(k).or_insert_with(|| { missing.push((k, l.wall)); vec![] }); }
        if !missing.is_empty() { self.worker.send(Job::Scenes(missing)) }
        let now = Now { hover: self.hover, pressed: self.pressed, recording: self.recording, walls: &self.walls };
        self.content.SetBrush(&g.draw(w * s, self.tall * s, |c| paint.draw(c, &t, s, left, &spots, &now))?)?;
        (self.spots, self.texts) = (spots, texts);
        self.mark()
    }

    /// Shows the keyboard focus and tells screen readers about everything.
    fn mark(&mut self) -> Result<()> {
        let s = self.scale;
        let at = self.spots.iter().find(|x| x.id == self.focus).map(|x| self.shown(x));
        if !self.recording { self.surface.keys(Keys::Moving) }
        self.ring.SetIsVisible(self.keyboard && at.is_some())?;
        if let Some([x, y, w, h]) = at {
            let (w, h) = ((w + 8.) * s, (h + 8.) * s);
            self.ring.SetOffset(v3((x - 4.) * s, (y - 4.) * s))?;
            self.ring.SetSize(v2(w, h))?;
            let t = &self.theme;
            self.ring.SetBrush(&self.g.draw(w, h, |c| ring(c, t, [0., 0., w, h], (t.radius.small + 3.) * s, s))?)?;
        }
        let px = |[x, y, w, h]: [f32; 4]| Rect::new((x * s) as i32, (y * s) as i32, ((x + w) * s) as i32, ((y + h) * s) as i32);
        let mut c = vec![];
        for (i, (role, text, area)) in self.texts.iter().enumerate() {
            let [x, y, w, h] = *area;
            let k = Control::new(5000 + i as u64, text.clone(), *role, px([x, y - self.scroll, w, h]));
            c.push(if *text == self.known.problem { k.state(State::Live) } else { k });
        }
        for group in self.spots.iter().filter(|x| matches!(x.role, Role::RadioButton | Role::Tab)).map(|x| (x.group, x.role)).collect::<std::collections::BTreeMap<_, _>>() {
            let label = if group.1 == Role::Tab { "Pages".to_string() } else { self.spots.iter().find(|x| x.group == group.0).map(|x| x.help.clone()).unwrap_or_default() };
            c.push(Control::new(6000 + group.0, label, if group.1 == Role::Tab { Role::TabList } else { Role::RadioGroup }, px(self.viewport())));
        }
        for x in &self.spots {
            let grouped = matches!(x.role, Role::RadioButton | Role::Tab);
            let k = Control::new(x.id, x.label.clone(), x.role, px(self.shown(x))).state(x.state.clone()).disabled(x.disabled);
            c.push(if grouped { k.inside(6000 + x.group) } else { k.help(x.help.clone()) });
        }
        self.access.set(&title(self.step.is_some()), Role::Window, &c, if self.spots.iter().any(|x| x.id == self.focus) { self.focus } else { 0 });
        Ok(())
    }
    fn shown(&self, x: &Spot) -> [f32; 4] { let [a, b, c, d] = x.area; [a, if x.id >= FIRST { b - self.scroll } else { b }, c, d] }

    fn at(&self, x: i32, y: i32) -> u64 {
        let (x, y) = (x as f32 / self.scale, y as f32 / self.scale);
        self.spots.iter().find(|p| !p.disabled && inside(self.shown(p), x, y)).map_or(0, |p| p.id)
    }

    fn focus_on(&mut self, id: u64) -> Result<()> {
        self.focus = id;
        if let Some(p) = self.spots.iter().find(|p| p.id == id && id >= FIRST) {
            let ([_, y, _, h], view) = (p.area, self.viewport()[3]);
            self.scroll = self.scroll.min(y - MARGIN).max(y + h + MARGIN - view).clamp(0., (self.tall - view).max(0.));
            self.content.SetOffset(v3(0., -(self.scroll * self.scale).round()))?;
        }
        self.mark()
    }
    /// Moves to the next or previous control, or the chosen one in a group.
    fn tab(&mut self, back: bool) -> Result<()> {
        let mut stops: Vec<u64> = vec![];
        let mut groups: Vec<u64> = vec![];
        for p in self.spots.iter().filter(|p| !p.disabled) {
            if groups.contains(&p.group) { continue }
            groups.push(p.group);
            let on = self.spots.iter().find(|q| q.group == p.group && matches!(q.state, State::Chosen(true)));
            stops.push(on.unwrap_or(p).id);
        }
        if stops.is_empty() { return Ok(()) }
        let group = self.spots.iter().find(|p| p.id == self.focus).map(|p| p.group);
        let n = stops.len();
        let to = match group.and_then(|g| groups.iter().position(|x| *x == g)) { None => if back { n - 1 } else { 0 }, Some(i) => if back { (i + n - 1) % n } else { (i + 1) % n } };
        self.focus_on(stops[to])
    }
    fn arrow(&mut self, by: i32) -> Result<()> {
        let Some(p) = self.spots.iter().find(|p| p.id == self.focus) else { return self.tab(by < 0) };
        if let State::Range { now, step, .. } = p.state { return self.resize((now + by as f64 * step) as f32) }
        let same: Vec<(u64, Act)> = self.spots.iter().filter(|q| q.group == p.group).map(|q| (q.id, q.act)).collect();
        if same.len() < 2 || matches!(p.state, State::None) { return Ok(()) }
        let i = same.iter().position(|q| q.0 == p.id).unwrap() as i32;
        // From one row to another there is no way around the end.
        if by.abs() > 1 && !(0..same.len() as i32).contains(&(i + by)) { return self.mark() }
        let (id, act) = same[(i + by).rem_euclid(same.len() as i32) as usize];
        self.focus = id;
        self.act(act)
    }

    /// How many controls of a group are in one row: Up and Down move by that many.
    fn columns(&self) -> i32 {
        let Some(p) = self.spots.iter().find(|p| p.id == self.focus && p.role == Role::RadioButton) else { return 1 };
        let same = || self.spots.iter().filter(|q| q.group == p.group);
        let row = same().filter(|q| q.area[1] == p.area[1]).count();
        if same().any(|q| q.area[1] != p.area[1]) { same().map(|q| q.area[1]).fold(row, |n, y| n.max(same().filter(|q| q.area[1] == y).count())) as i32 } else { 1 }
    }

    fn resize(&mut self, to: f32) -> Result<()> {
        let to = ((to / 4.).round() * 4.).clamp(32., 72.);
        if to == self.set.dock.size { return Ok(()) }
        self.set.dock.size = to;
        self.pending = true;
        timer(self.control, TIMER_APPLY, 400);
        self.draw()
    }
    /// Sends a size that is still waiting.
    fn settle(&mut self) {
        if std::mem::take(&mut self.pending) { cancel_timer(self.control, TIMER_APPLY); self.out.push(Request::Settings(self.set.clone())) }
    }
    fn slide_to(&mut self, x: i32) -> Result<()> {
        let Some(p) = self.spots.iter().find(|p| p.id == self.pressed) else { return Ok(()) };
        let State::Range { min, max, .. } = p.state else { return Ok(()) };
        let [left, _, w, _] = p.area;
        let part = ((x as f32 / self.scale - left - KNOB) / (w - 2. * KNOB)).clamp(0., 1.);
        self.resize(min as f32 + part * (max - min) as f32)
    }

    fn record(&mut self, on: bool) -> Result<()> {
        if on == self.recording { return Ok(()) }
        self.recording = on;
        if on { self.surface.keys(Keys::Recording) }
        self.out.push(Request::Recording(on));
        self.draw()
    }

    fn act(&mut self, a: Act) -> Result<()> {
        if apply(&mut self.set, a) {
            // Turning off the last piece turns the dock back on, so show that.
            self.set = self.set.clone().tidy();
            self.pending = false;
            self.out.push(Request::Settings(self.set.clone()));
            return self.draw();
        }
        match a {
            Act::Go(p) => { (self.page, self.scroll) = (p, 0.); if self.known.problem.starts_with(TRY) { self.known.problem.clear() } }
            Act::Record => return self.record(!self.recording),
            Act::Startup => { let on = self.startup == Some(Startup::On); self.startup = None; self.out.push(Request::Startup(!on)) }
            Act::Normal => self.out.push(Request::Normal),
            Act::StartupApps => self.out.push(Request::StartupApps),
            Act::TaskbarPage => self.out.push(Request::TaskbarPage),
            Act::Forget => self.out.push(Request::Forget),
            Act::Setup => { self.step = Some(0); self.focus = 0; self.scroll = 0. }
            Act::Exit => self.out.push(Request::Exit),
            Act::Skip => self.finish(),
            Act::EmailReport => self.out.push(Request::EmailReport),
            Act::CopyReport => self.out.push(Request::CopyReport),
            Act::DeleteReport => self.out.push(Request::DeleteReport),
            Act::Licences => self.out.push(Request::Licences),
            Act::Source => self.out.push(Request::Source),
            Act::AmbientNow => self.out.push(Request::Ambient),
            Act::ScreenTimes => self.out.push(Request::ScreenTimes),
            Act::Form(f) => self.out.push(Request::Form(f)),
            Act::Read(p) => self.out.push(Request::Read(p)),
            Act::Releases => self.out.push(Request::Releases),
            Act::Uninstall => self.out.push(Request::Uninstall),
            Act::Back | Act::Next => {
                let n = self.step.unwrap_or(0);
                if a == Act::Next && n + 1 >= STEPS { self.finish(); return Ok(()) }
                let on = |n: usize| if a == Act::Next { n + 1 } else { n.saturating_sub(1) };
                let to = on(n);
                self.step = Some(if pages::asks(&self.set, to) { to } else { on(to) });
                (self.scroll, self.focus) = (0., 0);
            }
            _ => {}
        }
        self.draw()?;
        self.focus_next()
    }
    /// Setup starts each question on the button that moves on, so Enter is enough.
    fn focus_next(&mut self) -> Result<()> {
        let next = self.spots.iter().rfind(|p| p.act == Act::Next).map(|p| p.id);
        match next.filter(|_| self.plain() && self.focus == 0) { Some(id) => self.focus_on(id), None => Ok(()) }
    }
    fn finish(&mut self) { self.settle(); self.out.push(Request::Welcomed); self.out.push(Request::Close) }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        let me = self.id();
        match *e {
            Event::Startup(s) => { self.startup = Some(s); return self.draw() }
            Event::Scenes(ref all) => {
                for (k, px) in all { if let Some(w) = self.walls.get_mut(k) { w.clone_from(px) } }
                return self.draw();
            }
            Event::Timer(TIMER_APPLY) => { self.settle(); return Ok(()) }
            Event::Rescaled { win, scale } if win == me => { self.scale = scale; return self.draw() }
            Event::Close { win } if win == me => { if self.step.is_some() { self.finish() } else { self.settle(); self.out.push(Request::Close) } }
            Event::Deactivated { win } if win == me => return self.record(false),
            Event::Move { win, x, y } if win == me => {
                if self.pressed != 0 { return self.slide_to(x) }
                let to = self.at(x, y);
                if to != self.hover { self.hover = to; return self.draw() }
            }
            Event::Leave { win } if win == me && self.hover != 0 => { self.hover = 0; return self.draw() }
            Event::Down { win, x, y } if win == me => {
                self.keyboard = false;
                self.pressed = self.at(x, y);
                if self.recording && !self.spots.iter().any(|p| p.id == self.pressed && p.act == Act::Record) { self.record(false)? }
                if self.pressed != 0 { self.focus = self.pressed; self.slide_to(x)? }
                return self.draw();
            }
            Event::Up { win, x, y } if win == me => {
                let was = std::mem::take(&mut self.pressed);
                if was != 0 && was == self.at(x, y) { self.press(was)? }
                return self.draw();
            }
            Event::Wheel { win, by } if win == me => {
                let view = self.viewport()[3];
                self.scroll = (self.scroll - by * 60.).clamp(0., (self.tall - view).max(0.));
                self.content.SetOffset(v3(0., -(self.scroll * self.scale).round()))?;
                return self.mark();
            }
            Event::Access { win, id, focus } if win == me => return if focus { self.focus_on(id) } else { self.focus = id; self.press(id) },
            Event::Set { win, id, ref value } if win == me => {
                let Some(State::Range { now, step, .. }) = self.spots.iter().find(|p| p.id == id).map(|p| p.state.clone()) else { return Ok(()) };
                match value { Value::Number(n) => return self.resize(*n as f32), Value::Step(by) => return self.resize((now + step * *by as f64) as f32), _ => {} }
            }
            Event::Combo { win, shortcut } if win == me => match shortcut {
                Some(k) => { self.set.launcher.shortcut = k.to_string(); self.known.problem.clear(); self.record(false)?; self.out.push(Request::Settings(self.set.clone())) }
                None => { self.known.problem = format!("{TRY} Ctrl, Alt or Win together with a letter, a number, Space or F1 to F12."); return self.draw() }
            },
            Event::Key { win, key, with } if win == me => return self.key(key, with),
            _ => {}
        }
        Ok(())
    }
    fn press(&mut self, id: u64) -> Result<()> {
        match self.spots.iter().find(|p| p.id == id && !p.disabled).map(|p| (p.act, p.role)) { Some((_, Role::Slider)) | None => Ok(()), Some((a, _)) => self.act(a) }
    }
    fn key(&mut self, k: Key, with: With) -> Result<()> {
        self.keyboard = true;
        match k {
            Key::Tab => { self.record(false)?; self.tab(with.shift) }
            Key::Escape => self.record(false),
            Key::Enter => self.press(self.focus),
            Key::Left | Key::Up => { let vertical = k == Key::Up && self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider); self.arrow(if vertical { 1 } else if k == Key::Up { -self.columns() } else { -1 }) }
            Key::Right | Key::Down => { let vertical = k == Key::Down && self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider); self.arrow(if vertical { -1 } else if k == Key::Down { self.columns() } else { 1 }) }
            Key::Home if self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider) => self.resize(32.),
            Key::End if self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider) => self.resize(72.),
            _ => self.mark(),
        }
    }
}

const TRY: &str = "Try";
const KNOB: f32 = 9.;

fn title(setup: bool) -> String { if setup { format!("Set up {NAME}") } else { format!("{NAME} Settings") } }

/// Around a picture of the look, and below it for its name.
const FRAME: f32 = 6.;
const CAPTION: f32 = 32.;
/// The size of the picture inside, in pixels.
fn pictured([_, _, w, h]: [f32; 4], s: f32) -> (u32, u32) { (((w - 2. * FRAME) * s).round() as u32, ((h - FRAME - CAPTION) * s).round() as u32) }

enum Paint { Card([f32; 4]), Text { text: String, font: Font, px: f32, area: [f32; 4], align: Align, second: bool }, Warn([f32; 4]), Line([f32; 3]), /** Behind the options of a choice. */ Groove([f32; 4]), /** How far setup has come. */ Dots([f32; 4], usize), Spot(usize, Draw) }
enum Draw { Switch, Option, /** A theme, and whether to show it in light, dark or half of each. */ Look(&'static Look, Mode), /** The ambient screen in the user's theme. */ Ambient(&'static Look, Layout), Friend(Friend), Colour(Option<[u8; 3]>), Slider, Shortcut(String), Button { main: bool } }
struct Painting { parts: Vec<Paint>, tall: f32 }
/// What changes while the pointer moves.
struct Now<'a> { hover: u64, pressed: u64, recording: bool, walls: &'a Walls }

struct Maker<'a> {
    g: &'a Gfx,
    s: f32,
    /// The left and right end of where things go now, which is narrower inside a card.
    x: f32,
    right: f32,
    y: f32,
    row: u64,
    parts: Vec<Paint>,
    /// Where the open card starts, among the parts and on the page.
    card: Option<(usize, f32)>,
    spots: &'a mut Vec<Spot>,
    texts: &'a mut Vec<(Role, String, [f32; 4])>,
}

impl Maker<'_> {
    fn width(&self, t: &str, f: Font, px: f32) -> f32 { self.g.text_width(t, f, px * self.s) / self.s }
    /// Writes text over as many lines as it needs, and moves below it.
    fn say(&mut self, text: &str, font: Font, px: f32, [x, wide]: [f32; 2], second: bool, role: Option<Role>) {
        let (top, line) = (self.y, (px * 1.45).round());
        for l in wrap(self.g, text, font, px * self.s, wide * self.s) {
            self.parts.push(Paint::Text { text: l, font, px, area: [x, self.y, wide + 2., line], align: Align::Left, second });
            self.y += line;
        }
        if let Some(r) = role { self.texts.push((r, text.into(), [x, top, wide, self.y - top])) }
    }
    fn label(&mut self, text: &str, y: f32, high: f32, wide: f32) { self.parts.push(Paint::Text { text: text.into(), font: Font::Bold, px: NORMAL, area: [self.x, y, wide, high], align: Align::Left, second: false }) }
    #[allow(clippy::too_many_arguments)]
    fn spot(&mut self, part: u64, area: [f32; 4], act: Act, label: &str, help: &str, role: Role, state: State, disabled: bool, how: Draw) {
        let id = FIRST + self.row * 20;
        self.spots.push(Spot { id: id + part, group: if role == Role::Button { id + part } else { id }, area, act, label: label.into(), help: help.into(), role, state, disabled });
        self.parts.push(Paint::Spot(self.spots.len() - 1, how));
    }
    /// Starts a row of a card: the next one below the last, or the first of a new card.
    fn begin(&mut self) {
        if self.card.is_some() { self.parts.push(Paint::Line([self.x, self.y, self.right - self.x])); return }
        self.card = Some((self.parts.len(), self.y));
        (self.x, self.right) = (self.x + PAD, self.right - PAD);
    }
    fn end(&mut self) {
        let Some((at, top)) = self.card.take() else { return };
        (self.x, self.right) = (self.x - PAD, self.right + PAD);
        self.parts.insert(at, Paint::Card([self.x, top, self.right - self.x, self.y - top]));
        self.y += 12.;
    }
    /// Words side by side, of which one is chosen. Returns where they end.
    fn options(&mut self, label: &str, options: &[(&str, Act)], chosen: Option<usize>, x: f32, y: f32) -> f32 {
        // Bold is wider, so nothing shifts when the choice moves.
        let widths: Vec<f32> = options.iter().map(|o| (self.width(o.0, Font::Bold, NORMAL) + 24.).round()).collect();
        let all = widths.iter().sum::<f32>();
        self.parts.push(Paint::Groove([x, y, all + 6., 32.]));
        let mut at = x + 3.;
        for (n, ((name, act), w)) in options.iter().zip(widths).enumerate() {
            self.spot(n as u64, [at, y + 3., w, 26.], *act, name, label, Role::RadioButton, State::Chosen(Some(n) == chosen), false, Draw::Option);
            at += w;
        }
        x + all + 6.
    }
}

/// Gives every item its place. Positions are at 100% scaling, across the whole window and down the page.
#[allow(clippy::too_many_arguments)]
fn lay_out(g: &Gfx, s: f32, w: f32, h: f32, items: &[Item], setup: bool, step: Option<usize>, (look, dark): (&'static Look, bool), left: f32, spots: &mut Vec<Spot>, texts: &mut Vec<(Role, String, [f32; 4])>) -> Painting {
    let (edge, wide) = (left + MARGIN, w - 2. * MARGIN);
    let mut m = Maker { g, s, x: edge, right: edge + wide, y: MARGIN, row: 0, parts: vec![], card: None, spots, texts };
    for item in items {
        if !matches!(item, Item::Switch { .. } | Item::Choice { .. } | Item::Colours { .. } | Item::Slider { .. } | Item::Shortcut { .. }) { m.end() } else { m.begin() }
        let (x, right) = (m.x, m.right);
        let inner = right - x;
        match item {
            Item::Title(t) => { m.say(t, Font::Title, 24., [x, inner], false, Some(Role::Heading)); m.y += 10. }
            Item::Text(t) => { m.say(t, Font::Text, NORMAL, [x, inner], true, Some(Role::Label)); m.y += 10. }
            Item::Warning(t) => { m.parts.push(Paint::Warn([x, m.y, 18., 20.])); m.say(t, Font::Text, NORMAL, [x + 26., inner - 26.], false, Some(Role::Label)); m.y += 10. }
            Item::Report(t) => { for l in t.lines() { m.say(l, Font::Text, SMALL, [x + 12., inner - 12.], true, Some(Role::Label)) } m.y += 8. }
            Item::Switch { label, help, on, disabled, act } => {
                let top = m.y;
                m.y += 9.;
                m.say(label, Font::Bold, NORMAL, [x, inner - 64.], false, None);
                m.say(help, Font::Text, SMALL, [x, inner - 64.], true, None);
                m.y += 9.;
                m.spot(0, [x, top, inner, m.y - top], *act, label, help, Role::Switch, State::On(*on), *disabled, Draw::Switch);
                m.row += 1;
            }
            Item::Looks { label, options, chosen, columns } => {
                let gap = if *columns > 4 { 10. } else { 12. };
                let one = (inner - gap * (columns - 1) as f32) / *columns as f32;
                let high = ((one - 2. * FRAME) * 0.56).round() + FRAME + CAPTION;
                for (n, (name, act)) in options.iter().enumerate() {
                    // Themes are shown in the mode that is on.
                    let how = match *act { Act::Mode(m) => Draw::Look(look, m), Act::Theme(id) => Draw::Look(find(id), if dark { Mode::Dark } else { Mode::Light }), Act::AmbientLayout(l) => Draw::Ambient(look, l), Act::Who(f) => Draw::Friend(f), _ => continue };
                    let (column, line) = ((n % columns) as f32, (n / columns) as f32);
                    m.spot(n as u64, [x + column * (one + gap), m.y + line * (high + gap), one, high], *act, name, label, Role::RadioButton, State::Chosen(n == *chosen), false, how);
                }
                m.y += options.len().div_ceil(*columns) as f32 * (high + gap);
                m.row += 1;
            }
            Item::Choice { label, options, chosen } => {
                let need: f32 = options.iter().map(|o| (m.width(o.0, Font::Bold, NORMAL) + 24.).round()).sum::<f32>() + 6.;
                let beside = m.width(label, Font::Bold, NORMAL) + need + 16. <= inner;
                let y = m.y;
                m.label(label, y + 10., 32., inner);
                let at = if beside { y + 10. } else { y + 42. };
                m.options(label, options, Some(*chosen), if beside { right - need } else { x }, at);
                m.y = at + 42.;
                m.row += 1;
            }
            Item::Colours { label, options, chosen } => {
                const DOT: f32 = 28.;
                let y = m.y;
                m.label(label, y + 11., 32., inner);
                let words: Vec<(&str, Act)> = options.iter().filter(|o| o.1.is_none_or(|c| parse_color(c).is_none())).map(|o| (o.0, Act::Accent(o.1))).collect();
                let dots = &options[words.len()..];
                let mut at = right - dots.len() as f32 * DOT + 2.;
                let wide = words.iter().map(|o| (m.width(o.0, Font::Bold, NORMAL) + 24.).round()).sum::<f32>() + 6.;
                m.options(label, &words, *chosen, at - 12. - wide, y + 11.);
                for (n, (name, colour)) in dots.iter().enumerate() {
                    let n = n + words.len();
                    m.spot(n as u64, [at, y + 13., DOT, DOT], Act::Accent(*colour), name, label, Role::RadioButton, State::Chosen(Some(n) == *chosen), false, Draw::Colour(colour.and_then(parse_color)));
                    at += DOT;
                }
                m.y += 54.;
                m.row += 1;
            }
            Item::Slider { label, now, min, max, step } => {
                let (y, shown) = (m.y, format!("{now:.0} px"));
                m.label(label, y + 8., 34., 120.);
                m.parts.push(Paint::Text { text: shown.clone(), font: Font::Text, px: NORMAL, area: [right - 50., y + 8., 50., 34.], align: Align::Right, second: true });
                m.spot(0, [x + 130., y + 8., inner - 190., 34.], Act::Size(*now), label, "", Role::Slider, State::Range { now: *now as f64, min: *min as f64, max: *max as f64, step: *step as f64, shown }, false, Draw::Slider);
                m.y += 50.;
                m.row += 1;
            }
            Item::Shortcut { label, now, recording } => {
                let y = m.y;
                let text = if *recording { "Press the keys now".to_string() } else { now.clone() };
                let wn = (m.width(&text, Font::Bold, NORMAL) + 32.).max(150.);
                m.label(label, y + 10., 34., inner - wn - 12.);
                m.spot(0, [right - wn, y + 10., wn, 34.], Act::Record, &format!("{label}, {text}"), "Press to choose different keys", Role::Button, State::None, false, Draw::Shortcut(text));
                m.y += 54.;
                m.row += 1;
            }
            Item::Buttons(all) => {
                m.y += 2.;
                // In setup, the ones that go on sit at the bottom right, with the way out on the left.
                let foot = setup && all.iter().any(|b| b.1 == Act::Next);
                if foot { m.y = m.y.max(h - 36. - MARGIN) }
                let widths: Vec<f32> = all.iter().map(|b| (m.width(b.0, Font::Bold, NORMAL) + 32.).max(if foot { 88. } else { 0. })).collect();
                let mut at = if foot { right - widths.iter().sum::<f32>() - 8. * (all.len() - 1) as f32 } else { x };
                if let Some(n) = step && foot { m.parts.push(Paint::Dots([x, m.y, inner, 36.], n)) }
                for (n, ((name, act), wn)) in all.iter().zip(&widths).enumerate() {
                    let here = if *act == Act::Skip { x } else { at };
                    m.spot(n as u64, [here, m.y, *wn, 36.], *act, name, "", Role::Button, State::None, false, Draw::Button { main: *act == Act::Next });
                    at += wn + 8.;
                }
                m.y += 44.;
                m.row += 1;
            }
        }
    }
    m.end();
    // The space below the last item is the page's own margin.
    Painting { tall: (m.y - 8. + MARGIN).max(h), parts: m.parts }
}

/// A small picture of the desktop in this look, drawn over its wallpaper.
fn desk(c: &Canvas, [x, y, w, h]: [f32; 4], look: &Look, dark: bool, accent: Rgba) -> Result<()> {
    let shade = if dark { &look.dark } else { &look.light };
    let glass = shade.mix.tint();
    let glass = [glass[0], glass[1], glass[2], 0.8];
    let (k, high) = (w / 100., w / 26.);
    for area in [[x + 2. * k, y + 2. * k, 14. * k, high], [x + 78. * k, y + 2. * k, 20. * k, high]] { c.fill(area, high * 0.4, glass)? }
    let (dw, dh) = (31. * k, 8. * k);
    let (dx, dy) = (x + (w - dw) / 2., y + h - dh - 2.5 * k);
    // Tide's dock has corners of 22.
    c.fill([dx, dy, dw, dh], dh * 0.36 * (look.radius.large / 22.).min(1.3), glass)?;
    let colours = [[0.96, 0.69, 0.2, 1.], [0.15, 0.39, 0.92, 1.], [0.88, 0.2, 0.42, 1.], [0.18, 0.62, 0.45, 1.], accent];
    for (i, ink) in colours.into_iter().enumerate() { c.fill([dx + (2.8 + i as f32 * 5.4) * k, dy + 2. * k, 4. * k, 4. * k], 1.1 * k, ink)? }
    Ok(())
}

/// A small picture of the ambient screen, drawn over its wallpaper.
fn ambient(c: &Canvas, [x, y, w, h]: [f32; 4], how: Layout, accent: Rgba) -> Result<()> {
    let k = w / 192.;
    let white = |a: f32| [1., 1., 1., a];
    let bar = |[l, t, wide]: [f32; 3], a: f32| c.fill([x + l * k, y + t * k, wide * k, 3.4 * k], 1.7 * k, white(a));
    match how {
        Layout::Scene => {
            c.text("9:41", Font::Thin, 27. * k, [x + 11. * k, y + h - 55. * k, w, 36. * k], Align::Left, white(1.))?;
            bar([12., h / k - 20., 38.], 0.9)?;
            for l in [12., 40., 68.] { bar([l, h / k - 11., 22.], 0.55)? }
        }
        Layout::Board => {
            c.text("9:41", Font::Thin, 22. * k, [x + 10. * k, y + 5. * k, w, 30. * k], Align::Left, white(1.))?;
            bar([11., 35., 32.], 0.9)?;
            let card = |[l, t, w, h]: [f32; 4]| c.fill([x + l * k, y + t * k, w * k, h * k], 4. * k, [0.04, 0.05, 0.08, 0.72]);
            let bottom = h / k - 8.;
            for a in [[140., 8., 44., 43.], [140., 56., 44., bottom - 56.], [10., bottom - 23., 60., 23.], [74., bottom - 23., 62., 23.]] { card(a)? }
            for i in 0..12 { c.fill([x + (146. + (i % 4) as f32 * 9.) * k, y + (17. + (i / 4) as f32 * 10.) * k, 4. * k, 4. * k], 2. * k, if i == 6 { accent } else { white(0.5) })? }
            let d = (bottom - 56. - 10.).min(34.);
            c.ring([x + (162. - d / 2.) * k, y + (56. + (bottom - 56. - d) / 2.) * k, d * k, d * k], 3.4 * k, 0.79, accent)?;
            c.fill([x + 14. * k, y + (bottom - 19.) * k, 15. * k, 15. * k], 3. * k, accent)?;
            for (l, t, w) in [(34., 17., 26.), (34., 10., 18.), (80., 17., 40.), (80., 10., 30.)] { bar([l, bottom - t, w], 0.7)? }
        }
        Layout::Night => {
            let d = h * 0.56;
            let (l, t) = (x + (w - d) / 2., y + (h - d) / 2. - 4. * k);
            for i in 1..5 { let e = i as f32 * 2.2 * k; c.stroke([l - e, t - e, d + 2. * e, d + 2. * e], 1000., 2.4 * k, [accent[0], accent[1], accent[2], 0.26 / i as f32])? }
            c.stroke([l, t, d, d], 1000., 1.4 * k, accent)?;
            c.text("9:41", Font::Thin, 15. * k, [l, t, d, d], Align::Center, white(0.95))?;
            for i in 0..3 { bar([68. + i as f32 * 20., h / k - 11., 15.], 0.35)? }
        }
    }
    Ok(())
}

impl Painting {
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, c: &Canvas, t: &Theme, s: f32, left: f32, spots: &[Spot], now: &Now) -> Result<()> {
        // Pages are drawn from their own left edge.
        let px = |[x, y, w, h]: [f32; 4]| [(x - left) * s, y * s, w * s, h * s];
        let r = t.radius.small * s;
        for p in &self.parts {
            match p {
                Paint::Card(area) => {
                    let a = px(*area).map(f32::round);
                    if !t.contrast { c.fill(a, t.radius.card * s, t.card)? }
                    outline(c, a, t.radius.card * s, s.round(), t.line)?
                }
                Paint::Text { text, font, px: size, area, align, second } => c.text(text, *font, size * s, px(*area), *align, if *second { t.text2 } else { t.text })?,
                Paint::Warn(area) => c.text("\u{E7BA}", Font::Icon, 16. * s, px(*area), Align::Left, t.text)?,
                Paint::Line([x, y, w]) => { let [x, y, w, _] = px([*x, *y, *w, 0.]); c.fill([x, y.round(), w, s.round()], 0., t.line)? }
                Paint::Groove(area) => soft(c, t, px(*area), r + 2. * s, t.fill, s)?,
                Paint::Dots(area, n) => {
                    let [x, y, w, h] = px(*area);
                    let (d, long, gap) = (6. * s, 18. * s, 7. * s);
                    let mut at = x + (w - (STEPS - 1) as f32 * (d + gap) - long) / 2.;
                    for i in 0..STEPS {
                        let wide = if i == *n { long } else { d };
                        c.fill([at, y + (h - d) / 2., wide, d], d / 2., if i == *n { t.accent } else { [t.text2[0], t.text2[1], t.text2[2], if t.contrast { 1. } else { 0.35 }] })?;
                        at += wide + gap;
                    }
                }
                Paint::Spot(i, how) => {
                    let p = &spots[*i];
                    let (a, over, down) = (px(p.area), now.hover == p.id, now.pressed == p.id);
                    let [x, y, w, h] = a;
                    let ghost = |c: Rgba| if p.disabled { [c[0], c[1], c[2], c[3] * 0.45] } else { c };
                    let on = matches!(p.state, State::On(true) | State::Chosen(true));
                    match how {
                        Draw::Switch => {
                            let (pw, ph) = (42. * s, 22. * s);
                            let (px, py) = (x + w - pw, y + (h - ph) / 2.);
                            if on { c.fill([px, py, pw, ph], ph / 2., ghost(t.accent))? } else { outline(c, [px, py, pw, ph], ph / 2., 1.5 * s, ghost(t.text2))? }
                            let d = if over { 16. } else { 14. } * s;
                            let from = (ph - d) / 2.;
                            c.fill([if on { px + pw - d - from } else { px + from }, py + from, d, d], d / 2., ghost(if on { t.on_accent } else { t.text2 }))?;
                        }
                        Draw::Option => {
                            if on {
                                let paper = if t.contrast { t.accent } else if t.dark { [1., 1., 1., 0.16] } else { [1.; 4] };
                                if !t.contrast && !t.dark { c.fill([x, y + s, w, h], r - s, [0., 0., 0., 0.10])? }
                                c.fill(a, r - s, paper)?
                            } else if over { lit(c, t, a, r - s, down, s)? }
                            c.text(&p.label, if on { Font::Bold } else { Font::Text }, NORMAL * s, a, Align::Center, if on && t.contrast { t.on_accent } else { t.text })?;
                        }
                        Draw::Look(look, mode) => {
                            let ra = t.radius.medium * s;
                            if on { outline(c, a, ra, 2. * s, t.accent)? } else { outline(c, a, ra, if over { 2. } else { 1. } * s, if over { t.text2 } else { t.line })? }
                            let size = pictured(p.area, s);
                            let (pw, ph) = (size.0 as f32, size.1 as f32);
                            let at = [(x + FRAME * s).round(), (y + FRAME * s).round()];
                            let one = |c: &Canvas, dark: bool| {
                                let (round, shade) = ((ra - FRAME * s * 0.6).max(0.), if dark { &look.dark } else { &look.light });
                                // Until its picture is there, the colour of its panels stands in.
                                let full = |c: [u8; 3]| { let [r, g, b] = c.map(|v| v as f32 / 255.); [r, g, b, 1.] };
                                match now.walls.get(&(look.id, dark, size)).filter(|w| !w.is_empty()) { Some(w) => c.photo(w, size, at, round)?, None => c.fill([at[0], at[1], pw, ph], round, full(shade.solid))? }
                                // Each theme in the list has its own accent. The chosen one has the user's.
                                let accent = if matches!(p.act, Act::Theme(_)) { full(shade.accent) } else { t.accent };
                                desk(c, [at[0], at[1], pw, ph], look, dark, accent)
                            };
                            one(c, *mode == Mode::Dark)?;
                            if *mode == Mode::Auto { c.within([at[0] + (pw / 2.).round(), at[1], pw, ph], |c| one(c, true))? }
                            c.text(&p.label, Font::Bold, NORMAL * s, [x, y + h - CAPTION * s, w, CAPTION * s], Align::Center, t.text)?;
                        }
                        Draw::Ambient(..) | Draw::Friend(_) => {
                            let ra = t.radius.medium * s;
                            if on { outline(c, a, ra, 2. * s, t.accent)? } else { outline(c, a, ra, if over { 2. } else { 1. } * s, if over { t.text2 } else { t.line })? }
                            let size = pictured(p.area, s);
                            let (pw, ph, round) = (size.0 as f32, size.1 as f32, (ra - FRAME * s * 0.6).max(0.));
                            let at = [(x + FRAME * s).round(), (y + FRAME * s).round()];
                            match how {
                                Draw::Ambient(look, layout) => {
                                    c.fill([at[0], at[1], pw, ph], round, [0., 0., 0., 1.])?;
                                    if let Some(w) = now.walls.get(&(look.id, true, size)).filter(|w| !w.is_empty() && *layout != Layout::Night) { c.photo(w, size, at, round)? }
                                    let [r, g, b] = look.dark.accent.map(|v| v as f32 / 255.);
                                    ambient(c, [at[0], at[1], pw, ph], *layout, if t.contrast { t.accent } else { [r, g, b, 1.] })?
                                }
                                Draw::Friend(who) => {
                                    c.fill([at[0], at[1], pw, ph], round, if t.contrast { t.solid } else { t.fill })?;
                                    // Without the room for what it holds.
                                    let k = ph / 226.;
                                    c.at([at[0] + pw / 2. + (friend::PAGE[0] - 104.) * k, at[1] + (friend::PAGE[1] + 14.) * k], |c| friend::page(c, k, |c| friend::whole(c, *who, &friend::Paints::of(t), Mood::Watches, 0.8, if over { [0., -0.9] } else { [0.5, 0.3] }, "")))?
                                }
                                _ => {}
                            }
                            c.text(&p.label, Font::Bold, NORMAL * s, [x, y + h - CAPTION * s, w, CAPTION * s], Align::Center, t.text)?;
                        }
                        Draw::Colour(rgb) => {
                            let [r, gr, b] = rgb.unwrap_or_default().map(|v| v as f32 / 255.);
                            let pad = if on || !over { 4. } else { 3. } * s;
                            c.fill([x + pad, y + pad, w - 2. * pad, h - 2. * pad], h / 2., [r, gr, b, 1.])?;
                            if on { outline(c, a, h / 2., 2. * s, t.text)?; c.text("\u{E73E}", Font::Icon, 10. * s, a, Align::Center, [1.; 4])? }
                        }
                        Draw::Slider => {
                            let State::Range { now, min, max, .. } = p.state else { continue };
                            let (mid, k) = (y + h / 2., KNOB * s);
                            let at = x + k + (w - 2. * k) * ((now - min) / (max - min)) as f32;
                            soft(c, t, [x, mid - 3. * s, w, 6. * s], 3. * s, t.press, s)?;
                            c.fill([x, mid - 3. * s, at - x, 6. * s], 3. * s, t.accent)?;
                            let k = if over { k + s } else { k };
                            c.fill([at - k, mid - k, 2. * k, 2. * k], k, t.accent)?;
                            c.fill([at - k * 0.42, mid - k * 0.42, 0.84 * k, 0.84 * k], k, t.on_accent)?;
                        }
                        Draw::Shortcut(text) => {
                            soft(c, t, a, r, if down { t.press } else { t.fill }, s)?;
                            if now.recording || over { outline(c, a, r, 2. * s, if now.recording { t.accent } else { t.text2 })? }
                            c.text(text, Font::Bold, NORMAL * s, a, Align::Center, t.text)?;
                        }
                        Draw::Button { main } => {
                            if *main { c.fill(a, r, if down { [t.accent[0], t.accent[1], t.accent[2], 0.85] } else { t.accent })? } else { soft(c, t, a, r, if down || over { t.press } else { t.fill }, s)? }
                            if over && (*main || t.contrast) { outline(c, a, r, 1.5 * s, if *main { t.on_accent } else { t.text2 })? }
                            c.text(&p.label, Font::Bold, NORMAL * s, a, Align::Center, if *main { t.on_accent } else { t.text })?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod leaks {
    use super::*;
    use platform::window::start;

    /// Lets Windows finish what was started.
    fn settle(control: WinId, ms: u32) { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) }
    /// Private memory of this process, in KB.
    fn memory() -> i64 {
        let ask = format!("(Get-Process -Id {}).PrivateMemorySize64 / 1KB", std::process::id());
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap() as i64
    }

    /// Works with windows that are never shown, and checks that memory levels off. Swings of a few MB are normal.
    /// Takes about a minute: cargo test --profile fast -p settings leaks -- --ignored --nocapture
    #[test]
    #[ignore]
    fn memory_levels_off() {
        let session = start().unwrap().expect("another copy is running");
        let (g, control) = (Rc::new(Gfx::new().unwrap()), session.id());
        let theme = Theme::new(&platform::theme::read(), &Settings::default());
        let m = platform::shell::monitors()[0];
        let surface = Surface::new(Kind::Window, "Leak test").unwrap();
        let (scene, sprite) = (g.scene(&surface).unwrap(), g.comp.CreateSpriteVisual().unwrap());
        scene.root.Children().unwrap().InsertAtTop(&sprite).unwrap();
        let redraw = || sprite.SetBrush(&g.draw(700., 700., |c| (0..12).try_for_each(|i| c.text("Some words to draw", Font::Text, 17.5, [0., i as f32 * 40., 700., 40.], Align::Left, [1.; 4]))).unwrap()).unwrap();
        // Each one replaces the last before Windows has shown it.
        let burst = || for _ in 0..7 { redraw() };
        // Opens Settings, visits every page with time for each to be shown, and closes it.
        let worker = Worker::start(&std::env::temp_dir().join(format!("shell-leaks-{}", std::process::id())));
        let visit = || {
            let mut w = Window::build(g.clone(), worker.clone(), control, theme.clone(), Settings::default(), m, Start::Page(Page::General), Known::default()).unwrap();
            for p in PAGES {
                settle(control, 15);
                w.act(Act::Go(p.0)).unwrap();
                let made: Vec<_> = w.walls.keys().map(|k| (*k, platform::picture::of_theme(&find(k.0).wall, k.1, k.2).unwrap())).collect();
                if !made.is_empty() { w.handle(&Event::Scenes(made)).unwrap() }
            }
            settle(control, 15);
        };
        let rush = || {
            let mut w = Window::build(g.clone(), worker.clone(), control, theme.clone(), Settings::default(), m, Start::Page(Page::General), Known::default()).unwrap();
            for p in PAGES { w.act(Act::Go(p.0)).unwrap() }
        };
        // Rounds per reading, and the growth in KB that is too much. Closing unshown windows swings the most.
        // Every visit shows the themes' pictures, almost 1 MB at 125%, so keeping them would add 57 MB. Over 375 visits the readings went up and down by 15 MB or more, and levelled off.
        let kinds: [(&str, &dyn Fn(), usize, i64); 4] = [("redrawing once", &redraw, 20, 4_000), ("redrawing in bursts", &burst, 20, 4_000), ("opening and closing Settings", &visit, 15, 8_000), ("closing it before it is shown", &rush, 5, 60_000)];
        let mut grew = vec![];
        for (name, make, rounds, limit) in kinds {
            let at: Vec<i64> = (0..9).map(|_| {
                for _ in 0..rounds { make(); settle(control, 15) }
                settle(control, 300);
                memory()
            }).collect();
            // The lowest readings show what is really kept. The first is only warming up.
            let by = at[5..].iter().min().unwrap() - at[1..5].iter().min().unwrap();
            println!("{name}: {by} KB more after {} further rounds ({at:?} KB)", rounds * 4);
            if by > limit { grew.push(name) }
        }
        assert!(grew.is_empty(), "memory keeps growing while {grew:?}");
    }
}

#[cfg(test)]
mod look {
    use super::*;
    use platform::gfx::Gfx;

    /// Draws the first run's step about the taskbar into `target/pictures`, and checks that it fits. `tests::pictures` calls this, as only one test at a time can be the running copy.
    pub fn taskbar_step(g: &Gfx) {
        let (s, (w, h)) = (1.5, SETUP);
        let (wide, high) = ((w * s) as u32, (h * s) as u32);
        let mut all = vec![];
        let kinds = [(true, true), (false, true), (true, false)];
        for (dark, flashes) in kinds {
            let set = Settings { hide_taskbar: true, ..Settings::default() };
            let known = Known { flashes, ..Known::default() };
            let items = Facts { set: &set, startup: None, recording: false, known: &known }.step(5);
            let (mut spots, mut texts) = (vec![], vec![]);
            let paint = lay_out(g, s, w, h, &items, true, Some(5), (find(&set.theme), dark), 0., &mut spots, &mut texts);
            assert_eq!(paint.tall, h, "it has to be scrolled, flashing {flashes}");
            let next = spots.iter().find(|p| p.act == Act::Next).unwrap().area;
            assert!(spots.iter().filter(|p| !matches!(p.act, Act::Next | Act::Back | Act::Skip)).all(|p| p.area[1] + p.area[3] <= next[1]), "something reaches the buttons at the bottom");
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Default::default());
            let now = Now { hover: 0, pressed: 0, recording: false, walls: &Walls::new() };
            all.extend(g.pixels(wide, high, |c| { c.fill([0., 0., wide as f32, high as f32], 0., t.solid)?; paint.draw(c, &t, s, 0., &spots, &now) }).unwrap());
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = b"BM".to_vec();
        for v in [54 + all.len() as u32, 0, 54, 40, wide, (kinds.len() as i32 * high as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(all);
        std::fs::write(dir.join("setup-taskbar.bmp"), f).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::theme::System;
    use platform::window::start;

    /// Draws the pages about the look into `target/pictures`, without a window: cargo test --profile fast -p settings pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures() {
        let _session = start().unwrap().expect("another copy is running");
        let (g, s) = (Gfx::new().unwrap(), 1.5);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        look::taskbar_step(&g);
        for (theme, dark) in [("tide", false), ("tokyo-night", true), ("phosphor", true), ("blossom", false)] {
            let mut set = Settings { theme: theme.into(), ..Settings::default() };
            (set.ambient.enabled, set.companion.enabled) = (true, true);
            let t = Theme::new(&System { dark, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None }, &set);
            let (known, store) = (Known::default(), Known { store: true, ..Known::default() });
            let facts = Facts { set: &set, startup: None, recording: false, known: &known };
            let about = Facts { known: &store, ..facts }.page(Page::About);
            for (name, items, step, (w, h)) in [("About-store", about, None, (WIDE - SIDE, HIGH)), ("Appearance", facts.page(Page::Appearance), None, (WIDE - SIDE, HIGH)), ("Ambient", facts.page(Page::Ambient), None, (WIDE - SIDE, HIGH)), ("Companion", facts.page(Page::Companion), None, (WIDE - SIDE, HIGH)), ("setup-theme", facts.step(1), Some(1), SETUP), ("setup-look", facts.step(2), Some(2), SETUP), ("setup-pieces", facts.step(pages::PIECES), Some(pages::PIECES), SETUP)] {
                let (mut spots, mut texts) = (vec![], vec![]);
                let page = lay_out(&g, s, w, h, &items, step.is_some(), step, (find(theme), dark), 0., &mut spots, &mut texts);
                // Without scrolling, the buttons of setup would be out of sight.
                if step.is_some() { assert!(page.tall <= h, "{name} is {} high", page.tall) }
                let mut walls = Walls::new();
                for p in &page.parts {
                    let Paint::Spot(i, Draw::Look(l, _) | Draw::Ambient(l, _)) = p else { continue };
                    let size = pictured(spots[*i].area, s);
                    for dark in [false, true] { walls.insert((l.id, dark, size), platform::picture::of_theme(&l.wall, dark, size).unwrap()); }
                }
                let now = Now { hover: 0, pressed: 0, recording: false, walls: &walls };
                let size = ((w * s) as u32, (page.tall * s) as u32);
                let px = g.pixels(size.0, size.1, |c| { c.fill([0., 0., size.0 as f32, size.1 as f32], 0., t.solid)?; page.draw(c, &t, s, 0., &spots, &now) }).unwrap();
                std::fs::write(dir.join(format!("settings-{name}-{theme}.jpg")), platform::picture::jpeg(&px, size).unwrap()).unwrap();
            }
        }
    }
    #[test]
    fn every_theme_has_a_place_of_its_own() {
        let Some(_session) = start().unwrap() else { return println!("skipped: another copy is running") };
        let g = Gfx::new().unwrap();
        for (setup, columns) in [(false, 4), (true, 6)] {
            let (set, known) = (Settings::default(), Known::default());
            let facts = Facts { set: &set, startup: None, recording: false, known: &known };
            let items = if setup { facts.step(1) } else { facts.page(Page::Appearance) };
            let (mut spots, mut texts) = (vec![], vec![]);
            lay_out(&g, 1., 596., 600., &items, setup, None, (find("tide"), false), 0., &mut spots, &mut texts);
            let all: Vec<&Spot> = spots.iter().filter(|p| matches!(p.act, Act::Theme(_))).collect();
            assert_eq!(all.len(), ui::themes::LOOKS.len());
            assert_eq!(all.iter().filter(|p| p.area[1] == all[0].area[1]).count(), columns);
            let mut ids: Vec<u64> = spots.iter().map(|p| p.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), spots.len(), "two controls have the same number");
        }
    }
}
