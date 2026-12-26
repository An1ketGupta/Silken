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
use shell_core::settings::{Mode, Settings, parse_color};
use std::rc::Rc;
use ui::look::TIDE;
use ui::motion::{blink, v2, v3};
use ui::{Theme, paint::{lit, outline, picked, ring, soft}};
use ui::text::{edit, wrap};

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
    /// Small wallpapers for light and dark, in the size they were last drawn at.
    walls: Option<Walls>,
    out: Vec<Request>,
}
/// The size, and the pixels of both.
type Walls = ((u32, u32), [Vec<u8>; 2]);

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
            spots: vec![], texts: vec![], focus: 0, keyboard: false, hover: 0, pressed: 0, scroll: 0., tall: 0., pending: false, walls: None, out: vec![],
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

        let paint = lay_out(&g, s, w, h, &items, self.plain(), self.step, left, &mut spots, &mut texts);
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
        if let Some(p) = spots.iter().find(|p| p.role == Role::RadioButton && p.help == LOOKS) {
            let size = (((p.area[2] - 2. * FRAME) * s).round() as u32, ((p.area[3] - FRAME - CAPTION) * s).round() as u32);
            if self.walls.as_ref().is_none_or(|w| w.0 != size) {
                self.walls = Some((size, TIDE.small_wall.map(|f| platform::picture::read(f, size).unwrap_or_else(|| vec![128; (size.0 * size.1 * 4) as usize]))));
            }
        }
        let now = Now { hover: self.hover, pressed: self.pressed, recording: self.recording, shift: self.shift, walls: self.walls.as_ref() };
        self.content.SetBrush(&g.draw(w * s, self.tall * s, |c| paint.draw(&g, c, &t, s, left, &spots, &now))?)?;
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
            let t = &self.theme;
            self.ring.SetBrush(&self.g.draw(w, h, |c| ring(c, t, [0., 0., w, h], (t.radius.small + 3.) * s, s))?)?;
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
            Act::Normal => self.out.push(Request::Normal),
            Act::StartupApps => self.out.push(Request::StartupApps),
            Act::TaskbarPage => self.out.push(Request::TaskbarPage),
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

/// What the look is called to assistive tools, which is also how we find its pictures.
const LOOKS: &str = "Colours";
/// Around a picture of the look, and below it for its name.
const FRAME: f32 = 6.;
const CAPTION: f32 = 32.;

enum Paint { Card([f32; 4]), Text { text: String, font: Font, px: f32, area: [f32; 4], align: Align, second: bool }, Warn([f32; 4]), Line([f32; 3]), /** Behind the options of a choice. */ Groove([f32; 4]), /** How far setup has come. */ Dots([f32; 4], usize), Spot(usize, Draw) }
enum Draw { Switch, Option, Look(Mode), Colour(Option<[u8; 3]>), Slider, Shortcut(String), Button { main: bool }, Field }
struct Painting { parts: Vec<Paint>, tall: f32 }
/// What changes while the pointer moves.
struct Now<'a> { hover: u64, pressed: u64, recording: bool, shift: f32, walls: Option<&'a Walls> }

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
fn lay_out(g: &Gfx, s: f32, w: f32, h: f32, items: &[Item], setup: bool, step: Option<usize>, left: f32, spots: &mut Vec<Spot>, texts: &mut Vec<(Role, String, [f32; 4])>) -> Painting {
    let (edge, wide) = (left + MARGIN, w - 2. * MARGIN);
    let mut m = Maker { g, s, x: edge, right: edge + wide, y: MARGIN, row: 0, parts: vec![], card: None, spots, texts };
    for item in items {
        if !matches!(item, Item::Switch { .. } | Item::Choice { .. } | Item::Colours { .. } | Item::Slider { .. } | Item::Shortcut { .. }) { m.end() } else { m.begin() }
        let (x, right) = (m.x, m.right);
        let inner = right - x;
        match item {
            Item::Title(t) => { m.say(t, Font::Bold, 22., [x, inner], false, Some(Role::Heading)); m.y += 10. }
            Item::Text(t) => { m.say(t, Font::Text, NORMAL, [x, inner], true, Some(Role::Label)); m.y += 10. }
            Item::Warning(t) => { m.parts.push(Paint::Warn([x, m.y, 18., 20.])); m.say(t, Font::Text, NORMAL, [x + 26., inner - 26.], false, Some(Role::Label)); m.y += 10. }
            Item::News(t) => { m.say(t, Font::Text, NORMAL, [x, inner], true, Some(Role::Label)); m.y += 10. }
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
            Item::Looks { label, options, chosen } => {
                let gap = 12.;
                let one = (inner - gap * (options.len() - 1) as f32) / options.len() as f32;
                let high = ((one - 2. * FRAME) * 0.56).round() + FRAME + CAPTION;
                for (n, (name, act)) in options.iter().enumerate() {
                    let Act::Mode(mode) = *act else { continue };
                    m.spot(n as u64, [x + n as f32 * (one + gap), m.y, one, high], *act, name, label, Role::RadioButton, State::Chosen(n == *chosen), false, Draw::Look(mode));
                }
                m.y += high + 12.;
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
                // In setup they sit at the bottom right, with the way out on the left.
                if setup { m.y = m.y.max(h - 36. - MARGIN) }
                let widths: Vec<f32> = all.iter().map(|b| (m.width(b.0, Font::Bold, NORMAL) + 32.).max(if setup { 88. } else { 0. })).collect();
                let mut at = if setup { right - widths.iter().sum::<f32>() - 8. * (all.len() - 1) as f32 } else { x };
                if let Some(n) = step { m.parts.push(Paint::Dots([x, m.y, inner, 36.], n)) }
                for (n, ((name, act), wn)) in all.iter().zip(&widths).enumerate() {
                    let here = if *act == Act::Skip || (setup && *act == Act::Exit) { x } else { at };
                    m.spot(n as u64, [here, m.y, *wn, 36.], *act, name, "", Role::Button, State::None, false, Draw::Button { main: matches!(act, Act::Next | Act::Buy) });
                    at += wn + 8.;
                }
                m.y += 44.;
                m.row += 1;
            }
            Item::Field { label, hint, line, button, act } => {
                m.y += 8.;
                m.say(label, Font::Bold, NORMAL, [x, inner], false, None);
                m.y += 6.;
                let wn = m.width(button, Font::Bold, NORMAL) + 32.;
                m.spot(0, [x, m.y, inner - wn - 8., 36.], Act::Field, label, "", Role::TextInput, State::Text { line: line.clone(), hint: hint.to_string() }, false, Draw::Field);
                m.spot(1, [right - wn, m.y, wn, 36.], *act, button, "", Role::Button, State::None, false, Draw::Button { main: false });
                m.y += 46.;
                m.row += 1;
            }
        }
    }
    m.end();
    // The space below the last item is the page's own margin.
    Painting { tall: (m.y - 8. + MARGIN).max(h), parts: m.parts }
}

