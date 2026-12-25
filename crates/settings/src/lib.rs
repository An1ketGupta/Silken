//! The settings window and the first-run questions. Built when opened, and gone when closed.
#![forbid(unsafe_code)]
mod pages;

use pages::{ASKING, Act, Facts, Item, PAGES, STEPS, apply};
pub use pages::{Known, Page};
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba, Scene};
use platform::shell::Monitor;
use platform::startup::Startup;
use platform::window::{Keys, Kind, Surface, cancel_timer, timer};
use platform::{Event, Interface, Key, Rect, Result, Value, WinId, With};
use shell_core::edit::Line;
use shell_core::product::NAME;
use shell_core::settings::{Settings, parse_color};
use std::rc::Rc;
use ui::Theme;
use ui::motion::{blink, v2, v3};
use ui::text::{edit, wrap};

/// Resizing the dock moves other windows, so wait until the slider rests.
pub const TIMER_APPLY: usize = 30;

const SIDE: f32 = 190.;
const WIDE: f32 = 760.;
const HIGH: f32 = 560.;
const SETUP: (f32, f32) = (600., 430.);
const MARGIN: f32 = 24.;
const SMALL: f32 = 12.;
const NORMAL: f32 = 14.;

pub enum Request {
    Settings(Settings),
    Startup(bool),
    StartupApps,
    /// Free our shortcuts while a new one is being chosen, or take them again.
    Recording(bool),
    Forget,
    /// The questions were answered or skipped.
    Welcomed,
    Exit,
    Close,
    /// Use this key.
    Activate(String),
    Deactivate,
    CopyKey,
    Buy,
    EmailReport,
    CopyReport,
    DeleteReport,
    /// Show the licences of the parts others wrote.
    Licences,
    /// Open this page of the website.
    Site(&'static str),
}

/// What the window opens with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start { Page(Page), Setup, /** The trial is over, and nothing else is on screen. */ Ended }

/// Something that can be pressed. Those with the same `group` act as one stop for Tab.
struct Spot { id: u64, group: u64, area: [f32; 4], act: Act, label: String, help: String, role: Role, state: State, disabled: bool }

pub struct Window {
    g: Rc<Gfx>,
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
    /// The trial is over. Closing the window then exits.
    ended: bool,
    recording: bool,
    /// The text field, how far its text is shifted, and its cursor.
    line: Line,
    shift: f32,
    caret: SpriteVisual,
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
    out: Vec<Request>,
}

fn inside([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
/// Content controls are numbered from here, 20 to a row. The pages in the side list come first.
const FIRST: u64 = 100;

impl Window {
    pub fn open(g: Rc<Gfx>, control: WinId, theme: Theme, set: Settings, monitor: Monitor, start: Start, known: Known) -> Result<Self> {
        let w = Self::build(g, control, theme, set, monitor, start, known)?;
        w.surface.show(true);
        w.surface.activate();
        Ok(w)
    }
    /// Everything but showing it.
    fn build(g: Rc<Gfx>, control: WinId, theme: Theme, set: Settings, monitor: Monitor, start: Start, known: Known) -> Result<Self> {
        let surface = Surface::new(Kind::Window, &title(start == Start::Setup, start == Start::Ended))?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let sprite = || g.comp.CreateSpriteVisual();
        let (back, side, view, content, ring, caret) = (sprite()?, sprite()?, g.comp.CreateContainerVisual()?, sprite()?, sprite()?, sprite()?);
        back.SetRelativeSizeAdjustment(v2(1., 1.))?;
        view.SetClip(&g.comp.CreateInsetClip()?)?;
        view.Children()?.InsertAtTop(&content)?;
        content.Children()?.InsertAtTop(&caret)?;
        for v in [&back, &side] { scene.root.Children()?.InsertAtTop(v)? }
        scene.root.Children()?.InsertAtTop(&view)?;
        scene.root.Children()?.InsertAtTop(&ring)?;
        let mut w = Self {
            g, control, access, _scene: scene, surface, back, side, view, content, ring, theme, scale: monitor.scale, set, startup: None, known, page: if let Start::Page(p) = start { p } else { Page::General }, step: (start == Start::Setup).then_some(0), ended: start == Start::Ended, recording: false,
            line: Line::default(), shift: 0., caret,
            spots: vec![], texts: vec![], focus: 0, keyboard: false, hover: 0, pressed: 0, scroll: 0., tall: 0., pending: false, out: vec![],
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
        // The key did its job.
        if self.known.licence.key != known.licence.key { self.line.clear() }
        (self.theme, self.set, self.known) = (theme, set, known);
        if self.pending { self.set.dock.size = size }
        self.draw()
    }

    /// Only a page, without the list at the side.
    fn plain(&self) -> bool { self.step.is_some() || self.ended }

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
        let facts = Facts { set: &self.set, startup: self.startup, recording: self.recording, known: &self.known, line: &self.line };
        let items = match self.step { _ if self.ended => facts.ended(), Some(n) => facts.step(n), None => facts.page(self.page) };
        let [left, _, w, h] = self.viewport();
        let (mut spots, mut texts) = (vec![], vec![]);

        if !self.plain() {
            for (i, (page, name, _)) in PAGES.iter().enumerate() {
                spots.push(Spot { id: i as u64 + 1, group: 1, area: [10., 16. + i as f32 * 40., SIDE - 20., 36.], act: Act::Go(*page), label: name.to_string(), help: String::new(), role: Role::Tab, state: State::Chosen(*page == self.page), disabled: false });
            }
            self.side.SetSize(v2(SIDE * s, h * s))?;
            let hover = self.hover;
            self.side.SetBrush(&g.draw(SIDE * s, h * s, |c| {
                for (spot, (page, name, icon)) in spots.iter().zip(PAGES) {
                    let [x, y, w, h] = spot.area.map(|v| v * s);
                    let on = page == self.page;
                    if on { c.fill([x, y, w, h], 8. * s, t.accent)? } else if hover == spot.id { soft(c, &t, [x, y, w, h], 8. * s, s)? }
                    let ink = if on { t.on_accent } else { t.text };
                    c.text(icon, Font::Icon, 16. * s, [x + 12. * s, y, 20. * s, h], Align::Left, ink)?;
                    c.text(name, if on { Font::Bold } else { Font::Text }, NORMAL * s, [x + 42. * s, y, w - 50. * s, h], Align::Left, ink)?;
                }
                c.fill([SIDE * s - 1., 0., 1., h * s], 0., t.fill)
            })?)?;
        }
        self.side.SetIsVisible(!self.plain())?;

        let paint = lay_out(&g, s, w, h, &items, self.plain(), left, &mut spots, &mut texts);
        self.tall = paint.tall;
        self.scroll = self.scroll.clamp(0., (self.tall - h).max(0.));
        self.view.SetOffset(v3((left * s).round(), 0.))?;
        self.view.SetSize(v2(w * s, h * s))?;
        self.content.SetOffset(v3(0., -(self.scroll * s).round()))?;
        self.content.SetSize(v2(w * s, self.tall * s))?;
        if let Some(p) = spots.iter().find(|p| p.act == Act::Field) {
            let ([x, y, wide, high], px) = (p.area, NORMAL * s);
            let (wide, caret) = ((wide - 2. * INSET) * s, g.text_at(self.line.text(), Font::Text, px, self.line.cursor()));
            // Keep the cursor in view when the text is longer than the field.
            self.shift = self.shift.min(caret).max(caret - wide);
            if g.text_width(self.line.text(), Font::Text, px) <= wide { self.shift = 0. }
            let at = ((x - left + INSET) * s + caret - self.shift, (y + 8.) * s);
            self.caret.SetOffset(v3(at.0.round(), at.1.round()))?;
            self.caret.SetSize(v2((1.5 * s).max(1.).round(), ((high - 16.) * s).round()))?;
            self.caret.SetBrush(&g.solid(t.text)?)?;
            blink(&g.comp, &self.caret.cast()?, t.animate)?;
        }
        let (hover, recording, shift) = (self.hover, self.recording, self.shift);
        self.content.SetBrush(&g.draw(w * s, self.tall * s, |c| paint.draw(&g, c, &t, s, left, &spots, hover, recording, shift))?)?;
        (self.spots, self.texts) = (spots, texts);
        self.mark()
    }

    /// Shows the keyboard focus and tells screen readers about everything.
    fn mark(&mut self) -> Result<()> {
        let s = self.scale;
        let at = self.spots.iter().find(|x| x.id == self.focus).map(|x| self.shown(x));
        let typing = self.typing();
        if !self.recording { self.surface.keys(if typing { Keys::Typing } else { Keys::Moving }) }
        self.caret.SetIsVisible(typing)?;
        if let (true, Some([x, y, ..])) = (typing, at) { self.surface.typing_at(((x + INSET) * s) as i32, ((y + 8.) * s) as i32) }
        self.ring.SetIsVisible(self.keyboard && at.is_some())?;
        if let Some([x, y, w, h]) = at {
            let (w, h) = ((w + 8.) * s, (h + 8.) * s);
            self.ring.SetOffset(v3((x - 4.) * s, (y - 4.) * s))?;
            self.ring.SetSize(v2(w, h))?;
            let ink = self.theme.text;
            self.ring.SetBrush(&self.g.draw(w, h, |c| c.stroke([s, s, w - 2. * s, h - 2. * s], 10. * s, 2. * s, ink))?)?;
        }
        let px = |[x, y, w, h]: [f32; 4]| Rect::new((x * s) as i32, (y * s) as i32, ((x + w) * s) as i32, ((y + h) * s) as i32);
        let mut c = vec![];
        for (i, (role, text, area)) in self.texts.iter().enumerate() {
            let [x, y, w, h] = *area;
            let k = Control::new(5000 + i as u64, text.clone(), *role, px([x, y - self.scroll, w, h]));
            c.push(if [&self.known.problem, &self.known.licence.message].contains(&text) || text == ASKING { k.state(State::Live) } else { k });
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
        self.access.set(&title(self.step.is_some(), self.ended), Role::Window, &c, if self.spots.iter().any(|x| x.id == self.focus) { self.focus } else { 0 });
        Ok(())
    }
    fn shown(&self, x: &Spot) -> [f32; 4] { let [a, b, c, d] = x.area; [a, if x.id >= FIRST { b - self.scroll } else { b }, c, d] }

    /// Whether the keyboard is in the text field.
    fn typing(&self) -> bool { self.spots.iter().any(|p| p.id == self.focus && p.act == Act::Field) }
    /// Moves the text cursor to the pointer.
    fn point(&mut self, x: i32, select: bool) -> Result<()> {
        let Some(p) = self.spots.iter().find(|p| p.act == Act::Field) else { return Ok(()) };
        let to = x as f32 - (p.area[0] + INSET) * self.scale + self.shift;
        self.line.go_to(self.g.text_hit(self.line.text(), Font::Text, NORMAL * self.scale, to), select);
        self.draw()
    }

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
        let (id, act) = same[(i + by).rem_euclid(same.len() as i32) as usize];
        self.focus = id;
        self.act(act)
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
        if p.act == Act::Field { return self.point(x, true) }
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
            Act::StartupApps => self.out.push(Request::StartupApps),
            Act::Forget => self.out.push(Request::Forget),
            Act::Setup => { self.step = Some(0); self.focus = 0; self.scroll = 0. }
            Act::Exit => self.out.push(Request::Exit),
            Act::Skip => self.finish(),
            Act::Activate => self.out.push(Request::Activate(self.line.text().into())),
            Act::Deactivate => self.out.push(Request::Deactivate),
            Act::CopyKey => self.out.push(Request::CopyKey),
            Act::Buy => self.out.push(Request::Buy),
            Act::EmailReport => self.out.push(Request::EmailReport),
            Act::CopyReport => self.out.push(Request::CopyReport),
            Act::DeleteReport => self.out.push(Request::DeleteReport),
            Act::Licences => self.out.push(Request::Licences),
            Act::Site(p) => self.out.push(Request::Site(p)),
            Act::Back | Act::Next => {
                let n = self.step.unwrap_or(0);
                if a == Act::Next && n + 1 >= STEPS { self.finish(); return Ok(()) }
                self.step = Some(if a == Act::Next { n + 1 } else { n.saturating_sub(1) });
                (self.scroll, self.focus) = (0., 0);
            }
            _ => {}
        }
        self.draw()?;
        self.focus_next()
    }
    /// Setup starts each question on the button that moves on, so Enter is enough.
    fn focus_next(&mut self) -> Result<()> {
        // After the trial, the key is what most people come to enter.
        let next = self.spots.iter().rfind(|p| p.act == if self.ended { Act::Field } else { Act::Next }).map(|p| p.id);
        match next.filter(|_| self.plain() && self.focus == 0) { Some(id) => self.focus_on(id), None => Ok(()) }
    }
    fn finish(&mut self) { self.settle(); self.out.push(Request::Welcomed); self.out.push(Request::Close) }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        let me = self.id();
        match *e {
            Event::Startup(s) => { self.startup = Some(s); return self.draw() }
            Event::Timer(TIMER_APPLY) => { self.settle(); return Ok(()) }
            Event::Rescaled { win, scale } if win == me => { self.scale = scale; return self.draw() }
            Event::Close { win } if win == me => { if self.ended { self.out.push(Request::Exit) } else if self.step.is_some() { self.finish() } else { self.settle(); self.out.push(Request::Close) } }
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
                if self.pressed != 0 { self.focus = self.pressed; if self.typing() { self.point(x, false)? } else { self.slide_to(x)? } }
                return self.mark();
            }
            Event::Up { win, x, y } if win == me => {
                let was = std::mem::take(&mut self.pressed);
                if was != 0 && was == self.at(x, y) { return self.press(was) }
            }
            Event::Wheel { win, by } if win == me => {
                let view = self.viewport()[3];
                self.scroll = (self.scroll - by * 60.).clamp(0., (self.tall - view).max(0.));
                self.content.SetOffset(v3(0., -(self.scroll * self.scale).round()))?;
                return self.mark();
            }
            Event::Access { win, id, focus } if win == me => return if focus { self.focus_on(id) } else { self.focus = id; self.press(id) },
            Event::Set { win, id, ref value } if win == me => {
                if let (Value::Text(s), true) = (value, self.spots.iter().any(|p| p.id == id && p.act == Act::Field)) { self.line = Line::new(s); return self.draw() }
                let Some(State::Range { now, step, .. }) = self.spots.iter().find(|p| p.id == id).map(|p| p.state.clone()) else { return Ok(()) };
                match value { Value::Number(n) => return self.resize(*n as f32), Value::Step(by) => return self.resize((now + step * *by as f64) as f32), _ => {} }
            }
            Event::Typed { win, ref text } if win == me && self.typing() => { self.line.insert(text); return self.draw() }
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
        match self.spots.iter().find(|p| p.id == id && !p.disabled).map(|p| (p.act, p.role)) { Some((_, Role::Slider)) | None => Ok(()), Some((Act::Field, _)) => self.mark(), Some((a, _)) => self.act(a) }
    }
    fn key(&mut self, k: Key, with: With) -> Result<()> {
        self.keyboard = true;
        if self.typing() {
            if edit(&mut self.line, k, with).is_some() { return self.draw() }
            if k == Key::Enter { return self.act(Act::Activate) }
            if matches!(k, Key::Up | Key::Down) { return Ok(()) }
        }
        match k {
            Key::Tab => { self.record(false)?; self.tab(with.shift) }
            Key::Escape => self.record(false),
            Key::Enter => self.press(self.focus),
            Key::Left | Key::Up => { let vertical = k == Key::Up && self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider); self.arrow(if vertical { 1 } else { -1 }) }
            Key::Right | Key::Down => { let vertical = k == Key::Down && self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider); self.arrow(if vertical { -1 } else { 1 }) }
            Key::Home if self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider) => self.resize(32.),
            Key::End if self.spots.iter().any(|p| p.id == self.focus && p.role == Role::Slider) => self.resize(72.),
            _ => self.mark(),
        }
    }
}

