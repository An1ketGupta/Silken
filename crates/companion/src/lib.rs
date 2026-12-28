//! The companion: a small figure at the bottom of the main screen that shows what goes on.
//!
//! Its eyes follow the pointer, it types along, and it says when Claude Code or Codex waits. It never knows what is typed,
//! only that something is. Every movement answers an event and ends soon after, so it costs nothing while nothing happens.
//!
//! Everything the mouse can do with it is in Settings too, and a waiting agent can be answered in the notch.
#![forbid(unsafe_code)]
mod bubble;
mod moves;

use bubble::{Bubble, Picked};
use moves::{Move, Moved};
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Canvas, Gfx, Scene};
use platform::idle::{self, Follow, Typing};
use platform::shell::{Monitor, pointer};
use platform::status::Watch;
use platform::window::{Kind, Surface, cancel_timer, timer};
use platform::{Event, Interface, Key, Rect, Result, WinId, apps, h};
use shell_core::companion::{self as rules, Around, Glance, Mood, Say};
use shell_core::settings::{Companion as Set, Friend};
use std::rc::Rc;
use ui::friend::{self, FEET, FRIENDS, GAZE, PAGE, Paints, SOLID};
use ui::menu::From;
use ui::look::Spring;
use ui::motion::{slide, v2, v3};
use ui::{Menu, Outcome, Row, Theme};

const TIMER_TYPES: usize = 120;
const TIMER_CHEERS: usize = 121;
const TIMER_SLEEP: usize = 122;
const TIMER_SAID: usize = 123;
const TIMER_BLINK: usize = 124;
/// After the pointer has come to rest it looks at the user, and blinks a few times. Then nothing moves any more. In milliseconds.
const BLINKS: [u32; 4] = [2200, 3100, 4600, 6200];
/// Pixels to a unit of the drawing.
const UNIT: f32 = 0.5;
/// After so many milliseconds without anybody it falls asleep.
const SLEEP: u32 = 5 * 60_000;
/// How long it goes on typing after the last sign of it, how long it is glad, and how long it speaks if it waits for no answer.
const TYPES: u32 = 1400;
const CHEERS: u32 = 4000;
const SPEAKS: u32 = 6000;
/// How far the pointer is from the eyes when they look to the side as far as they can.
const REACH: f32 = 340.;
/// A press that moves less than this is a click.
const DRAG: i32 = 5;

pub enum Request { /** Something was changed on itself. */ Set(Set), OpenSettings }

#[derive(Clone)]
enum Act { Who(Friend), Speaks, Home, Settings, Hide }

/// Its layers, from the back: the shadow, the figure with its arm, its eyes and what it wears, and what stays on the ground.
struct Figure {
    g: Rc<Gfx>, access: Access, input: Surface, _scene: Scene, picture: Surface,
    shadow: SpriteVisual, whole: ContainerVisual, body: SpriteVisual, arm: SpriteVisual, face: ContainerVisual, eyes: SpriteVisual, pupils: SpriteVisual, worn: SpriteVisual, around: SpriteVisual,
    moved: Moved, lids: Moved, wave: Moved,
    /// What was drawn last.
    drawn: Option<(Friend, Mood, u8, String, Paints)>,
}

struct Press { from: (i32, i32), at: f32, moved: bool, /** Where the pointer was last, and how fast it goes. */ last: i32, speed: f32 }

pub struct Companion {
    g: Rc<Gfx>,
    watch: Watch,
    control: WinId,
    theme: Theme,
    set: Set,
    /// Kept out of screenshots, like the notch.
    private: bool,
    monitor: Monitor,
    /// What the dock can be stood on: left, right and top.
    dock: Option<[f32; 3]>,
    figure: Figure,
    around: Around,
    glance: Option<Glance>,
    battery: Option<platform::status::Battery>,
    title: String,
    /// Another app has the whole screen, or the ambient screen is there.
    away: bool,
    covered: bool,
    follow: Option<Follow>,
    typing: Option<Typing>,
    press: Option<Press>,
    bubble: Option<(Bubble, Say)>,
    menu: Option<Menu<Act>>,
    /// Which thing it says next when clicked.
    turn: usize,
    /// How often it has typed and blinked.
    taps: usize,
    blinks: usize,
    /// Where the pointer was last.
    seen: (i32, i32),
    out: Vec<Request>,
}

