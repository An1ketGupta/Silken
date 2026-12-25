//! The window overview: every open window as a live picture, on the monitor it belongs to.
//!
//! Windows draws the live pictures above everything else in our window. Titles and buttons
//! therefore go beside a picture, never on it.
#![forbid(unsafe_code)]
mod screen;

use platform::gfx::Gfx;
use platform::shell::Monitor;
use platform::window::{cancel_timer, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Key, Result, WinId, apps};
use screen::Screen;
use shell_core::apps::{App, Handle, Window};
use shell_core::overview::{Area, Way, keep_order, toward};
use std::{collections::HashMap, rc::Rc};
use ui::Theme;
use ui::motion::fade;

const TIMER_GONE: usize = 50;
const TIMER_ASK: usize = 51;
pub const HOTKEY: i32 = 5;

/// Icons by app and size.
type Icons = HashMap<(String, u32), platform::comp::CompositionSurfaceBrush>;

/// One window, as shown.
struct Tile {
    window: Handle,
    title: String,
    app: App,
    minimized: bool,
    /// The monitor it is on, and its place there.
    screen: usize,
    at: usize,
}

/// What the pointer or the keyboard is on: a window, or the button that closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot { tile: usize, close: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer { Stay, /** Leave without choosing. */ Back, Choose(Handle), Close(Handle) }

struct Open {
    /// The first one takes the keyboard.
    screens: Vec<Screen>,
    /// In reading order, monitor by monitor.
    tiles: Vec<Tile>,
    order: Vec<Handle>,
    lit: Option<Spot>,
    keyboard: bool,
    pressed: Option<Option<Spot>>,
    /// The app that gets the keyboard back.
    back: Handle,
}

pub struct Overview {
    g: Rc<Gfx>,
    worker: Worker,
    control: WinId,
    theme: Theme,
    monitors: Vec<Monitor>,
    windows: Vec<Window>,
    icons: Icons,
    open: Option<Open>,
    /// Fading out.
    closing: Vec<Screen>,
    /// Told to close, but it may first ask about unsaved work.
    asked: Option<Handle>,
}

impl Overview {
    pub fn new(g: Rc<Gfx>, worker: Worker, control: WinId, theme: Theme, monitors: &[Monitor]) -> Self {
        worker.send(Job::ListWindows);
        Self { g, worker, control, theme, monitors: monitors.to_vec(), windows: vec![], icons: HashMap::new(), open: None, closing: vec![], asked: None }
    }

    /// Call when a setting, the look or the monitors changed. If that concerns the open overview, it closes.
    pub fn update(&mut self, theme: Theme, monitors: &[Monitor]) {
        if self.theme == theme && self.monitors.len() == monitors.len() && self.monitors.iter().zip(monitors).all(|(a, b)| a.same(b)) { return }
        (self.theme, self.monitors, self.open) = (theme, monitors.to_vec(), None);
        self.icons.clear();
        self.closing.clear();
    }

    /// Opens on every monitor, or closes. The one that contains `here` takes the keyboard. `back` is the app to return to.
    pub fn toggle(&mut self, here: (i32, i32), back: Handle, keyboard: bool) -> Result<()> {
        if self.open.is_some() { return self.leave(true) }
        self.closing.clear();
        // The list may be a moment old. A new one is on its way.
        self.worker.send(Job::ListWindows);
        self.icons.retain(|k, _| self.windows.iter().any(|w| w.app.key == k.0));
        let mut o = Open::build(&self.g, &self.theme, &self.monitors, here, back)?;
        o.fill(&self.g, &self.theme, &self.windows, &self.icons)?;
        if keyboard { let first = o.start(); o.light(first, true)? }
        self.ask_for_icons(&o);
        for s in o.screens.iter().rev() { s.show(&self.g, &self.theme)? }
        self.open = Some(o);
        Ok(())
    }