const TRY: &str = "Try";
const KNOB: f32 = 9.;
/// Space between the edge of the text field and its text.
const INSET: f32 = 12.;

fn title(setup: bool, ended: bool) -> String { if ended { NAME.into() } else if setup { format!("Set up {NAME}") } else { format!("{NAME} Settings") } }

/// A quiet background. High contrast has no quiet colours, so it gets an outline.
fn soft(c: &Canvas, t: &Theme, area: [f32; 4], r: f32, s: f32) -> Result<()> {
    if t.fill[3] < 1. { return c.fill(area, r, t.fill) }
    let [x, y, w, h] = area;
    c.stroke([x + s / 2., y + s / 2., w - s, h - s], r, s, t.text)
}

enum Paint { Text { text: String, font: Font, px: f32, area: [f32; 4], second: bool }, Warn([f32; 4]), Line(f32), Spot(usize, Draw) }
enum Draw { Switch, Option, Colour(Option<[u8; 3]>), Slider, Shortcut(String), Button { main: bool }, Field }
struct Painting { parts: Vec<Paint>, tall: f32, wide: f32 }

/// Gives every item its place. Positions are at 100% scaling, across the whole window and down the page.
#[allow(clippy::too_many_arguments)]
fn lay_out(g: &Gfx, s: f32, w: f32, h: f32, items: &[Item], setup: bool, left: f32, spots: &mut Vec<Spot>, texts: &mut Vec<(Role, String, [f32; 4])>) -> Painting {
    let (x, wide) = (left + MARGIN, w - 2. * MARGIN);
    let right = x + wide;
    let width = |t: &str, f, px: f32| g.text_width(t, f, px * s) / s;
    let (mut parts, mut y, mut row) = (vec![], MARGIN, 0u64);
    let mut say = |parts: &mut Vec<Paint>, text: &str, font: Font, px: f32, x: f32, y: &mut f32, wide: f32, second: bool, role: Option<Role>| {
        let (top, line) = (*y, (px * 1.45).round());
        for l in wrap(g, text, font, px * s, wide * s) { parts.push(Paint::Text { text: l, font, px, area: [x, *y, wide + 2., line], second }); *y += line }
        if let Some(r) = role { texts.push((r, text.into(), [x, top, wide, *y - top])) }
    };
    for item in items {
        let id = FIRST + row * 20;
        let mut spot = |area, act, label: &str, help: &str, role, state, disabled, part: u64| { spots.push(Spot { id: id + part, group: if role == Role::Button { id + part } else { id }, area, act, label: label.into(), help: help.into(), role, state, disabled }); spots.len() - 1 };
        match item {
            Item::Title(t) => { say(&mut parts, t, Font::Bold, 20., x, &mut y, wide, false, Some(Role::Heading)); y += 10. }
            Item::Text(t) => { y += if matches!(parts.last(), Some(Paint::Line(_))) { 12. } else { 4. }; say(&mut parts, t, Font::Text, NORMAL, x, &mut y, wide, true, Some(Role::Label)); y += 8. }
            Item::Warning(t) => { parts.push(Paint::Warn([x, y, 18., 20.])); say(&mut parts, t, Font::Text, NORMAL, x + 26., &mut y, wide - 26., false, Some(Role::Label)); y += 10. }
            Item::Switch { label, help, on, disabled, act } => {
                let top = y;
                y += 9.;
                say(&mut parts, label, Font::Text, NORMAL, x, &mut y, wide - 70., false, None);
                say(&mut parts, help, Font::Text, SMALL, x, &mut y, wide - 70., true, None);
                y += 9.;
                let i = spot([x, top, wide, y - top], *act, label, help, Role::Switch, State::On(*on), *disabled, 0);
                parts.extend([Paint::Spot(i, Draw::Switch), Paint::Line(y)]);
                row += 1;
            }
            Item::Choice { label, options, chosen } => {
                y += 8.;
                say(&mut parts, label, Font::Text, NORMAL, x, &mut y, wide, false, None);
                y += 6.;
                let mut at = x;
                for (n, (name, act)) in options.iter().enumerate() {
                    // Bold is wider, so nothing shifts when the choice moves.
                    let wn = width(name, Font::Bold, NORMAL) + 28.;
                    if at + wn > right { (at, y) = (x, y + 40.) }
                    let i = spot([at, y, wn, 34.], *act, name, label, Role::RadioButton, State::Chosen(n == *chosen), false, n as u64);
                    parts.push(Paint::Spot(i, Draw::Option));
                    at += wn + 8.;
                }
                y += 46.;
                parts.push(Paint::Line(y));
                row += 1;
            }
            Item::Colours { label, options, chosen } => {
                y += 8.;
                say(&mut parts, label, Font::Text, NORMAL, x, &mut y, wide, false, None);
                y += 6.;
                let mut at = x;
                for (n, (name, colour)) in options.iter().enumerate() {
                    let wn = if colour.is_none() { width(name, Font::Bold, NORMAL) + 28. } else { 34. };
                    let i = spot([at, y, wn, 34.], Act::Accent(*colour), name, label, Role::RadioButton, State::Chosen(Some(n) == *chosen), false, n as u64);
                    parts.push(Paint::Spot(i, match colour { None => Draw::Option, Some(c) => Draw::Colour(parse_color(c)) }));
                    at += wn + 8.;
                }
                y += 46.;
                parts.push(Paint::Line(y));
                row += 1;
            }
            Item::Slider { label, now, min, max, step } => {
                y += 8.;
                let shown = format!("{now:.0} px");
                parts.push(Paint::Text { text: shown.clone(), font: Font::Text, px: NORMAL, area: [right - 60., y, 60., 20.], second: true });
                say(&mut parts, label, Font::Text, NORMAL, x, &mut y, wide - 70., false, None);
                let i = spot([x, y, wide, 34.], Act::Size(*now), label, "", Role::Slider, State::Range { now: *now as f64, min: *min as f64, max: *max as f64, step: *step as f64, shown }, false, 0);
                parts.push(Paint::Spot(i, Draw::Slider));
                y += 42.;
                parts.push(Paint::Line(y));
                row += 1;
            }
            Item::Shortcut { label, now, recording } => {
                y += 10.;
                let text = if *recording { "Press the keys now".to_string() } else { now.clone() };
                let wn = (width(&text, Font::Bold, NORMAL) + 32.).max(150.);
                parts.push(Paint::Text { text: label.to_string(), font: Font::Text, px: NORMAL, area: [x, y, wide - wn - 12., 36.], second: false });
                let i = spot([right - wn, y, wn, 36.], Act::Record, &format!("{label}, {text}"), "Press to choose different keys", Role::Button, State::None, false, 0);
                parts.push(Paint::Spot(i, Draw::Shortcut(text)));
                y += 46.;
                parts.push(Paint::Line(y));
                y += 8.;
                row += 1;
            }
            Item::Buttons(all) => {
                y += 14.;
                // In setup they sit at the bottom right, with the way out on the left.
                if setup { y = y.max(h - 36. - MARGIN) }
                let widths: Vec<f32> = all.iter().map(|b| (width(b.0, Font::Bold, NORMAL) + 32.).max(if setup { 92. } else { 0. })).collect();
                let mut at = if setup { right - widths.iter().sum::<f32>() - 8. * (all.len() - 1) as f32 } else { x };
                for (n, ((name, act), wn)) in all.iter().zip(&widths).enumerate() {
                    let here = if *act == Act::Skip || (setup && *act == Act::Exit) { x } else { at };
                    let i = spot([here, y, *wn, 36.], *act, name, "", Role::Button, State::None, false, n as u64);
                    parts.push(Paint::Spot(i, Draw::Button { main: matches!(act, Act::Next | Act::Buy) }));
                    at += wn + 8.;
                }
                y += 36.;
                row += 1;
            }
            Item::Field { label, hint, line, button, act } => {
                y += 18.;
                say(&mut parts, label, Font::Text, NORMAL, x, &mut y, wide, false, None);
                y += 6.;
                let wn = width(button, Font::Bold, NORMAL) + 32.;
                let i = spot([x, y, wide - wn - 8., 36.], Act::Field, label, "", Role::TextInput, State::Text { line: line.clone(), hint: hint.to_string() }, false, 0);
                let b = spot([right - wn, y, wn, 36.], *act, button, "", Role::Button, State::None, false, 1);
                parts.extend([Paint::Spot(i, Draw::Field), Paint::Spot(b, Draw::Button { main: false })]);
                y += 46.;
                row += 1;
            }
            Item::News(t) => { say(&mut parts, t, Font::Text, NORMAL, x, &mut y, wide, true, Some(Role::Label)); y += 10. }
            Item::Report(t) => for l in t.lines() { say(&mut parts, l, Font::Text, SMALL, x + 12., &mut y, wide - 12., true, Some(Role::Label)) },
        }
    }
    Painting { parts, tall: (y + MARGIN).max(h), wide: w }
}