impl Figure {
    fn new(g: &Rc<Gfx>) -> Result<Self> {
        let picture = Surface::new(Kind::Picture, "")?;
        let scene = g.scene(&picture)?;
        let input = Surface::new(Kind::Input, "Companion")?;
        let access = Access::new(&input);
        let group = |on: &VisualCollection| -> Result<ContainerVisual> { let v = g.comp.CreateContainerVisual()?; on.InsertAtTop(&v)?; Ok(v) };
        let layer = |on: &VisualCollection| -> Result<SpriteVisual> { let v = g.comp.CreateSpriteVisual()?; on.InsertAtTop(&v)?; Ok(v) };
        let root = scene.root.Children()?;
        let (shadow, whole, around) = (layer(&root)?, group(&root)?, layer(&root)?);
        let on = whole.Children()?;
        let (body, arm, face, worn) = (layer(&on)?, layer(&on)?, group(&on)?, layer(&on)?);
        let (eyes, pupils) = (layer(&face.Children()?)?, layer(&face.Children()?)?);
        let (moved, lids, wave) = (Moved::figure(&g.comp, &whole.cast()?, &shadow.cast()?)?, Moved::eyes(&g.comp, &face.cast()?)?, Moved::arm(&g.comp, &arm.cast()?)?);
        Ok(Self { g: g.clone(), access, input, _scene: scene, picture, shadow, whole, body, arm, face, eyes, pupils, worn, around, moved, lids, wave, drawn: None })
    }
    /// Draws what has changed. `level` is in percent.
    fn draw(&mut self, who: Friend, mood: Mood, level: u8, note: &str, p: Paints, s: f32) -> Result<()> {
        let now = Some((who, mood, level, note.to_string(), p));
        if self.drawn == now { return Ok(()) }
        self.drawn = now;
        let k = UNIT * s;
        let [w, h] = friend::size(k);
        let put = |v: &SpriteVisual, f: &dyn Fn(&Canvas) -> Result<()>| -> Result<()> { v.SetSize(v2(w, h))?; v.SetBrush(&self.g.draw(w, h, |c| friend::page(c, k, f))?) };
        put(&self.shadow, &friend::shadow)?;
        put(&self.body, &|c| friend::body(c, who, &p, mood, level as f32 / 100.))?;
        put(&self.arm, &|c| friend::arm(c, who, &p, mood))?;
        put(&self.eyes, &|c| friend::eyes(c, who, &p, mood))?;
        put(&self.pupils, &|c| friend::pupils(c, who, &p, mood, [0.; 2]))?;
        // What lies on the ground or flies about doesn't jump with it.
        let apart = matches!(mood, Mood::Types | Mood::Cheers);
        for (v, here) in [(&self.worn, !apart), (&self.around, apart)] { put(v, &|c| if here { friend::extra(c, who, &p, mood, note) } else { Ok(()) })? }
        let at = |[x, y]: [f32; 2]| v3((x - PAGE[0]) * k, (y - PAGE[1]) * k);
        self.whole.SetCenterPoint(at([100., FEET]))?;
        self.shadow.SetCenterPoint(at([100., FEET + 3.]))?;
        self.face.SetCenterPoint(at(friend::between(who)))?;
        self.arm.SetCenterPoint(at(friend::shoulder(who).0))?;
        self.moved.unit(k)
    }
    /// Goes over from one mood to another.
    fn turn(&self, was: Mood, mood: Mood, s: f32, t: &Theme) -> Result<()> {
        if !t.animate { return self.still() }
        let m = &self.moved;
        match (was, mood) {
            (_, Mood::Sleeps) => m.play(&moves::DOZE)?,
            (Mood::Sleeps, _) => m.play(&moves::WAKE)?,
            (_, Mood::Cheers) => m.play(&moves::CHEER)?,
            (_, Mood::Listens) => m.play(&moves::SWAY)?,
            (_, Mood::Dry) => m.play(&moves::SAG)?,
            // It doesn't jump each time somebody writes a word.
            (Mood::Types, Mood::Watches | Mood::Focuses) | (_, Mood::Types) => {}
            _ => m.play(&moves::HOP)?,
        }
        self.lids.run("open", moves::OPEN)?;
        let way = friend::shoulder(self.drawn.as_ref().map_or(Friend::Drop, |d| d.0)).1;
        if mood == Mood::Calls { self.wave.run("wave", if way < 0. { moves::WAVE_LEFT } else { moves::WAVE })? } else { self.wave.still(&[("wave", 0.)])? }
        let k = UNIT * s;
        let at = |x: f32, y: f32| ((x - PAGE[0]) * k, (y - PAGE[1]) * k);
        let (g, worn, around, soft) = (&self.g.comp, self.worn.cast()?, self.around.cast()?, t.springs.panel);
        match mood {
            Mood::Watches => Ok(()),
            Mood::Types => moves::pop(g, &around, at(100., FEET), 0.75, soft),
            Mood::Cheers => moves::burst(g, &around, at(100., 90.), CHEERS - 200),
            Mood::Listens => moves::pop(g, &worn, at(100., 80.), 1.18, soft),
            Mood::Focuses => moves::pop(g, &worn, at(216., 146.), 0.4, t.springs.release),
            Mood::Calls => moves::pop(g, &worn, at(228., 26.), 0.3, t.springs.release),
            Mood::Dry => moves::pop(g, &worn, at(209., 44.), 0.5, soft),
            Mood::Sleeps => moves::pop(g, &worn, at(170., 60.), 0.5, Spring { period: 220, damping: 1. }),
        }
    }
    /// Everything where it belongs, without moving there.
    fn still(&self) -> Result<()> {
        self.moved.still(&[("tall", 0.), ("high", 0.), ("turn", 0.), ("lean", 0.)])?;
        self.lids.still(&[("open", 1.)])?;
        self.wave.still(&[("wave", 0.)])?;
        for v in [&self.worn, &self.around] { v.StopAnimation(h!("Opacity"))?; v.SetOpacity(1.)? }
        Ok(())
    }
    /// Puts its feet somewhere on the screen.
    fn stand(&self, [x, y]: [f32; 2], s: f32) {
        let k = UNIT * s;
        let [w, h] = friend::size(k);
        let area = |[l, t, w, h]: [f32; 4]| { let (l, t) = ((x + (l - 100.) * k).round() as i32, (y + (t - FEET - 4.) * k).round() as i32); Rect::new(l, t, l + w.round() as i32, t + h.round() as i32) };
        self.picture.place(area([PAGE[0], PAGE[1], w, h]));
        self.input.place(area([SOLID[0], SOLID[1], SOLID[2] * k, (SOLID[3] + 4.) * k]));
    }
    fn show(&self, on: bool) { self.picture.show(on); self.input.show(on) }
    /// `time` is how long the eyes take. The figure leans a little to where they look.
    fn look(&self, [x, y]: [f32; 2], s: f32, time: u32, animate: bool) -> Result<()> {
        let k = UNIT * s;
        if animate { self.moved.lean(x * 3.2)? }
        slide(&self.g.comp, &self.pupils.cast()?, v3(x * GAZE[0] * k, y * GAZE[1] * k), time, animate)
    }
    fn play(&self, m: &Move, t: &Theme) -> Result<()> { if t.animate { self.moved.play(m) } else { Ok(()) } }
    fn blink(&self, t: &Theme) -> Result<()> { if t.animate { self.lids.run("open", moves::BLINK) } else { Ok(()) } }
}