    fn ask_for_icons(&self, o: &Open) {
        let mut asked: Vec<(&str, u32)> = vec![];
        for t in &o.tiles {
            let size = o.screens[t.screen].icon(t.at);
            if self.icons.contains_key(&(t.app.key.clone(), size)) || asked.contains(&(&t.app.key, size)) { continue }
            asked.push((&t.app.key, size));
            self.worker.send(Job::Icon(t.app.clone(), size));
        }
    }

    fn leave(&mut self, give_back: bool) -> Result<()> {
        let Some(o) = self.open.take() else { return Ok(()) };
        cancel_timer(self.control, TIMER_ASK);
        self.asked = None;
        if give_back && o.back != 0 && !apps::minimized(o.back) { apps::focus(o.back) }
        if self.theme.animate {
            for mut s in o.screens { s.empty(); fade(&self.g.comp, &s.root()?, 0., self.theme.time.close)?; self.closing.push(s) }
            timer(self.control, TIMER_GONE, self.theme.time.close + 10);
        }
        Ok(())
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        match e {
            Event::WindowList(w) => {
                self.windows = w.clone();
                let Some(o) = &mut self.open else { return Ok(()) };
                if o.fill(&self.g, &self.theme, &self.windows, &self.icons)? { let o = self.open.as_ref().unwrap(); self.ask_for_icons(o) }
                return Ok(());
            }
            Event::Icon { app, size, pixels, dressed: false } => {
                let Some(o) = &self.open else { return Ok(()) };
                let wanted = |t: &Tile| t.app.key == app.key && o.screens[t.screen].icon(t.at) == *size;
                if !o.tiles.iter().any(wanted) { return Ok(()) }
                let brush = self.g.image(*size, pixels)?;
                for t in o.tiles.iter().filter(|t| wanted(t)) { o.screens[t.screen].set_icon(t.at, &brush)? }
                self.icons.insert((app.key.clone(), *size), brush);
                return Ok(());
            }
            Event::Timer(TIMER_GONE) => { self.closing.clear(); return Ok(()) }
            Event::Timer(TIMER_ASK) => {
                // A question in a window of its own would stay hidden behind us.
                if let Some(w) = self.asked.take().filter(|w| apps::asking(*w)) { apps::focus(w); return self.leave(false) }
                return Ok(());
            }
            _ => {}
        }
        let Some(o) = &mut self.open else { return Ok(()) };
        if matches!(e, Event::Deactivated { win } if *win == o.screens[0].id()) { return self.leave(false) }
        match o.handle(e)? {
            Answer::Stay => Ok(()),
            Answer::Back => self.leave(true),
            // First the other app, while we still have the right to choose who is in front.
            Answer::Choose(w) => { apps::focus(w); self.leave(false) }
            Answer::Close(w) => {
                apps::close(w);
                self.asked = Some(w);
                timer(self.control, TIMER_ASK, 600);
                Ok(())
            }
        }
    }
}

impl Open {
    /// Makes the windows, without showing them.
    fn build(g: &Gfx, t: &Theme, monitors: &[Monitor], here: (i32, i32), back: Handle) -> Result<Self> {
        let mut m = monitors.to_vec();
        m.sort_by_key(|m| !m.rect.contains(here.0, here.1));
        let screens = m.iter().enumerate().map(|(i, m)| Screen::new(g, t, *m, i == 0)).collect::<Result<Vec<_>>>()?;
        Ok(Self { screens, tiles: vec![], order: vec![], lit: None, keyboard: false, pressed: None, back })
    }