impl Painting {
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, g: &Gfx, c: &Canvas, t: &Theme, s: f32, left: f32, spots: &[Spot], hover: u64, recording: bool, shift: f32) -> Result<()> {
        // Pages are drawn from their own left edge.
        let px = |[x, y, w, h]: [f32; 4]| [(x - left) * s, y * s, w * s, h * s];
        for p in &self.parts {
            match p {
                Paint::Text { text, font, px: size, area, second } => {
                    let align = if text.ends_with(" px") { Align::Right } else { Align::Left };
                    c.text(text, *font, size * s, px(*area), align, if *second { t.text2 } else { t.text })?
                }
                Paint::Warn(area) => c.text("\u{E7BA}", Font::Icon, 16. * s, px(*area), Align::Left, t.text)?,
                Paint::Line(y) => c.fill([MARGIN * s, y * s, (self.wide - 2. * MARGIN) * s, 1.], 0., t.fill)?,
                Paint::Spot(i, how) => {
                    let p = &spots[*i];
                    let (a, over) = (px(p.area), hover == p.id);
                    let [x, y, w, h] = a;
                    let ghost = |c: Rgba| if p.disabled { [c[0], c[1], c[2], c[3] * 0.45] } else { c };
                    match how {
                        Draw::Switch => {
                            let on = p.state == State::On(true);
                            let (pw, ph) = (42. * s, 22. * s);
                            let (px, py) = (x + w - pw, y + (h - ph) / 2.);
                            if on { c.fill([px, py, pw, ph], ph / 2., ghost(t.accent))? } else { c.stroke([px + s / 2., py + s / 2., pw - s, ph - s], ph / 2., 1.5 * s, ghost(t.text2))? }
                            let d = if over { 16. } else { 14. } * s;
                            let from = (ph - d) / 2.;
                            c.fill([if on { px + pw - d - from } else { px + from }, py + from, d, d], d / 2., ghost(if on { t.on_accent } else { t.text2 }))?;
                        }
                        Draw::Option => {
                            let on = p.state == State::Chosen(true);
                            if on { c.fill(a, 8. * s, t.accent)? } else { soft(c, t, a, 8. * s, if over { 2. * s } else { s })? }
                            c.text(&p.label, if on { Font::Bold } else { Font::Text }, NORMAL * s, a, Align::Center, if on { t.on_accent } else { t.text })?;
                        }
                        Draw::Colour(rgb) => {
                            let [r, gr, b] = rgb.unwrap_or_default().map(|v| v as f32 / 255.);
                            let on = p.state == State::Chosen(true);
                            let pad = if on || over { 5. } else { 3. } * s;
                            c.fill([x + pad, y + pad, w - 2. * pad, h - 2. * pad], h / 2., [r, gr, b, 1.])?;
                            if on { c.stroke([x + s, y + s, w - 2. * s, h - 2. * s], h / 2., 2. * s, t.text)?; c.text("\u{E73E}", Font::Icon, 12. * s, a, Align::Center, [1.; 4])? }
                        }
                        Draw::Slider => {
                            let State::Range { now, min, max, .. } = p.state else { continue };
                            let (mid, k) = (y + h / 2., KNOB * s);
                            let at = x + k + (w - 2. * k) * ((now - min) / (max - min)) as f32;
                            c.fill([x, mid - 2. * s, w, 4. * s], 2. * s, t.text2)?;
                            c.fill([x, mid - 2. * s, at - x, 4. * s], 2. * s, t.accent)?;
                            let k = if over { k + s } else { k };
                            c.fill([at - k, mid - k, 2. * k, 2. * k], k, t.text)?;
                            c.fill([at - k + 3. * s, mid - k + 3. * s, 2. * k - 6. * s, 2. * k - 6. * s], k, t.accent)?;
                        }
                        Draw::Shortcut(text) => {
                            soft(c, t, a, 8. * s, s)?;
                            if recording || over { c.stroke([x + s, y + s, w - 2. * s, h - 2. * s], 8. * s, 2. * s, if recording { t.accent } else { t.text2 })? }
                            c.text(text, Font::Bold, NORMAL * s, a, Align::Center, t.text)?;
                        }
                        Draw::Field => {
                            let State::Text { line, hint } = &p.state else { continue };
                            c.stroke([x + s / 2., y + s / 2., w - s, h - s], 8. * s, if over { 1.5 * s } else { s }, t.text2)?;
                            let (text, inner) = (line.text(), w - 2. * INSET * s);
                            let along = |byte| x + INSET * s + g.text_at(text, Font::Text, NORMAL * s, byte) - shift;
                            c.within([x + INSET * s - 1., y, inner + 2., h], |c| {
                                let (from, to) = line.selection();
                                if from != to { c.fill([along(from), y + 7. * s, along(to) - along(from), h - 14. * s], 3. * s, [t.accent[0], t.accent[1], t.accent[2], 0.45])? }
                                if text.is_empty() { c.text(hint, Font::Text, NORMAL * s, [x + INSET * s, y, inner, h], Align::Left, t.text2) }
                                else { c.text(text, Font::Text, NORMAL * s, [x + INSET * s - shift, y, 100_000., h], Align::Left, t.text) }
                            })?;
                        }
                        Draw::Button { main } => {
                            if *main { c.fill(a, 8. * s, t.accent)? } else { soft(c, t, a, 8. * s, s)? }
                            if over { c.stroke([x + s, y + s, w - 2. * s, h - 2. * s], 8. * s, 1.5 * s, if *main { t.on_accent } else { t.text2 })? }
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
        let visit = || {
            let mut w = Window::build(g.clone(), control, theme.clone(), Settings::default(), m, Start::Page(Page::General), Known::default()).unwrap();
            for p in PAGES { settle(control, 15); w.act(Act::Go(p.0)).unwrap() }
            settle(control, 15);
        };
        let rush = || {
            let mut w = Window::build(g.clone(), control, theme.clone(), Settings::default(), m, Start::Page(Page::General), Known::default()).unwrap();
            for p in PAGES { w.act(Act::Go(p.0)).unwrap() }
        };
        // Rounds per reading, and the growth in KB that is too much. Closing unshown windows swings the most.
        let kinds: [(&str, &dyn Fn(), usize, i64); 4] = [("redrawing once", &redraw, 20, 4_000), ("redrawing in bursts", &burst, 20, 4_000), ("opening and closing Settings", &visit, 15, 4_000), ("closing it before it is shown", &rush, 5, 60_000)];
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
