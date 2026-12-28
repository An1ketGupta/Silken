//! The ambient screen: a clock and a few things worth a glance, shown on every monitor while nobody uses the PC.
//!
//! It isn't a lock screen. The first key, click or real movement of the mouse sends it away, and Windows locks the PC and
//! turns its screens off as always. Nothing is checked while the PC is in use: a timer waits as long as the user has
//! chosen, and then looks how long nobody has touched anything.
#![forbid(unsafe_code)]
mod paint;

pub use paint::View;
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Gfx, Scene};
use platform::shell::{Monitor, pointer};
use platform::status::{Status, Want, Watch};
use platform::system::{self, Awake};
use platform::window::{Keys, Kind, Surface, cancel_timer, timer};
use platform::worker::{self, Job, Worker};
use platform::{Event, Interface, Rect, Result, WinId, apps, idle};
use shell_core::ambient::{self as rules, Next};
use shell_core::apps::Handle;
use shell_core::companion::Glance;
use shell_core::scene::Picture;
use shell_core::settings::{Ambient as Set, Layout};
use std::rc::Rc;
use ui::{Theme, look::Look, motion::{fade, v2, v3}};

const TIMER_IDLE: usize = 110;
const TIMER_MINUTE: usize = 111;
const TIMER_GONE: usize = 112;
/// The control center closes when we come, and stops the search for devices. Ours begins after that.
const TIMER_ASK: usize = 113;
/// Milliseconds it takes to come. It goes much faster.
const COMING: u32 = 900;
/// The wallpaper of the dark layout. It has only a ring in the theme's own colour.
const NIGHT: &str = "night";

struct Screen { access: Access, scene: Scene, surface: Surface, monitor: Monitor, on: SpriteVisual }

struct Shown {
    /// The first one has everything on it and takes the keyboard. The others only show the wallpaper.
    screens: Vec<Screen>,
    how: Layout,
    /// Where the pointer was.
    from: (i32, i32),
    back: Handle,
    _awake: Option<Awake>,
}

pub struct Ambient {
    g: Rc<Gfx>,
    worker: Worker,
    watch: Watch,
    control: WinId,
    /// Always the dark side of the user's theme.
    theme: Theme,
    look: &'static Look,
    set: Set,
    monitors: Vec<Monitor>,
    status: Status,
    glance: Glance,
    /// The layout to show as soon as its wallpapers are there.
    coming: Option<Layout>,
    /// The user asked for it, so it comes whether anybody is there or not, and in the layout they chose at any hour.
    asked: bool,
    shown: Option<Shown>,
    closing: Vec<Screen>,
}

/// The theme's own and not one the user chose, or every theme would look the same at night.
fn light(l: &Look) -> u32 { let [r, g, b] = l.dark.accent.map(u32::from); r << 16 | g << 8 | b }