    /// Shows these windows, reusing pictures that are already there. Returns whether anything changed.
    fn fill(&mut self, g: &Gfx, t: &Theme, windows: &[Window], icons: &Icons) -> Result<bool> {
        // Windows you can see come first, most recent first. Minimised ones follow.
        let mut now: Vec<&Window> = windows.iter().collect();
        now.sort_by_key(|w| w.minimized);
        let order = keep_order(&self.order, &now.iter().map(|w| w.handle).collect::<Vec<_>>());
        let same = !self.order.is_empty() && order == self.order
            && self.tiles.iter().all(|x| windows.iter().any(|w| (w.handle, w.minimized, &w.title) == (x.window, x.minimized, &x.title)));
        if same { return Ok(false) }

        let old = self.lit.map(|l| (l, self.tiles[l.tile].window, l.tile));
        let mut on: Vec<Vec<&Window>> = vec![vec![]; self.screens.len()];
        for h in &order {
            let w = windows.iter().find(|w| w.handle == *h).unwrap();
            // A window stays on the monitor where it was first shown.
            let known = self.tiles.iter().find(|x| x.window == *h).map(|x| x.screen);
            on[known.unwrap_or_else(|| self.nearest(*h))].push(w);
        }
        self.tiles.clear();
        for (i, (s, list)) in self.screens.iter_mut().zip(&on).enumerate() {
            s.fill(g, t, list, icons, i == 0 && order.is_empty())?;
            self.tiles.extend(list.iter().enumerate().map(|(at, w)| Tile { window: w.handle, title: w.title.clone(), app: w.app.clone(), minimized: w.minimized, screen: i, at }));
        }
        self.order = order;
        // If the chosen window is gone, its neighbour takes over, so several can be closed in a row.
        (self.lit, self.pressed) = (None, None);
        for s in &self.screens { s.light(None, self.keyboard)? }
        let next = old.and_then(|(l, w, at)| match self.tiles.iter().position(|x| x.window == w) {
            Some(tile) => Some(Spot { tile, ..l }),
            None => (!self.tiles.is_empty() && self.keyboard).then(|| Spot { tile: at.min(self.tiles.len() - 1), close: false }),
        });
        if next.is_some() { self.light(next, self.keyboard)? } else { self.tell() }
        Ok(true)
    }

    fn nearest(&self, h: Handle) -> usize {
        let r = apps::place(h);
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let far = |m: &Monitor| { let gap = |v: i32, a: i32, b: i32| (a - v).max(v - b + 1).max(0) as i64; gap(x, m.rect.left, m.rect.right).pow(2) + gap(y, m.rect.top, m.rect.bottom).pow(2) };
        (0..self.screens.len()).min_by_key(|i| far(&self.screens[*i].monitor)).unwrap_or(0)
    }

    /// The keyboard starts on the window that was in front.
    fn start(&self) -> Option<Spot> {
        let tile = self.tiles.iter().position(|t| t.window == self.back).or((!self.tiles.is_empty()).then_some(0))?;
        Some(Spot { tile, close: false })
    }

    /// Every window's place across all monitors.
    fn places(&self) -> Vec<Area> { self.tiles.iter().map(|t| self.screens[t.screen].place(t.at)).collect() }

    fn light(&mut self, to: Option<Spot>, keyboard: bool) -> Result<()> {
        if (to, keyboard) == (self.lit, self.keyboard) { return Ok(()) }
        let told = keyboard || self.keyboard;
        (self.lit, self.keyboard) = (to, keyboard);
        for (i, s) in self.screens.iter().enumerate() {
            s.light(to.filter(|l| self.tiles[l.tile].screen == i).map(|l| (self.tiles[l.tile].at, l.close)), keyboard)?;
        }
        if told { self.tell() }
        Ok(())
    }

    fn at(&self, win: WinId, x: i32, y: i32) -> Option<Spot> {
        let screen = self.screens.iter().position(|s| s.id() == win)?;
        let (at, close) = self.screens[screen].at(x, y)?;
        Some(Spot { tile: self.tiles.iter().position(|t| (t.screen, t.at) == (screen, at))?, close })
    }

    /// Tab goes through every window and its close button.
    fn step(&mut self, by: isize) -> Result<()> {
        let n = self.tiles.len() as isize * 2;
        if n == 0 { return Ok(()) }
        let at = self.lit.map_or(if by > 0 { -1 } else { n }, |l| l.tile as isize * 2 + l.close as isize);
        let to = (at + by).rem_euclid(n);
        self.light(Some(Spot { tile: to as usize / 2, close: to % 2 == 1 }), true)
    }

