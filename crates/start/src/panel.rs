//! Draws the Start panel. What is where is decided in `shell_core::start`.
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Scene};
use platform::shell::Monitor;
use platform::window::{Keys, Kind, Surface};
use platform::{Interface, Rect, Result, WinId};
use shell_core::apps::App;
use shell_core::calendar::long_ago;
use shell_core::pixels;
use shell_core::start::{CELL, COLUMNS, FILE, File, Line, List, Map, Plan, ROW, Shape, Spot, WIDTH, cell, most, reach};
use std::collections::HashMap;
use ui::glass::{ROOM as EDGE, rounded};
use ui::menu::From;
use ui::motion::{slide, v2, v3};
use ui::text::wrap;
use ui::{Glass, Sheet, Theme, paint};

/// App icons in the grid, and in the lists.
const ICON: f32 = 44.;
const SMALL: f32 = 24.;
/// Distance from the edges of the screen.
const MARGIN: f32 = 8.;
const TYPE: &str = "Type to search apps, files and settings";

/// Finished pictures by app and size. None means it was asked for.
pub type Pictures = HashMap<(String, u32), Option<CompositionSurfaceBrush>>;

/// What the panel shows.
pub struct Facts<'a> { pub list: &'a List, pub pins: &'a [App], pub files: &'a [File], pub person: &'a str, pub now: u64 }

/// Where to open: beside a point in screen pixels, below everything in the first `top` pixels of the screen.
#[derive(Clone, Copy)]
pub struct Place { pub monitor: Monitor, pub top: f32, pub at: (i32, i32), pub from: From, pub keyboard: bool }

/// Part of the panel whose contents can be scrolled.
struct Strip {
    /// Moves inside a view that cuts it off.
    inside: ContainerVisual,
    glow: SpriteVisual,
    bar: SpriteVisual,
    rows: ContainerVisual,
    shown: HashMap<usize, ContainerVisual>,
}

pub struct Panel {
    access: Access,
    _scene: Scene,
    surface: Surface,
    pub sheet: Sheet,
    pub place: Place,
    pub plan: Plan,
    /// The corner of the glass on the screen, in physical pixels.
    corner: (i32, i32),
    glow: SpriteVisual,
    text: SpriteVisual,
    icons: ContainerVisual,
    /// The pins and the app list.
    strips: [Strip; 2],
    pub scroll: [f32; 2],
    pub lit: Option<Spot>,
    pub keyboard: bool,
    pub pressed: Option<Spot>,
    /// Where the pointer is on the panel, at 100% scaling.
    pub pointer: (f32, f32),
}

fn sprite(g: &Gfx) -> Result<SpriteVisual> { g.comp.CreateSpriteVisual() }
/// Whole pixels.
fn whole(a: [f32; 4], s: f32) -> [f32; 4] { let [l, t, r, b] = [a[0], a[1], a[0] + a[2], a[1] + a[3]].map(|v| (v * s).round()); [l, t, r - l, b - t] }