impl Ambient {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: Rc<Gfx>, worker: Worker, watch: Watch, control: WinId, theme: Theme, look: &'static Look, set: Set, monitors: &[Monitor]) -> Self {
        // The others have heard it already.
        watch.resend();
        let me = Self { g, worker, watch, control, theme, look, set, monitors: monitors.to_vec(), status: Status::default(), glance: Glance::default(), coming: None, asked: false, shown: None, closing: vec![] };
        me.wait(me.first());
        me
    }
    /// Call when a setting, the look or the monitors changed.
    pub fn update(&mut self, theme: Theme, look: &'static Look, set: Set, monitors: &[Monitor]) {
        if self.theme == theme && self.look.id == look.id && self.set == set && self.monitors.len() == monitors.len() && self.monitors.iter().zip(monitors).all(|(a, b)| a.same(b)) { return }
        let shown = self.shown.take();
        self.stop(shown.is_some());
        (self.theme, self.look, self.set, self.monitors, self.coming) = (theme, look, set, monitors.to_vec(), None);
        self.closing.clear();
        self.wait(self.first());
    }
    pub fn is_open(&self) -> bool { self.shown.is_some() }

    fn first(&self) -> u32 { match rules::next(0, self.set.after, false) { Next::Wait(ms) => ms, Next::Show => 1 } }
    fn wait(&self, ms: u32) { timer(self.control, TIMER_IDLE, ms) }
    fn next(&self) -> Next {
        let quiet = idle::idle();
        // Only asked once the time is up.
        let busy = quiet >= self.set.after * 60_000 && (self.set.plugged && !idle::plugged_in() || idle::screen_needed() || idle::locked() || self.monitors.iter().any(|m| apps::fullscreen_on(m.rect)));
        rules::next(quiet, self.set.after, busy)
    }

    /// Shows it now, whether the time is up or not.
    pub fn show_now(&mut self) -> Result<()> { if self.shown.is_some() || self.coming.is_some() { return Ok(()) } self.asked = true; self.prepare(Some(self.set.layout)) }
    /// Asks for the wallpapers, which take a moment.
    fn prepare(&mut self, how: Option<Layout>) -> Result<()> {
        let how = how.unwrap_or_else(|| rules::layout(&self.set, idle::hour().0));
        self.coming = Some(how);
        // High contrast has no pictures behind text.
        if self.theme.contrast { return self.open(how, &[]) }
        let wall = if how == Layout::Night { (NIGHT, Picture::Night(light(self.look))) } else { (self.look.id, self.look.wall) };
        let mut all: Vec<(worker::Scene, Picture)> = vec![];
        for (n, m) in self.monitors.iter().enumerate() {
            let k = (wall.0, true, (m.rect.width() as u32, m.rect.height() as u32));
            // At night the other screens stay black.
            if (how != Layout::Night || n == 0) && !all.iter().any(|a| a.0 == k) { all.push((k, wall.1)) }
        }
        self.worker.send(Job::Scenes(all));
        Ok(())
    }

    fn open(&mut self, how: Layout, walls: &[(worker::Scene, Vec<u8>)]) -> Result<()> {
        self.coming = None;
        // One layout can follow another. The old one stays below until the new one is there.
        let old = self.shown.take();
        let back = old.as_ref().map_or_else(|| apps::front().map_or(0, |f| f.0), |o| o.back);
        if let Some(o) = old { self.closing = o.screens; timer(self.control, TIMER_GONE, COMING + 50) }
        let mut screens = vec![];
        for (n, m) in self.monitors.iter().enumerate() {
            let size = (m.rect.width() as u32, m.rect.height() as u32);
            let wall = walls.iter().find(|w| w.0.2 == size && (how != Layout::Night || n == 0)).map(|w| &w.1[..]);
            screens.push(Screen::new(&self.g, &self.theme, *m, n == 0, how, wall)?);
        }
        let awake = (self.set.awake && idle::plugged_in()).then(Awake::new).flatten();
        self.shown = Some(Shown { screens, how, from: pointer(), back, _awake: awake });
        self.fill()?;
        let Some(o) = &self.shown else { return Ok(()) };
        for s in o.screens.iter().rev() {
            s.surface.show(true);
            if self.theme.animate { fade(&self.g.comp, &s.scene.root.cast()?, 1., COMING)? } else { s.scene.root.SetOpacity(1.)? }
        }
        if let Some(s) = o.screens.first() { s.surface.take_over(); }
        timer(self.control, TIMER_MINUTE, system::clock().1);
        if self.set.battery || self.set.music { timer(self.control, TIMER_ASK, 600) }
        Ok(())
    }

    fn view(&self) -> View {
        let (st, today) = (&self.status, system::today());
        View {
            clock: rules::digits(&system::time_of(system::now() as i64)), today, week: system::week(), battery: st.battery, lasts: idle::battery_lasts(),
            devices: st.devices.iter().filter(|d| d.connected).filter_map(|d| Some((d.name.clone(), d.battery?))).collect(),
            media: st.media.clone().filter(|m| m.playing && !m.title.is_empty()), now: system::now_ms(), glance: self.glance.clone(), calendar: true,
        }.only(&self.set)
    }
    /// Draws the first screen again.
    fn fill(&mut self) -> Result<()> {
        let v = self.view();
        let Some(o) = &mut self.shown else { return Ok(()) };
        let Some(s) = o.screens.first_mut() else { return Ok(()) };
        s.fill(&self.g, &self.theme, o.how, &v)
    }

    /// Lets go of what was only needed while it was there.
    fn stop(&self, was: bool) { for t in [TIMER_MINUTE, TIMER_ASK] { cancel_timer(self.control, t) } if was { self.watch.open(Want::Nothing) } }
    fn leave(&mut self, give_back: bool) -> Result<()> {
        self.coming = None;
        self.wait(self.first());
        let Some(o) = self.shown.take() else { return Ok(()) };
        self.stop(true);
        for s in &o.screens { fade(&self.g.comp, &s.scene.root.cast()?, 0., if self.theme.animate { self.theme.time.close } else { 1 })? }
        self.closing = o.screens;
        timer(self.control, TIMER_GONE, self.theme.time.close + 20);
        // The keyboard goes back at once, so that typing isn't lost.
        if give_back { platform::shell::give_to(o.back, self.control) }
        Ok(())
    }

    /// What the notch knows. Call before [`Self::handle`] if it may have changed.
    pub fn tell(&mut self, glance: &Glance) -> Result<()> {
        if self.glance == *glance { return Ok(()) }
        self.glance.clone_from(glance);
        self.fill()
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        match e {
            Event::Status(s) => {
                let same = (&s.battery, &s.media, &s.devices) == (&self.status.battery, &self.status.media, &self.status.devices);
                self.status = s.clone();
                if !same { return self.fill() }
            }
            Event::Timer(TIMER_IDLE) if self.shown.is_none() => match self.next() {
                Next::Wait(ms) => self.wait(ms),
                Next::Show => { self.asked = false; self.prepare(None)?; if self.shown.is_none() { self.wait(60_000) } }
            },
            Event::Scenes(all) => {
                let Some(how) = self.coming else { return Ok(()) };
                let id = if how == Layout::Night { NIGHT } else { self.look.id };
                let first = self.monitors.first().map(|m| (m.rect.width() as u32, m.rect.height() as u32));
                // Settings asks for small ones too.
                if !all.iter().any(|w| w.0.0 == id && w.0.1 && Some(w.0.2) == first) { return Ok(()) }
                // Somebody came back while it was drawn. The timer looks again.
                if self.shown.is_none() && !self.asked && self.next() != Next::Show { self.coming = None; return Ok(()) }
                return self.open(how, all);
            }
            Event::Timer(TIMER_MINUTE) if self.shown.is_some() => {
                timer(self.control, TIMER_MINUTE, system::clock().1);
                // Late in the evening it may turn into the dark one.
                let how = if self.asked { self.set.layout } else { rules::layout(&self.set, idle::hour().0) };
                if self.shown.as_ref().is_some_and(|o| o.how != how) && self.coming.is_none() && !self.theme.contrast { self.prepare(Some(how))?; }
                return self.fill();
            }
            Event::ClockChanged => return self.fill(),
            Event::Timer(TIMER_ASK) if self.shown.is_some() => self.watch.open(Want::Ambient),
            Event::Timer(TIMER_GONE) => self.closing.clear(),
            _ => {}
        }
        let Some(o) = &self.shown else { return Ok(()) };
        let ours = |w: &WinId| o.screens.iter().any(|s| s.surface.id() == *w);
        match e {
            Event::Move { win, .. } if ours(win) => {
                let k = o.screens.iter().find(|s| s.surface.id() == *win).map_or(1., |s| s.monitor.scale);
                if rules::woke(o.from, pointer(), k) { return self.leave(true) }
            }
            Event::Down { win, .. } | Event::RightUp { win, .. } | Event::Wheel { win, .. } | Event::Woken { win } | Event::Close { win } | Event::Access { win, focus: false, .. } if ours(win) => return self.leave(true),
            // Something else came to the front, such as a call.
            Event::Deactivated { win } if ours(win) => return self.leave(false),
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Ambient { fn drop(&mut self) { cancel_timer(self.control, TIMER_IDLE); self.stop(self.shown.is_some()) } }

impl Screen {
    fn new(g: &Gfx, t: &Theme, monitor: Monitor, main: bool, how: Layout, wall: Option<&[u8]>) -> Result<Self> {
        let surface = Surface::new(if main { Kind::Popup } else { Kind::Panel }, "Ambient screen")?;
        surface.keys(Keys::Waking);
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        scene.root.SetOpacity(0.)?;
        let all = scene.root.Children()?;
        let (w, h) = (monitor.rect.width() as f32, monitor.rect.height() as f32);
        let full = |b: &CompositionBrush| -> Result<SpriteVisual> { let v = g.comp.CreateSpriteVisual()?; v.SetSize(v2(w, h))?; v.SetBrush(b)?; all.InsertAtTop(&v)?; Ok(v) };
        full(&g.solid(if t.contrast { t.solid } else { [0., 0., 0., 1.] })?.cast()?)?;
        if let Some(px) = wall { full(&g.draw(w, h, |c| c.photo(px, (w as u32, h as u32), [0., 0.], 0.))?.cast()?)?; }
        if main && wall.is_some() && how != Layout::Night {
            // One narrow strip, stretched over the screen.
            let dark = paint::shade(how).map(|a| [0.02, 0.03, 0.05, a]);
            let b = g.draw(8., h, |c| c.fade_path(&c.path(&format!("M0 0 L8 0 L8 {h} L0 {h}Z"))?, (0., h), &dark))?;
            b.SetStretch(CompositionStretch::Fill)?;
            full(&b.cast()?)?;
        }
        let on = g.comp.CreateSpriteVisual()?;
        on.SetSize(v2(w, h))?;
        all.InsertAtTop(&on)?;
        surface.place(monitor.rect);
        Ok(Self { access, scene, surface, monitor, on })
    }
    fn fill(&mut self, g: &Gfx, t: &Theme, how: Layout, v: &View) -> Result<()> {
        let r = self.monitor.rect;
        let (w, h) = (r.width() as f32, r.height() as f32);
        self.on.SetBrush(&g.draw(w, h, |c| paint::draw(c, g, t, how, (w, h), v))?)?;
        let [x, y] = if how == Layout::Night { [0.; 2] } else { rules::wander((v.now / 60_000) as u32 % 100_000).map(|n| (n * paint::unit((w, h))).round()) };
        self.on.SetOffset(v3(x, y))?;
        // One button, so that assistive tools can send it away too.
        let said = Control::new(1, format!("{}, {}. Press any key to go back", v.clock, system::written(v.today, "dddd, d MMMM")), Role::Button, Rect::new(0, 0, r.width(), r.height()));
        self.access.set("Ambient screen", Role::Window, &[said], 1);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