    fn arrow(&mut self, way: Way) -> Result<()> {
        let to = match self.lit {
            None => self.start(),
            Some(l) => {
                // At the end of a row, Left and Right go on in reading order.
                let next = match way { Way::Right => Some(l.tile + 1), Way::Left => l.tile.checked_sub(1), _ => None };
                toward(&self.places(), l.tile, way).or(next.filter(|n| *n < self.tiles.len())).map(|tile| Spot { tile, close: false }).or(self.lit)
            }
        };
        self.light(to, true)
    }

    fn press(&self, at: Option<Spot>) -> Answer {
        match at { None => Answer::Back, Some(Spot { tile, close: false }) => Answer::Choose(self.tiles[tile].window), Some(Spot { tile, close: true }) => Answer::Close(self.tiles[tile].window) }
    }

    fn handle(&mut self, e: &Event) -> Result<Answer> {
        match *e {
            Event::Move { win, x, y } => {
                let Some(s) = self.screens.iter_mut().find(|s| s.id() == win) else { return Ok(Answer::Stay) };
                // We open under a resting pointer. Only real movement takes over from the keyboard.
                if s.pointer.moved(x, y) { let at = self.at(win, x, y); self.light(at, false)? }
            }
            Event::Leave { win } if self.screens.iter().any(|s| s.id() == win) && !self.keyboard => { self.pressed = None; self.light(None, false)? }
            Event::Down { win, x, y } if self.screens.iter().any(|s| s.id() == win) => {
                let at = self.at(win, x, y);
                self.light(at, false)?;
                self.pressed = Some(at);
            }
            Event::Up { win, x, y } if self.screens.iter().any(|s| s.id() == win) => {
                let at = self.at(win, x, y);
                if self.pressed.take() == Some(at) { return Ok(self.press(at)) }
            }
            Event::Close { win } if self.screens.iter().any(|s| s.id() == win) => return Ok(Answer::Back),
            Event::Access { win, id, focus } if id > 0 && self.screens.iter().any(|s| s.id() == win) => {
                let spot = Spot { tile: (id as usize - 1) / 2, close: id.is_multiple_of(2) };
                if spot.tile >= self.tiles.len() { return Ok(Answer::Stay) }
                if focus { self.light(Some(spot), true)? } else { return Ok(self.press(Some(spot))) }
            }
            Event::Key { win, key, with } if win == self.screens[0].id() => match key {
                Key::Escape => return Ok(Answer::Back),
                Key::Enter => if let Some(l) = self.lit { return Ok(self.press(Some(l))) },
                Key::Delete => if let Some(l) = self.lit { return Ok(self.press(Some(Spot { close: true, ..l }))) },
                Key::Tab => self.step(if with.shift { -1 } else { 1 })?,
                Key::Left => self.arrow(Way::Left)?,
                Key::Right => self.arrow(Way::Right)?,
                Key::Up => self.arrow(Way::Up)?,
                Key::Down => self.arrow(Way::Down)?,
                Key::Home | Key::End if !self.tiles.is_empty() => {
                    let tile = if key == Key::Home { 0 } else { self.tiles.len() - 1 };
                    self.light(Some(Spot { tile, close: false }), true)?
                }
                _ => {}
            },
            _ => {}
        }
        Ok(Answer::Stay)
    }

    /// The window with the keyboard describes everything, because focus can be on any monitor. The others describe their own part.
    fn tell(&mut self) {
        let all: Vec<_> = self.tiles.iter().enumerate().map(|(i, t)| {
            let name = if t.app.name.is_empty() || t.title.contains(&t.app.name) { t.title.clone() } else { format!("{}, {}", t.title, t.app.name) };
            screen::Said { id: i as u64 * 2 + 1, name: if t.minimized { format!("{name}, minimised") } else { name }, screen: t.screen, place: self.screens[t.screen].place(t.at), button: self.screens[t.screen].button_place(t.at) }
        }).collect();
        let focus = self.lit.filter(|_| self.keyboard).map_or(0, |l| l.tile as u64 * 2 + 1 + l.close as u64);
        for (i, s) in self.screens.iter_mut().enumerate() { s.tell(&all, (i != 0).then_some(i), if i == 0 { focus } else { 0 }) }
    }
}

#[cfg(test)]
mod tests;