impl Panel {
    pub fn new(g: &Gfx, t: &Theme, place: Place, shape: Shape) -> Result<Self> {
        let s = place.monitor.scale;
        let free = place.monitor.free;
        // A dock at the bottom keeps its place.
        let low = if matches!(place.from, From::Above) { place.at.1 } else { free.bottom - (2. * MARGIN * s) as i32 };
        let plan = Plan::new(shape, (low - free.top) as f32 / s - place.top);
        let (w, h, e) = ((WIDTH * s).round(), (plan.height * s).round(), (EDGE * s).round());
        let (x, y) = place.at;
        let (wi, hi) = (w as i32, h as i32);
        let (left, top) = match place.from { From::Below => (x - wi / 2, y), From::Above => (x - wi / 2, y - hi), From::RightOf => (x, y - hi / 2), From::LeftOf => (x - wi, y - hi / 2) };
        let m = (MARGIN * s) as i32;
        let highest = free.top + (place.top * s) as i32;
        let corner = (left.min(free.right - wi - m).max(free.left + m), top.min(free.bottom - hi - m).max(highest));

        let surface = Surface::new(Kind::Popup, "Start")?;
        // Typing starts a search.
        surface.keys(Keys::Typing);
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let radius = t.radius.panel * s;
        let sheet = Sheet::new(g, Glass::new(g, t, radius, s)?, radius)?;
        sheet.place(g, [e, e, w, h])?;
        scene.root.Children()?.InsertAtTop(&sheet.glass.root)?;
        let on = sheet.on.Children()?;
        let full = |v: &SpriteVisual| v.SetSize(v2(w, h));
        let (cards, glow, text, icons) = (sprite(g)?, sprite(g)?, sprite(g)?, g.comp.CreateContainerVisual()?);
        full(&cards)?;
        full(&text)?;
        cards.SetBrush(&g.draw(w, h, |c| draw_cards(c, t, &plan, s))?)?;
        for v in [&cards, &glow, &text] { on.InsertAtTop(v)? }
        on.InsertAtTop(&icons)?;
        let strip = |area: [f32; 4], round: f32| -> Result<Strip> {
            let [x, y, w, h] = whole(area, s);
            let (view, inside, rows) = (g.comp.CreateContainerVisual()?, g.comp.CreateContainerVisual()?, g.comp.CreateContainerVisual()?);
            view.SetOffset(v3(x, y))?;
            view.SetSize(v2(w, h))?;
            view.SetClip(&rounded(&g.comp, &view.cast()?, round * s)?)?;
            let (glow, bar) = (sprite(g)?, sprite(g)?);
            inside.Children()?.InsertAtTop(&glow)?;
            inside.Children()?.InsertAtTop(&rows)?;
            view.Children()?.InsertAtTop(&inside)?;
            view.Children()?.InsertAtTop(&bar)?;
            on.InsertAtTop(&view)?;
            Ok(Strip { inside, glow, bar, rows, shown: HashMap::new() })
        };
        let strips = [strip(plan.pins, 0.)?, strip(plan.apps, t.radius.card)?];
        surface.place(Rect::new(corner.0 - e as i32, corner.1 - e as i32, corner.0 + wi + e as i32, corner.1 + hi + e as i32));
        Ok(Self { access, _scene: scene, surface, sheet, place, plan, corner, glow, text, icons, strips, scroll: [0.; 2], lit: None, keyboard: place.keyboard, pressed: None, pointer: (-1., -1.) })
    }

    pub fn id(&self) -> WinId { self.surface.id() }
    /// Shows it, and says whether it got the keyboard.
    pub fn show(&self) -> bool { self.surface.show(true); self.surface.take_over() }
    pub fn activate(&self) { self.surface.activate(); }
    pub fn scale(&self) -> f32 { self.place.monitor.scale }
    /// The point it was opened from, in client pixels.
    pub fn opener(&self) -> (f32, f32) { let e = (EDGE * self.scale()).round() as i32; ((self.place.at.0 - self.corner.0 + e) as f32, (self.place.at.1 - self.corner.1 + e) as f32) }

    pub fn map<'a>(&'a self, f: &Facts<'a>) -> Map<'a> { Map { plan: &self.plan, pins: f.pins.len(), files: f.files.len(), list: f.list, scroll: self.scroll } }
    /// From client pixels to the panel's own at 100% scaling.
    pub fn inside(&self, x: i32, y: i32) -> (f32, f32) { let s = self.scale(); (x as f32 / s - EDGE, y as f32 / s - EDGE) }
    /// On the shadow, which looks like the desktop.
    pub fn outside(&self, x: i32, y: i32) -> bool { let (x, y) = self.inside(x, y); !(0. ..WIDTH).contains(&x) || !(0. ..self.plan.height).contains(&y) }
    /// A point beside something on the panel, in screen pixels.
    pub fn on_screen(&self, (x, y): (f32, f32)) -> (i32, i32) { let s = self.scale(); (self.corner.0 + (x * s) as i32, self.corner.1 + (y * s) as i32) }

    /// How large the pictures of pins, and those in lists, have to be.
    pub fn sizes(&self) -> [u32; 2] { let s = self.scale(); [(ICON * pixels::ROOM * s).round() as u32, (SMALL * s).round() as u32] }