impl Companion {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: Rc<Gfx>, watch: Watch, control: WinId, theme: Theme, set: Set, private: bool, monitor: Monitor) -> Result<Self> {
        let mut me = Self::build(g, watch, control, theme, set, private, monitor)?;
        me.watch.friend(true);
        // The others have heard it already.
        me.watch.resend();
        me.appear()?;
        me.rest();
        Ok(me)
    }
    /// Everything but showing it.
    fn build(g: Rc<Gfx>, watch: Watch, control: WinId, theme: Theme, set: Set, private: bool, monitor: Monitor) -> Result<Self> {
        let figure = Figure::new(&g)?;
        let mut me = Self { g, watch, control, theme, set, private, monitor, dock: None, figure, around: Around::default(), glance: None, battery: None, title: String::new(), away: false, covered: false, follow: None, typing: None, press: None, bubble: None, menu: None, turn: 0, taps: 0, blinks: 0, seen: pointer(), out: vec![] };
        me.draw()?;
        me.place();
        Ok(me)
    }
    pub fn requests(&mut self) -> Vec<Request> { std::mem::take(&mut self.out) }

    /// Call when a setting, the look or the monitors changed.
    pub fn update(&mut self, theme: Theme, set: Set, private: bool, monitor: Monitor) -> Result<()> {
        if self.theme == theme && self.set == set && self.private == private && self.monitor.same(&monitor) { return Ok(()) }
        let hops = self.set.who != set.who;
        if self.theme != theme || self.private != private || !set.speaks { self.bubble = None }
        self.menu = None;
        (self.theme, self.set, self.private, self.monitor) = (theme, set, private, monitor);
        self.figure.drawn = None;
        self.draw()?;
        self.place();
        if !self.theme.animate { return self.figure.still() }
        if hops { self.figure.play(&moves::COME, &self.theme)? }
        Ok(())
    }

    fn s(&self) -> f32 { self.monitor.scale }
    fn floor(&self) -> [f32; 3] { let r = self.monitor.free; [r.left as f32, r.right as f32, r.bottom as f32] }
    fn feet(&self) -> [f32; 2] { rules::stand(self.set.at.unwrap_or(rules::HOME), SOLID[2] * UNIT * self.s(), self.floor(), self.dock) }
    fn place(&mut self) {
        self.figure.stand(self.feet(), self.s());
        if let Some((b, _)) = &self.bubble { b.place(self.head(), self.monitor.free) }
    }
    /// Just above its head, where the bubble points to.
    fn head(&self) -> [f32; 2] { let ([x, y], k) = (self.feet(), UNIT * self.s()); [x, y - (FEET - 4.) * k] }

    /// Where the dock is that it can stand on. Cheap if nothing changed.
    pub fn dock(&mut self, top: Option<[f32; 3]>) -> Result<()> {
        if self.dock == top { return Ok(()) }
        let was = self.feet();
        self.dock = top;
        if self.press.is_some() || self.feet() == was { return Ok(()) }
        self.place();
        if self.seen() { self.figure.play(&moves::LAND, &self.theme) } else { Ok(()) }
    }
    /// Whether the ambient screen is there.
    pub fn cover(&mut self, on: bool) -> Result<()> { if self.covered == on { return Ok(()) } self.covered = on; self.appear() }
    fn seen(&self) -> bool { !self.away && !self.covered }
    /// Comes or goes. Nothing is listened to that it wouldn't show.
    fn appear(&mut self) -> Result<()> {
        let on = self.seen();
        self.figure.show(on);
        if on == self.follow.is_some() && on == self.typing.is_some() { return Ok(()) }
        if on { (self.follow, self.typing) = (Follow::new(), Some(Typing::new())); self.figure.play(&moves::COME, &self.theme)?; self.look(pointer())?; self.awake(); return self.call() }
        (self.follow, self.typing, self.bubble, self.menu, self.press) = (None, None, None, None, None);
        Ok(())
    }

    fn draw(&mut self) -> Result<()> {
        let mood = self.around.mood();
        let was = self.figure.drawn.as_ref().map(|d| d.1);
        let level = self.battery.map_or(100, |b| b.percent);
        let note = match mood { Mood::Dry => format!("{level}%"), Mood::Focuses => self.glance.as_ref().and_then(|g| g.timer.as_ref()).map_or(String::new(), |t| t.text.trim_end_matches(" min").into()), _ => String::new() };
        let s = self.s();
        self.figure.draw(self.set.who, mood, level, &note, Paints::of(&self.theme), s)?;
        if let Some(was) = was && was != mood { self.look(self.seen)?; self.figure.turn(was, mood, s, &self.theme)?; self.awake() }
        let name = FRIENDS.iter().find(|f| f.0 == self.set.who).map_or("", |f| f.1);
        let doing = match mood { Mood::Watches => "watches you", Mood::Listens => "listens to music", Mood::Focuses => "focuses with you", Mood::Types => "types along", Mood::Dry => "the battery is nearly empty", Mood::Sleeps => "sleeps", Mood::Cheers => "is glad", Mood::Calls => "an agent waits for you" };
        let a = self.figure.input.area();
        let button = Control::new(1, format!("{name}, {doing}"), Role::Button, Rect::new(0, 0, a.width(), a.height())).help("Its menu is in Settings too, under Companion");
        self.figure.access.set("Companion", Role::Window, &[button], 0);
        Ok(())
    }
    fn look(&mut self, at: (i32, i32)) -> Result<()> {
        self.seen = at;
        let ([x, y], k) = (self.feet(), UNIT * self.s());
        let [_, ey] = friend::between(self.set.who);
        let to = if self.around.mood().sees() { rules::gaze((at.0 as f32 - x, at.1 as f32 - (y - (FEET - ey) * k)), REACH * self.s()) } else { [0.; 2] };
        self.figure.look(to, self.s(), 150, self.theme.animate)
    }
    /// Something happened, so it blinks again for a while.
    fn awake(&mut self) { if self.theme.animate && self.around.mood().sees() { self.blinks = 0; timer(self.control, TIMER_BLINK, BLINKS[0]) } else { cancel_timer(self.control, TIMER_BLINK) } }
    fn blink(&mut self) -> Result<()> {
        cancel_timer(self.control, TIMER_BLINK);
        if !self.seen() || !self.around.mood().sees() || self.press.is_some() { return Ok(()) }
        self.blinks += 1;
        if let Some(ms) = BLINKS.get(self.blinks) { timer(self.control, TIMER_BLINK, *ms) }
        // It has looked long enough at a pointer that rests.
        if self.blinks == 1 { self.figure.look([0., 0.1], self.s(), 420, self.theme.animate)? }
        self.figure.blink(&self.theme)
    }
    /// Somebody is there.
    fn stir(&mut self) -> Result<()> { if std::mem::take(&mut self.around.away) { self.rest(); return self.draw() } Ok(()) }
    /// Waits until it may sleep.
    fn rest(&self) { timer(self.control, TIMER_SLEEP, SLEEP.saturating_sub(idle::idle()).max(1000)) }

    fn say(&mut self, what: Say) -> Result<()> {
        if !self.seen() { return Ok(()) }
        if self.bubble.as_ref().is_some_and(|b| b.1 == what) { return Ok(()) }
        self.bubble = None;
        let b = Bubble::new(&self.g, &self.theme, self.s(), &what)?;
        b.private(self.private);
        b.place(self.head(), self.monitor.free);
        b.show(&self.g, &self.theme)?;
        cancel_timer(self.control, TIMER_SAID);
        if what.window.is_none() { timer(self.control, TIMER_SAID, SPEAKS) }
        self.bubble = Some((b, what));
        Ok(())
    }
    /// Says who waits, if anyone does.
    fn call(&mut self) -> Result<()> {
        let waits = self.glance.as_ref().and_then(|g| g.waits.as_ref()).map(rules::calls);
        match waits { Some(w) if self.set.speaks => self.say(w), Some(_) => Ok(()), None => { if self.bubble.as_ref().is_some_and(|b| b.1.window.is_some()) { self.bubble = None } Ok(()) } }
    }
    /// What it says when clicked, one thing after another.
    fn chat(&mut self) -> Result<()> {
        if self.around.waits { return match self.glance.as_ref().and_then(|g| g.waits.as_ref()).map(rules::calls) { Some(w) => self.say(w), None => Ok(()) } }
        if self.bubble.take().is_some() { return Ok(()) }
        let mut all = vec![];
        if let Some(g) = &self.glance {
            if let Some((t, _)) = g.tasks.first() { all.push(("Next on your list".to_string(), format!("{}.", t.title.trim_end_matches('.')))) }
            if let Some(t) = &g.timer { all.push((t.name.to_string(), format!("{}.", t.said))) }
        }
        if let Some(b) = self.battery { all.push((format!("I'm {}% full", b.percent), if b.plugged_in { "And drinking.".into() } else { idle::battery_lasts().map_or("As full as your battery.".into(), |m| format!("That lasts for about {}.", shell_core::task::span(m))) })) }
        if self.around.plays && !self.title.is_empty() { all.push(("I like this one".to_string(), self.title.clone())) }
        if all.is_empty() { all.push(("Hello!".to_string(), "I'm here if you need me.".to_string())) }
        let (title, more) = all.swap_remove(self.turn % all.len());
        self.turn += 1;
        self.say(Say { title, more, window: None })
    }

    /// What the notch knows, or nothing without one. Call before [`Self::handle`] if it may have changed.
    pub fn tell(&mut self, now: Option<&Glance>) -> Result<()> {
        if self.glance.as_ref() == now { return Ok(()) }
        let Some(now) = now else {
            self.glance = None;
            (self.around.focus, self.around.waits) = (false, false);
            self.draw()?;
            return self.call();
        };
        let was = self.glance.replace(now.clone());
        let new = was.as_ref().and_then(|w| rules::news(w, now));
        (self.around.focus, self.around.waits) = (now.focus, now.waits.is_some());
        if new.is_some() { self.around.cheers = true; timer(self.control, TIMER_CHEERS, CHEERS) }
        self.draw()?;
        if was.map(|w| w.waits) != Some(now.waits.clone()) { self.call()? }
        match new { Some(n) if self.set.speaks && !self.around.waits => self.say(n), _ => Ok(()) }
    }

    fn change(&mut self, f: impl FnOnce(&mut Set)) { let mut s = self.set.clone(); f(&mut s); self.out.push(Request::Set(s)) }
    fn act(&mut self, a: Act) {
        match a {
            Act::Who(w) => self.change(|s| s.who = w),
            Act::Speaks => self.change(|s| s.speaks ^= true),
            Act::Home => self.change(|s| s.at = None),
            Act::Hide => self.change(|s| s.enabled = false),
            Act::Settings => self.out.push(Request::OpenSettings),
        }
    }
    fn open_menu(&mut self) -> Result<()> {
        self.bubble = None;
        let mut rows: Vec<Row<Act>> = FRIENDS.iter().map(|(f, name)| Row::check(*name, *f == self.set.who, Act::Who(*f))).collect();
        rows.extend([Row::Line, Row::check("Says things", self.set.speaks, Act::Speaks)]);
        if self.set.at.is_some() { rows.push(Row::new("Back to its place", Act::Home)) }
        rows.extend([Row::new("Settings", Act::Settings), Row::Line, Row::new("Hide", Act::Hide)]);
        let [x, y] = self.head();
        self.menu = Some(Menu::open(&self.g, &self.theme, self.s(), "Companion", (x as i32, y as i32), From::Above, self.monitor.free, rows, false)?);
        Ok(())
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        if let Some(m) = &mut self.menu {
            match m.handle(&self.g, e)? { Outcome::Open => {} Outcome::Closed => self.menu = None, Outcome::Picked(a) => { self.menu = None; self.act(a) } }
        }
        if let Some((b, what)) = &mut self.bubble {
            match b.handle(&self.g, &self.theme, e)? {
                Some(Picked::Go) => { if let Some(w) = what.window && platform::agents::there(w) { apps::focus(w) } self.bubble = None }
                Some(Picked::Later) => self.bubble = None,
                None => {}
            }
        }
        let me = self.figure.input.id();
        match *e {
            Event::Pointer(x, y) => { self.stir()?; self.awake(); return self.look((x, y)) }
            Event::Timer(TIMER_BLINK) => return self.blink(),
            Event::Typing => {
                self.stir()?;
                timer(self.control, TIMER_TYPES, TYPES);
                if !std::mem::replace(&mut self.around.types, true) { return self.draw() }
                // It types along, with one hand and then the other.
                if self.around.mood() == Mood::Types { self.awake(); self.taps += 1; return self.figure.play(&moves::TAPS[self.taps % 2], &self.theme) }
            }
            Event::Timer(TIMER_TYPES) => { self.around.types = false; return self.draw() }
            Event::Timer(TIMER_CHEERS) => { self.around.cheers = false; return self.draw() }
            Event::Timer(TIMER_SAID) => if self.bubble.as_ref().is_some_and(|b| b.1.window.is_none()) { self.bubble = None },
            Event::Timer(TIMER_SLEEP) => {
                let away = idle::idle() + 1000 >= SLEEP && !idle::screen_needed();
                if !away { if idle::idle() + 1000 >= SLEEP { timer(self.control, TIMER_SLEEP, 60_000) } else { self.rest() } }
                if std::mem::replace(&mut self.around.away, away) != away { return self.draw() }
            }
            Event::Status(ref s) => {
                self.battery = s.battery;
                let playing = s.media.as_ref().filter(|m| m.playing);
                let title = playing.map_or(String::new(), |m| m.title.clone());
                let other = title != self.title;
                self.title = title;
                let was = self.around.mood();
                (self.around.plays, self.around.dry) = (playing.is_some(), s.battery.is_some_and(|b| b.percent <= rules::DRY && !b.plugged_in));
                self.draw()?;
                // The next song.
                if other && (was, self.around.mood()) == (Mood::Listens, Mood::Listens) { return self.figure.play(&moves::SWAY, &self.theme) }
                return Ok(());
            }
            Event::Foreground | Event::Fullscreen { .. } | Event::WindowList(_) => {
                if matches!(e, Event::Foreground) {
                    if let Some(t) = &mut self.typing { t.follow() }
                    if idle::idle() < 1000 { self.stir()? }
                }
                let away = apps::fullscreen_on(self.monitor.rect);
                if std::mem::replace(&mut self.away, away) != away { return self.appear() }
            }
            Event::Down { win, .. } if win == me => {
                let from = pointer();
                self.press = Some(Press { from, at: self.feet()[0], moved: false, last: from.0, speed: 0. });
                if self.theme.animate { return self.figure.moved.squeeze(true, self.theme.springs.place) }
            }
            Event::Move { win, .. } if win == me => {
                let now = pointer();
                let (floor, Some(p)) = (self.floor(), &mut self.press) else { return Ok(()) };
                let begins = !p.moved && (now.0 - p.from.0).abs() > DRAG;
                p.moved |= begins;
                if !p.moved { return Ok(()) }
                p.speed = p.speed * 0.7 + (now.0 - std::mem::replace(&mut p.last, now.0)) as f32 * 0.3;
                let (at, swing) = (rules::at(p.at + (now.0 - p.from.0) as f32, floor), (p.speed / self.monitor.scale * 1.3).clamp(-13., 13.));
                self.set.at = Some(at);
                self.place();
                if self.theme.animate {
                    if begins { self.figure.moved.squeeze(false, self.theme.springs.release)?; self.figure.moved.lift(true)? }
                    return self.figure.moved.swing(swing);
                }
            }
            Event::Up { win, .. } if win == me => {
                let Some(p) = self.press.take() else { return Ok(()) };
                if p.moved { let at = self.set.at; self.change(|s| s.at = at); return self.figure.play(&moves::LAND, &self.theme) }
                self.figure.play(&moves::HOP, &self.theme)?;
                return self.chat();
            }
            // It was let go somewhere else.
            Event::Leave { win } if win == me => if self.press.take().is_some() { return self.figure.play(&moves::LAND, &self.theme) },
            Event::RightUp { win, .. } if win == me => { if self.press.take().is_some() { self.figure.play(&moves::LAND, &self.theme)? } return self.open_menu() }
            Event::Access { win, focus: false, .. } if win == me => return self.chat(),
            Event::Key { win, key: Key::Enter, .. } if win == me => return self.chat(),
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Companion { fn drop(&mut self) { for t in [TIMER_TYPES, TIMER_CHEERS, TIMER_SLEEP, TIMER_SAID, TIMER_BLINK] { cancel_timer(self.control, t) } self.watch.friend(false) } }

#[cfg(test)]
mod tests;