/// A small picture of the desktop in this look, drawn over its wallpaper.
fn desk(c: &Canvas, [x, y, w, h]: [f32; 4], dark: bool, accent: Rgba) -> Result<()> {
    let shade = if dark { &TIDE.dark } else { &TIDE.light };
    let glass = shade.mix.tint();
    let glass = [glass[0], glass[1], glass[2], 0.8];
    let (k, high) = (w / 100., w / 26.);
    for area in [[x + 2. * k, y + 2. * k, 14. * k, high], [x + 78. * k, y + 2. * k, 20. * k, high]] { c.fill(area, high * 0.4, glass)? }
    let (dw, dh) = (31. * k, 8. * k);
    let (dx, dy) = (x + (w - dw) / 2., y + h - dh - 2.5 * k);
    c.fill([dx, dy, dw, dh], dh * 0.36, glass)?;
    let colours = [[0.96, 0.69, 0.2, 1.], [0.15, 0.39, 0.92, 1.], [0.88, 0.2, 0.42, 1.], [0.18, 0.62, 0.45, 1.], accent];
    for (i, ink) in colours.into_iter().enumerate() { c.fill([dx + (2.8 + i as f32 * 5.4) * k, dy + 2. * k, 4. * k, 4. * k], 1.1 * k, ink)? }
    Ok(())
}

impl Painting {
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, g: &Gfx, c: &Canvas, t: &Theme, s: f32, left: f32, spots: &[Spot], now: &Now) -> Result<()> {
        // Pages are drawn from their own left edge.
        let px = |[x, y, w, h]: [f32; 4]| [(x - left) * s, y * s, w * s, h * s];
        let r = t.radius.small * s;
        for p in &self.parts {
            match p {
                Paint::Card(area) => {
                    let a = px(*area).map(f32::round);
                    if !t.contrast { c.fill(a, t.radius.medium * s, t.card)? }
                    outline(c, a, t.radius.medium * s, s.round(), t.line)?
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
                        Draw::Look(mode) => {
                            let ra = t.radius.medium * s;
                            if on { outline(c, a, ra, 2. * s, t.accent)? } else { outline(c, a, ra, if over { 2. } else { 1. } * s, if over { t.text2 } else { t.line })? }
                            if let Some(((pw, ph), walls)) = now.walls {
                                let at = [(x + FRAME * s).round(), (y + FRAME * s).round()];
                                let area = [at[0], at[1], *pw as f32, *ph as f32];
                                let one = |c: &Canvas, dark: bool| { c.photo(&walls[dark as usize], (*pw, *ph), at, ra - FRAME * s * 0.6)?; desk(c, area, dark, t.accent) };
                                one(c, *mode == Mode::Dark)?;
                                if *mode == Mode::Auto { c.within([at[0] + (*pw as f32 / 2.).round(), at[1], *pw as f32, *ph as f32], |c| one(c, true))? }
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
                        Draw::Field => {
                            let State::Text { line, hint } = &p.state else { continue };
                            outline(c, a, r, if over { 1.5 * s } else { s }, t.text2)?;
                            let (text, inner) = (line.text(), w - 2. * INSET * s);
                            let along = |byte| x + INSET * s + g.text_at(text, Font::Text, NORMAL * s, byte) - now.shift;
                            c.within([x + INSET * s - 1., y, inner + 2., h], |c| {
                                let (from, to) = line.selection();
                                if from != to { c.fill([along(from), y + 7. * s, along(to) - along(from), h - 14. * s], 3. * s, [t.accent[0], t.accent[1], t.accent[2], 0.45])? }
                                if text.is_empty() { c.text(hint, Font::Text, NORMAL * s, [x + INSET * s, y, inner, h], Align::Left, t.text2) }
                                else { c.text(text, Font::Text, NORMAL * s, [x + INSET * s - now.shift, y, 100_000., h], Align::Left, t.text) }
                            })?;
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