    /// Draws everything anew. Call when what is shown has changed.
    pub fn fill(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures) -> Result<()> {
        let s = self.scale();
        let (w, h) = ((WIDTH * s).round(), (self.plan.height * s).round());
        self.text.SetBrush(&g.draw(w, h, |c| draw_text(g, c, t, &self.plan, f, s))?)?;
        for x in &mut self.strips { x.rows.Children()?.RemoveAll()?; x.shown.clear() }
        for i in 0..2 { self.scroll[i] = self.scroll[i].min(most(self.long(f, i), self.seen(i))) }
        self.draw_files(g, f, pictures)?;
        self.move_strips(g, t, f, pictures, false)?;
        let lit = self.lit.filter(|l| self.map(f).place(*l).is_some());
        self.light(g, t, f, lit, self.keyboard)
    }
    fn draw_files(&self, g: &Gfx, f: &Facts, pictures: &Pictures) -> Result<()> {
        let s = self.scale();
        let all = self.icons.Children()?;
        all.RemoveAll()?;
        for (x, a) in f.files.iter().zip(&self.plan.files) {
            let Some(Some(b)) = pictures.get(&(x.path.to_lowercase(), self.sizes()[1])) else { continue };
            picture(g, &all, b, self.sizes()[1], [(a[0] + 10.) * s, (a[1] + (FILE - SMALL) / 2.) * s])?;
        }
        Ok(())
    }
    /// How high the contents of a strip are, and how much of that can be seen.
    fn long(&self, f: &Facts, i: usize) -> f32 { if i == 0 { f.pins.len().div_ceil(COLUMNS) as f32 * CELL[1] } else { f.list.height } }
    fn seen(&self, i: usize) -> f32 { if i == 0 { self.plan.pins[3] } else { self.plan.apps[3] } }

    /// Brings the strips to where they are scrolled, and draws the rows that come into view.
    fn move_strips(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures, animate: bool) -> Result<()> {
        let (s, sizes) = (self.scale(), self.sizes());
        for i in 0..2 {
            let (at, seen, long) = (self.scroll[i], self.seen(i), self.long(f, i));
            // As much again above and below, so that nothing is missing while it moves.
            let near = |top: f32, high: f32| top + high > at - seen && top < at + 2. * seen;
            let x = &mut self.strips[i];
            let rows = x.rows.Children()?;
            let mut keep = vec![];
            let mut row = |n: usize, area: [f32; 4], fill: &dyn Fn(&ContainerVisual) -> Result<()>| -> Result<()> {
                if !near(area[1], area[3]) { return Ok(()) }
                keep.push(n);
                if x.shown.contains_key(&n) { return Ok(()) }
                let v = g.comp.CreateContainerVisual()?;
                let [l, top, ..] = whole(area, s);
                v.SetOffset(v3(l, top))?;
                fill(&v)?;
                rows.InsertAtTop(&v)?;
                x.shown.insert(n, v);
                Ok(())
            };
            if i == 0 {
                for (n, app) in f.pins.iter().enumerate() {
                    row(n, cell(n), &|v| {
                        let [w, h] = CELL.map(|v| (v * s).round());
                        let text = sprite(g)?;
                        text.SetSize(v2(w, h))?;
                        text.SetBrush(&g.draw(w, h, |c| draw_pin(g, c, t, &app.name, s))?)?;
                        v.Children()?.InsertAtTop(&text)?;
                        let Some(Some(b)) = pictures.get(&(app.key.clone(), sizes[0])) else { return Ok(()) };
                        picture(g, &v.Children()?, b, sizes[0], [(w - sizes[0] as f32) / 2., (6. + ICON / 2.) * s - sizes[0] as f32 / 2.])
                    })?;
                }
            } else {
                let wide = self.plan.apps[2];
                for (n, (top, line)) in f.list.lines.iter().enumerate() {
                    row(n, [0., *top, wide, ROW], &|v| {
                        let (w, h) = ((wide * s).round(), (ROW * s).round());
                        let text = sprite(g)?;
                        text.SetSize(v2(w, h))?;
                        text.SetBrush(&g.draw(w, h, |c| draw_line(c, t, line, f.list, wide, s))?)?;
                        v.Children()?.InsertAtTop(&text)?;
                        let Line::App(a) = line else { return Ok(()) };
                        let Some(Some(b)) = pictures.get(&(f.list.apps[*a].key.clone(), sizes[1])) else { return Ok(()) };
                        picture(g, &v.Children()?, b, sizes[1], [14. * s, (ROW - SMALL) / 2. * s])
                    })?;
                }
            }
            let gone: Vec<usize> = x.shown.keys().filter(|k| !keep.contains(k)).copied().collect();
            for k in gone { rows.Remove(&x.shown.remove(&k).unwrap())? }
            slide(&g.comp, &x.inside.cast()?, v3(0., -(at * s).round()), t.time.quick + 40, animate && t.animate)?;
            // Says how far down the list this is.
            x.bar.SetIsVisible(long > seen)?;
            if long > seen {
                let track = seen - 16.;
                let high = (track * seen / long).max(24.);
                let [bx, by, bw, bh] = whole([if i == 0 { self.plan.pins[2] - 3. } else { self.plan.apps[2] - 8. }, 8. + (track - high) * at / most(long, seen), 3., high], s);
                x.bar.SetSize(v2(bw, bh))?;
                x.bar.SetBrush(&g.solid([t.text2[0], t.text2[1], t.text2[2], if t.contrast { 1. } else { 0.45 }])?)?;
                slide(&g.comp, &x.bar.cast()?, v3(bx, by), t.time.quick + 40, animate && t.animate)?;
            }
        }
        Ok(())
    }

    /// Scrolls the pins or the app list. Says whether anything moved.
    pub fn scroll_by(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures, i: usize, by: f32) -> Result<bool> {
        let to = (self.scroll[i] + by).clamp(0., most(self.long(f, i), self.seen(i)));
        self.scroll_to(g, t, f, pictures, i, to)
    }
    fn scroll_to(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures, i: usize, to: f32) -> Result<bool> {
        let from = std::mem::replace(&mut self.scroll[i], to);
        if from == to { return Ok(false) }
        // Further than what is drawn, it would move over empty space.
        self.move_strips(g, t, f, pictures, (to - from).abs() <= self.seen(i))?;
        Ok(true)
    }
    /// Scrolls something into view. Says whether that was needed.
    pub fn bring(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures, spot: Spot) -> Result<bool> {
        let (i, line) = match spot { Spot::Pin(n) => (0, (cell(n)[1], CELL[1])), Spot::App(n) => (1, (f.list.top(n), ROW)), _ => return Ok(false) };
        // The letter above the first app belongs to it.
        let to = if spot == Spot::App(0) || line.0 == 0. { 0. } else { reach(self.scroll[i], line, self.seen(i), self.long(f, i)) };
        self.scroll_to(g, t, f, pictures, i, to)
    }

    /// A picture has arrived. Draws what it belongs to.
    pub fn pictured(&mut self, g: &Gfx, t: &Theme, f: &Facts, pictures: &Pictures, key: &str) -> Result<()> {
        if f.files.iter().any(|x| x.path.to_lowercase() == key) { self.draw_files(g, f, pictures)? }
        let lines = [f.pins.iter().position(|a| a.key == key), f.list.lines.iter().position(|(_, l)| matches!(l, Line::App(i) if f.list.apps[*i].key == key))];
        for (x, n) in self.strips.iter_mut().zip(lines) { if let Some(v) = n.and_then(|n| x.shown.remove(&n)) { x.rows.Children()?.Remove(&v)? } }
        self.move_strips(g, t, f, pictures, false)
    }

    /// Highlights what the pointer or the keyboard is on.
    pub fn light(&mut self, g: &Gfx, t: &Theme, f: &Facts, to: Option<Spot>, keyboard: bool) -> Result<()> {
        (self.lit, self.keyboard) = (to, keyboard);
        let s = self.scale();
        let on = to.and_then(|l| Some((l, self.map(f).place(l)?)));
        let pressed = self.pressed.is_some() && self.pressed == to;
        for v in [&self.glow, &self.strips[0].glow, &self.strips[1].glow] { v.SetIsVisible(false)? }
        if let Some((spot, a)) = on {
            // In the strip's own coordinates, so that it moves along.
            let (v, area) = match spot {
                Spot::Pin(i) => { let [x, y, w, h] = cell(i); (&self.strips[0].glow, [x + 2., y, w - 4., h - 2.]) }
                Spot::App(i) => (&self.strips[1].glow, [6., f.list.top(i) + 1., a[2] - 20., ROW - 2.]),
                _ => (&self.glow, a),
            };
            let [x, y, w, h] = whole(area, s);
            let round = match spot { Spot::Search => t.radius.medium, Spot::Person => h / s / 2., _ => t.radius.small } * s;
            v.SetOffset(v3(x, y))?;
            v.SetSize(v2(w, h))?;
            v.SetBrush(&g.draw(w, h, |c| {
                paint::lit(c, t, [0., 0., w, h], round, pressed, s)?;
                if keyboard { paint::ring(c, t, [0., 0., w, h], round, s)? }
                Ok(())
            })?)?;
            v.SetIsVisible(true)?;
        }
        self.tell(f);
        Ok(())
    }

    fn tell(&mut self, f: &Facts) {
        let (s, e) = (self.scale(), EDGE);
        let map = self.map(f);
        let here = |a: [f32; 4]| Rect::new(((a[0] + e) * s) as i32, ((a[1] + e) * s) as i32, ((a[0] + a[2] + e) * s) as i32, ((a[1] + a[3] + e) * s) as i32);
        let spot = |s: Spot, name: String, role| map.place(s).map(|a| Control::new(id(s), name, role, here(a)));
        let mut c = vec![];
        c.extend(spot(Spot::Search, "Search".into(), Role::Button).map(|c| c.help(TYPE)));
        c.push(Control::new(PINS, "Pinned", Role::ListBox, here(self.plan.pins)));
        if let (Some([x, y, w, h]), Some(last)) = (self.plan.files_title, self.plan.files.last()) { c.push(Control::new(FILES, "Recent files", Role::ListBox, here([x, y + h, w, last[1] + last[3] - y - h]))) }
        c.push(Control::new(APPS, "All apps", Role::ListBox, here(self.plan.apps)));
        let chosen = |s| State::Chosen(self.lit == Some(s));
        for (i, a) in f.pins.iter().enumerate() { c.extend(spot(Spot::Pin(i), a.name.clone(), Role::ListBoxOption).map(|c| c.state(chosen(Spot::Pin(i))).inside(PINS))) }
        for (i, x) in f.files.iter().enumerate() { c.extend(spot(Spot::File(i), format!("{}, {}", x.name, long_ago(f.now as i64 - x.at as i64)), Role::ListBoxOption).map(|c| c.state(chosen(Spot::File(i))).inside(FILES))) }
        for (i, a) in f.list.apps.iter().enumerate().take(MOST) { c.extend(spot(Spot::App(i), a.name.clone(), Role::ListBoxOption).map(|c| c.state(chosen(Spot::App(i))).inside(APPS))) }
        c.extend(spot(Spot::Person, if f.person.is_empty() { "Your account".into() } else { format!("{}, your account", f.person) }, Role::Button));
        for (s, _) in &self.plan.buttons { c.extend(spot(*s, button(*s).1.into(), Role::Button)) }
        let focus = self.lit.filter(|_| self.keyboard).map_or(0, id);
        self.access.set("Start", Role::Dialog, &c, focus);
    }
}

fn picture(g: &Gfx, on: &VisualCollection, b: &CompositionSurfaceBrush, size: u32, [x, y]: [f32; 2]) -> Result<()> {
    let v = sprite(g)?;
    v.SetSize(v2(size as f32, size as f32))?;
    v.SetOffset(v3(x.round(), y.round()))?;
    v.SetBrush(b)?;
    on.InsertAtTop(&v)
}

const PINS: u64 = 10;
const FILES: u64 = 11;
const APPS: u64 = 12;
/// Ids have to stay below 10,000.
const MOST: usize = 7000;
fn id(s: Spot) -> u64 {
    match s { Spot::Search => 1, Spot::Person => 2, Spot::Phone => 3, Spot::Settings => 4, Spot::Power => 5, Spot::File(i) => 100 + i as u64, Spot::Pin(i) => 1000 + i.min(999) as u64, Spot::App(i) => 2000 + i.min(MOST - 1) as u64 }
}
/// The reverse.
pub fn spot_of(id: u64) -> Option<Spot> {
    Some(match id { 1 => Spot::Search, 2 => Spot::Person, 3 => Spot::Phone, 4 => Spot::Settings, 5 => Spot::Power, 100..1000 => Spot::File(id as usize - 100), 1000..2000 => Spot::Pin(id as usize - 1000), 2000..9000 => Spot::App(id as usize - 2000), _ => return None })
}
/// The icon and name of a button at the bottom.
fn button(s: Spot) -> (&'static str, &'static str) { match s { Spot::Phone => ("\u{E8EA}", "Phone Link"), Spot::Settings => ("\u{E713}", "Windows settings"), _ => ("\u{E7E8}", "Power") } }

fn draw_cards(c: &Canvas, t: &Theme, p: &Plan, s: f32) -> Result<()> {
    if let Some(a) = p.search { card(c, t, whole(a, s), t.radius.medium * s, s)? }
    card(c, t, whole(p.apps, s), t.radius.card * s, s)?;
    c.fill([SIDE * s, (p.line * s).round(), (WIDTH - 2. * SIDE) * s, s.round().max(1.)], 0., t.line)
}
const SIDE: f32 = shell_core::start::SIDE;
fn card(c: &Canvas, t: &Theme, a: [f32; 4], round: f32, s: f32) -> Result<()> { if t.contrast { paint::outline(c, a, round, s, t.edge) } else { c.fill(a, round, t.card) } }

/// Everything written straight on the panel.
fn draw_text(g: &Gfx, c: &Canvas, t: &Theme, p: &Plan, f: &Facts, s: f32) -> Result<()> {
    let title = |text, a| c.text(text, Font::Bold, t.size.list * s, whole(a, s), Align::Left, t.text);
    if let Some(a) = p.search {
        let [x, y, w, h] = whole(a, s);
        c.text("\u{E721}", Font::Icon, 16. * s, [x + 14. * s, y, 22. * s, h], Align::Left, t.text2)?;
        c.text(TYPE, Font::Text, t.size.list * s, [x + 44. * s, y, w - 60. * s, h], Align::Left, t.text2)?;
    }
    title("Pinned", p.titles[0])?;
    title("All apps", p.titles[1])?;
    if f.pins.is_empty() { c.text("Right-click an app to pin it here", Font::Text, t.size.body * s, whole(p.pins, s), Align::Center, t.text2)? }
    if f.list.apps.is_empty() { c.text("Asking Windows for your apps\u{2026}", Font::Text, t.size.body * s, whole(p.apps, s), Align::Center, t.text2)? }
    if let Some(a) = p.files_title { title("Recent files", a)? }
    if f.files.is_empty() && let Some(a) = p.files.first() { c.text("Files you open will be listed here", Font::Text, t.size.body * s, whole([a[0] + 8., a[1], a[2] - 8., a[3]], s), Align::Left, t.text2)? }
    for (x, a) in f.files.iter().zip(&p.files) {
        let [l, top, w, h] = whole(*a, s);
        let when = long_ago(f.now as i64 - x.at as i64);
        let aside = g.text_width(&when, Font::Text, t.size.small * s) + 2.;
        let from = (10. + SMALL + 12.) * s;
        c.text(&x.name, Font::Text, t.size.body * s, [l + from, top, w - from - aside - 26. * s, h], Align::Left, t.text)?;
        c.text(&when, Font::Text, t.size.small * s, [l + w - aside - 12. * s, top, aside, h], Align::Right, t.text2)?;
    }
    let [x, y, w, h] = whole(p.person, s);
    let d = 28. * s;
    let round = [x + 6. * s, y + (h - d) / 2., d, d];
    if t.contrast { paint::outline(c, round, d / 2., s, t.edge)? } else { c.fill(round, d / 2., t.accent)? }
    let ink = if t.contrast { t.text } else { t.on_accent };
    let letters = initials(f.person);
    if letters.is_empty() { c.text("\u{E77B}", Font::Icon, 14. * s, round, Align::Center, ink)? } else { c.text(&letters, Font::Bold, 11. * s, round, Align::Center, ink)? }
    c.text(if f.person.is_empty() { "Your account" } else { f.person }, Font::Text, t.size.body * s, [x + 44. * s, y, w - 56. * s, h], Align::Left, t.text)?;
    for (b, a) in &p.buttons { c.text(button(*b).0, Font::Icon, 17. * s, whole(*a, s), Align::Center, t.text)? }
    Ok(())
}
/// The first letters of the first and the last name.
fn initials(name: &str) -> String {
    let mut w = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphabetic()));
    w.next().into_iter().chain(w.next_back()).flat_map(char::to_uppercase).collect()
}

/// The name of a pinned app below its icon, in two lines if it needs them.
fn draw_pin(g: &Gfx, c: &Canvas, t: &Theme, name: &str, s: f32) -> Result<()> {
    let (px, wide, line) = (t.size.small * s, (CELL[0] - 10.) * s, 15. * s);
    let all = wrap(g, name, Font::Text, px, wide);
    let first = &all[0];
    let mut y = (6. + ICON + 5.) * s;
    for text in [first.clone(), all[1..].join(" ")] {
        if !text.is_empty() { c.text(&text, Font::Text, px, [5. * s, y, wide, line], if g.text_width(&text, Font::Text, px) > wide { Align::Left } else { Align::Center }, t.text)? }
        y += line;
    }
    Ok(())
}
/// A letter or an app in the list.
fn draw_line(c: &Canvas, t: &Theme, line: &Line, list: &List, wide: f32, s: f32) -> Result<()> {
    match line {
        Line::Letter(l) => c.text(l, Font::Bold, t.size.small * s, [16. * s, 4. * s, 60. * s, 24. * s], Align::Left, t.text2),
        Line::App(i) => c.text(&list.apps[*i].name, Font::Text, t.size.body * s, [50. * s, 0., (wide - 70.) * s, ROW * s], Align::Left, t.text),
    }
}

/// The same places and the same drawing as on the screen, for looking at without one.
#[cfg(test)]
pub fn sketch(g: &Gfx, c: &Canvas, t: &Theme, p: &Plan, f: &Facts, lit: Option<Spot>, s: f32) -> Result<()> {
    let map = Map { plan: p, pins: f.pins.len(), files: f.files.len(), list: f.list, scroll: [0.; 2] };
    c.fill([0., 0., WIDTH * s, p.height * s], t.radius.panel * s, t.solid)?;
    draw_cards(c, t, p, s)?;
    if let Some(l) = lit { let a = whole(map.place(l).unwrap(), s); paint::lit(c, t, a, t.radius.small * s, false, s)?; paint::ring(c, t, a, t.radius.small * s, s)? }
    draw_text(g, c, t, p, f, s)?;
    let hue = |i: usize| { let h = (i * 37 % 100) as f32 / 100.; [0.25 + 0.6 * h, 0.7 - 0.4 * h, 0.35 + 0.5 * (1. - h), 1.] };
    c.within(whole(p.pins, s), |c| {
        for (i, a) in f.pins.iter().enumerate() {
            let [x, y, w, _] = map.place(Spot::Pin(i)).unwrap();
            c.at([x * s, y * s], |c| { c.fill([(w - ICON) / 2. * s, 6. * s, ICON * s, ICON * s], 11. * s, hue(i))?; draw_pin(g, c, t, &a.name, s) })?;
        }
        Ok(())
    })?;
    for (i, a) in p.files.iter().enumerate().take(f.files.len()) { c.fill([(a[0] + 12.) * s, (a[1] + 9.) * s, 18. * s, 22. * s], 3. * s, hue(i + 40))? }
    c.within(whole(p.apps, s), |c| {
        for (top, line) in &f.list.lines {
            if *top > p.apps[3] { break }
            c.at([p.apps[0] * s, (p.apps[1] + top) * s], |c| {
                if let Line::App(i) = line { c.fill([14. * s, 7. * s, SMALL * s, SMALL * s], 6. * s, hue(*i))? }
                draw_line(c, t, line, f.list, p.apps[2], s)
            })?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_id_leads_back() {
        for s in [Spot::Search, Spot::Pin(0), Spot::Pin(40), Spot::File(2), Spot::App(0), Spot::App(900), Spot::Person, Spot::Phone, Spot::Settings, Spot::Power] { assert_eq!(spot_of(id(s)), Some(s)) }
        for i in [0, 6, PINS, FILES, APPS, 9999] { assert_eq!(spot_of(i), None) }
    }
    #[test]
    fn names_become_initials() { for (n, i) in [("Ada Lovelace", "AL"), ("Mary Ann  Evans", "ME"), ("sam", "S"), ("", ""), ("42", "")] { assert_eq!(initials(n), i) } }
}
