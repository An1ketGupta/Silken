//! The Control Center: Wi-Fi, Bluetooth, brightness, volume and media in one panel.
//! It always shows what Windows reports, never what we hope a click did.
#![forbid(unsafe_code)]
mod content;

use content::{Held, Item, Look, NUMBER, Part, WIDTH, layout, level, track};
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba, Scene};
use platform::radio::Air;
use platform::shell::Monitor;
use platform::status::{Status, Watch};
use platform::window::{Kind, Surface, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Key, Rect, Result, Value, WinId, apps};
use shell_core::apps::Handle;
use shell_core::panel::{step, value_at};
use shell_core::pointer::Pointer;
use std::rc::Rc;
use ui::motion::{v2, v3};
use ui::{Glass, Sheet, Theme, glass::ROOM as SHADE, paint};

const TIMER_SETTLE: usize = 40;
const TIMER_GONE: usize = 41;
const TIMER_WARM: usize = 42;
pub const HOTKEY: i32 = 4;
/// Distance from the edges of the screen.
const MARGIN: f32 = 8.;
/// Room for the shadow: left, top, right, bottom. Small at the top, so the bar above stays clickable.
const ROOM: [f32; 4] = [SHADE, 8., 8., SHADE];
/// How much one key press or wheel notch moves a slider.
const STEP: i32 = 2;

/// Where to open, and what to go back to.
#[derive(Clone, Copy, Debug)]
pub struct Place { pub monitor: Monitor, /** Free space above the panel, such as the top bar. */ pub top: f32, pub keyboard: bool, /** The app that gets the keyboard back. */ pub back: Handle, /** Where across the screen it was asked for, if with a button. The panel grows from there. */ pub from: Option<i32> }

struct Panel {
    surface: Surface,
    _scene: Scene,
    access: Access,
    sheet: Sheet,
    place: Place,
    items: Vec<Item>,
    pictures: Vec<SpriteVisual>,
    glow: SpriteVisual,
    lit: Option<Part>,
    keyboard: bool,
    pressed: Option<Part>,
    /// The slider being dragged.
    drag: Option<Part>,
    pointer: Pointer,
}

pub struct ControlCenter {
    g: Rc<Gfx>,
    worker: Worker,
    watch: Watch,
    control: WinId,
    theme: Theme,
    status: Status,
    panel: Option<Panel>,
    /// Fading out.
    closing: Option<Panel>,
    held: Held,
    /// Part of a wheel step, from touchpads that scroll finely.
    wheel: f32,
}

impl ControlCenter {
    pub fn new(g: Rc<Gfx>, worker: Worker, watch: Watch, control: WinId, theme: Theme) -> Self {
        watch.resend();
        // Finding radios and the screen can wait until the dock and bar are up.
        timer(control, TIMER_WARM, 1500);
        Self { g, worker, watch, control, theme, status: Status::default(), panel: None, closing: None, held: None, wheel: 0. }
    }

    /// Call when a setting, the look or the monitors changed. If that concerns an open panel, it closes, like a menu.
    pub fn update(&mut self, theme: Theme, screens: &[Monitor]) {
        if self.theme == theme && self.panel.as_ref().is_none_or(|p| screens.iter().any(|m| m.same(&p.place.monitor))) { return }
        if self.panel.take().is_some() { self.watch.open(false) }
        (self.theme, self.closing, self.held) = (theme, None, None);
    }

    /// Opens the panel, or closes it if it is open.
    pub fn toggle(&mut self, place: Place) -> Result<()> {
        if self.panel.is_some() { return self.close(true) }
        self.watch.controls(true);
        self.watch.open(true);
        self.closing = None;
        let (items, height) = layout(&self.status, None);
        let mut p = Panel::new(&self.g, &self.theme, place)?;
        p.fill(&self.g, &self.theme, items, height)?;
        if place.keyboard { let first = p.items.iter().find(|i| i.active()).map(|i| i.part); p.light(&self.g, &self.theme, first, true)? }
        p.sheet.grow(&self.g, &self.theme, p.opener())?;
        p.surface.show(true);
        p.surface.activate();
        self.panel = Some(p);
        Ok(())
    }

    fn close(&mut self, give_back: bool) -> Result<()> {
        let Some(p) = self.panel.take() else { return Ok(()) };
        self.watch.open(false);
        (self.held, self.wheel) = (None, 0.);
        if give_back && p.place.back != 0 && !apps::minimized(p.place.back) { apps::focus(p.place.back) }
        if self.theme.animate {
            p.sheet.shrink(&self.g, &self.theme, p.opener())?;
            self.closing = Some(p);
            timer(self.control, TIMER_GONE, self.theme.time.close + 10);
        }
        Ok(())
    }

    /// Shows the current state. Draws only what changed.
    fn refresh(&mut self) -> Result<()> {
        let Some(p) = &mut self.panel else { return Ok(()) };
        let (items, height) = layout(&self.status, self.held);
        p.fill(&self.g, &self.theme, items, height)
    }

    pub fn handle(&mut self, e: &Event) -> Result<()> {
        let win = match *e {
            Event::Status(ref s) => {
                self.status = s.clone();
                let dragging = self.panel.as_ref().is_some_and(|p| p.drag.is_some());
                // Windows confirmed the value, so there is nothing left to bridge.
                if !dragging && self.held.is_some_and(|(part, v)| level(s, None, part) == Some(v)) { self.held = None }
                return self.refresh();
            }
            Event::Timer(TIMER_WARM) => { self.watch.controls(true); return Ok(()) }
            Event::Timer(TIMER_GONE) => { self.closing = None; return Ok(()) }
            Event::Timer(TIMER_SETTLE) => {
                if self.panel.as_ref().is_some_and(|p| p.drag.is_some()) { return Ok(()) }
                self.held = None;
                return self.refresh();
            }
            Event::Move { win, .. } | Event::Leave { win } | Event::Down { win, .. } | Event::Up { win, .. } | Event::Key { win, .. } | Event::Wheel { win, .. } | Event::Deactivated { win } | Event::Access { win, .. } | Event::Set { win, .. } => win,
            _ => return Ok(()),
        };
        let (g, t) = (self.g.clone(), self.theme.clone());
        let Some(p) = self.panel.as_mut().filter(|p| p.surface.id() == win) else { return Ok(()) };
        match e {
            Event::Move { x, y, .. } => match p.drag {
                Some(part) => { let v = p.value(part, *x); self.choose(part, v)? }
                // The panel may open under a resting pointer. Only real movement takes over from the keyboard.
                None => if p.pointer.moved(*x, *y) { let at = p.at(*x, *y); p.light(&g, &t, at, false)? },
            },
            Event::Leave { .. } => if p.drag.is_none() { p.push(&g, &t, None)?; p.light(&g, &t, None, false)? },
            Event::Down { x, y, .. } => {
                let at = p.at(*x, *y);
                p.light(&g, &t, at, false)?;
                match at {
                    Some(part) if matches!(part, Part::Volume | Part::Brightness) => { p.drag = Some(part); let v = p.value(part, *x); self.choose(part, v)? }
                    _ => p.push(&g, &t, at)?,
                }
            }
            Event::Up { x, y, .. } => {
                if p.drag.take().is_some() { timer(self.control, TIMER_SETTLE, 700); return Ok(()) }
                let (at, was) = (p.at(*x, *y), p.pressed);
                p.push(&g, &t, None)?;
                if let Some(part) = at.filter(|_| at == was) { self.press(part)? }
            }
            Event::Wheel { by, .. } => if let Some(part) = p.lit {
                self.wheel += by * STEP as f32;
                let whole = self.wheel.trunc();
                self.wheel -= whole;
                self.nudge(part, whole as i32)?
            },
            Event::Deactivated { .. } => self.close(false)?,
            Event::Access { id, focus, .. } => if let Some(part) = p.items.iter().find(|i| i.part as u64 == *id && i.active()).map(|i| i.part) {
                if *focus { p.light(&g, &t, Some(part), true)? } else { self.press(part)? }
            },
            Event::Set { id, value, .. } => if let Some(part) = p.items.iter().find(|i| i.part as u64 == *id && i.active()).map(|i| i.part) {
                match value {
                    Value::Step(n) => self.nudge(part, n * STEP)?,
                    Value::Number(v) => self.choose(part, v.round().clamp(0., 100.) as u8)?,
                    Value::Text(s) => if let Ok(v) = s.trim().trim_end_matches('%').trim().parse::<f64>() { self.choose(part, v.round().clamp(0., 100.) as u8)? },
                }
            },
            Event::Key { key, with, .. } => {
                let slider = p.lit.filter(|l| matches!(l, Part::Volume | Part::Brightness));
                match (key, slider) {
                    (Key::Escape, _) => self.close(true)?,
                    (Key::Left, Some(s)) => self.nudge(s, -STEP)?,
                    (Key::Right, Some(s)) => self.nudge(s, STEP)?,
                    (Key::Home, Some(s)) => self.choose(s, 0)?,
                    (Key::End, Some(s)) => self.choose(s, 100)?,
                    (Key::Tab, _) => p.go(&g, &t, if with.shift { -1 } else { 1 })?,
                    (Key::Down | Key::Right, _) => p.go(&g, &t, 1)?,
                    (Key::Up | Key::Left, _) => p.go(&g, &t, -1)?,
                    (Key::Enter, None) => if let Some(part) = p.lit { self.press(part)? },
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn nudge(&mut self, part: Part, by: i32) -> Result<()> {
        if by == 0 { return Ok(()) }
        match level(&self.status, self.held, part) { Some(v) => self.choose(part, step(v, by)), None => Ok(()) }
    }

    /// Sets a slider. The panel shows the choice until Windows confirms it, or for 0.7 seconds after the last change.
    fn choose(&mut self, part: Part, v: u8) -> Result<()> {
        if level(&self.status, self.held, part).is_none_or(|now| now == v) { return Ok(()) }
        if part == Part::Volume { self.watch.set_volume(v) } else { self.watch.set_brightness(v) }
        self.held = Some((part, v));
        timer(self.control, TIMER_SETTLE, 700);
        self.refresh()
    }

    fn press(&mut self, part: Part) -> Result<()> {
        let radio = |kind, r: Option<platform::radio::Radio>| if let Some(r) = r.filter(|r| !r.changing && !r.locked) { self.watch.set_radio(kind, !r.on) };
        let page = match part {
            Part::Wifi => { radio(Air::Wifi, self.status.wifi); return Ok(()) }
            Part::Bluetooth => { radio(Air::Bluetooth, self.status.bluetooth); return Ok(()) }
            Part::Mute => { self.watch.toggle_mute(); return Ok(()) }
            Part::Play => { self.watch.toggle_play(); return Ok(()) }
            Part::Previous | Part::Next => { self.watch.skip(part == Part::Next); return Ok(()) }
            Part::None | Part::Track | Part::Volume | Part::Brightness => return Ok(()),
            // Windows has no supported way to switch these, so open its own page.
            Part::Networks => "ms-availablenetworks:",
            Part::Network => "ms-settings:network-status",
            Part::Devices => "ms-settings:bluetooth",
            Part::Focus => "ms-settings:quiethours",
            Part::NightLight => "ms-settings:nightlight",
            Part::Display => "ms-settings:display",
            Part::Sound => "ms-settings:sound",
            Part::Battery => "ms-settings:powersleep",
            Part::Settings => "ms-settings:",
        };
        self.worker.send(Job::Open(page.into()));
        self.close(false)
    }
}
impl Drop for ControlCenter { fn drop(&mut self) { self.watch.open(false); self.watch.controls(false) } }

impl Panel {
    fn new(g: &Gfx, t: &Theme, place: Place) -> Result<Self> {
        let s = place.monitor.scale;
        let surface = Surface::new(Kind::Popup, "Control Center")?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let radius = t.radius.large * s;
        let sheet = Sheet::new(g, Glass::new(g, t, radius, s)?, radius)?;
        scene.root.Children()?.InsertAtTop(&sheet.glass.root)?;
        let glow = g.comp.CreateSpriteVisual()?;
        glow.SetIsVisible(false)?;
        Ok(Self { surface, _scene: scene, access, sheet, place, items: vec![], pictures: vec![], glow, lit: None, keyboard: false, pressed: None, drag: None, pointer: Pointer::default() })
    }

    /// Shows these items, reusing what is already there.
    fn fill(&mut self, g: &Gfx, t: &Theme, items: Vec<Item>, height: f32) -> Result<()> {
        if items == self.items { return Ok(()) }
        let s = self.place.monitor.scale;
        let same = items.len() == self.items.len() && items.iter().zip(&self.items).all(|(a, b)| a.same_place(b));
        if same {
            for ((new, old), v) in items.iter().zip(&self.items).zip(&self.pictures) { if new.look != old.look || new.disabled != old.disabled { v.SetBrush(&draw(g, t, new, s)?)? } }
            self.items = items;
        } else {
            // Something appeared or went away, such as a track, so everything may have moved.
            let r = self.place.monitor.free;
            let (w, h) = ((WIDTH * s).round(), (height * s).round());
            let [left, top, right, bottom] = ROOM.map(|e| (e * s).round());
            let (x, y) = (r.right - (MARGIN * s).round() as i32 - w as i32, r.top + (self.place.top * s).round() as i32);
            self.surface.place(Rect::new(x - left as i32, y - top as i32, x + w as i32 + right as i32, y + h as i32 + bottom as i32));
            self.sheet.place(g, [left, top, w, h])?;
            let all = self.sheet.on.Children()?;
            for p in self.pictures.drain(..) { all.Remove(&p)? }
            if self.glow.Parent().is_ok() { all.Remove(&self.glow)? }
            for i in &items {
                let v = g.comp.CreateSpriteVisual()?;
                let [l, top, w, h] = i.area.map(|n| (n * s).round());
                v.SetOffset(v3(l, top))?;
                v.SetSize(v2(w, h))?;
                v.SetBrush(&draw(g, t, i, s)?)?;
                all.InsertAtTop(&v)?;
                self.pictures.push(v);
            }
            all.InsertAtTop(&self.glow)?;
            let active = |items: &[Item]| -> Vec<Part> { items.iter().filter(|i| i.active()).map(|i| i.part).collect() };
            let (old, new) = (active(&self.items), active(&items));
            self.items = items;
            let (lit, keyboard) = (self.lit.take(), self.keyboard);
            self.glow.SetIsVisible(false)?;
            // If what had the keyboard is gone, whatever is in its place gets it.
            let near = || old.iter().position(|p| Some(*p) == lit).filter(|_| keyboard).and_then(|i| new.get(i).or(new.last())).copied();
            self.light(g, t, lit.filter(|l| new.contains(l)).or_else(near), keyboard)?;
        }
        self.tell();
        Ok(())
    }

    /// The point on its top edge below whatever opened it, in window pixels.
    fn opener(&self) -> (f32, f32) {
        let s = self.place.monitor.scale;
        let left = self.place.monitor.free.right as f32 - (MARGIN + WIDTH + ROOM[0]) * s;
        (self.place.from.map_or((ROOM[0] + WIDTH) * s, |x| x as f32 - left), ROOM[1] * s)
    }
    /// Pointer position inside the panel, at 100% scaling.
    fn inside(&self, x: i32, y: i32) -> (f32, f32) { let s = self.place.monitor.scale; (x as f32 / s - ROOM[0], y as f32 / s - ROOM[1]) }
    fn at(&self, x: i32, y: i32) -> Option<Part> { let (x, y) = self.inside(x, y); self.items.iter().find(|i| i.active() && i.contains(x, y)).map(|i| i.part) }
    fn value(&self, part: Part, x: i32) -> u8 {
        let (l, w) = self.items.iter().find(|i| i.part == part).map_or((0., 0.), |i| track(i.area));
        value_at(self.inside(x, 0).0, l, w)
    }

    fn go(&mut self, g: &Gfx, t: &Theme, by: isize) -> Result<()> {
        let all: Vec<Part> = self.items.iter().filter(|i| i.active()).map(|i| i.part).collect();
        let n = all.len() as isize;
        let at = self.lit.and_then(|l| all.iter().position(|p| *p == l)).map_or(if by > 0 { -1 } else { n }, |i| i as isize);
        self.light(g, t, Some(all[(at + by).rem_euclid(n) as usize]), true)
    }

    /// Shows which button is held down.
    fn push(&mut self, g: &Gfx, t: &Theme, on: Option<Part>) -> Result<()> {
        if std::mem::replace(&mut self.pressed, on) == on { return Ok(()) }
        self.shine(g, t)
    }

    fn light(&mut self, g: &Gfx, t: &Theme, to: Option<Part>, keyboard: bool) -> Result<()> {
        if to == self.lit && keyboard == self.keyboard { return Ok(()) }
        let told = self.keyboard || keyboard;
        (self.lit, self.keyboard) = (to, keyboard);
        self.shine(g, t)?;
        if told { self.tell() }
        Ok(())
    }

    fn shine(&self, g: &Gfx, t: &Theme) -> Result<()> {
        let (to, keyboard) = (self.lit, self.keyboard);
        let item = to.and_then(|p| self.items.iter().find(|i| i.part == p));
        // A slider under the pointer needs no highlight; its handle is enough.
        let item = item.filter(|i| keyboard || !matches!(i.look, Look::Slider(_)));
        self.glow.SetIsVisible(item.is_some())?;
        if let Some(i) = item {
            let s = self.place.monitor.scale;
            let [l, top, w, h] = i.area.map(|n| (n * s).round());
            let r = match i.look { Look::Round(_) => h / 2., Look::Icon(_) if w == h => h / 2., Look::Tile { .. } | Look::Cap(..) | Look::Slider(_) => t.radius.medium * s, _ => t.radius.small * s };
            self.glow.SetOffset(v3(l, top))?;
            self.glow.SetSize(v2(w, h))?;
            self.glow.SetBrush(&g.draw(w, h, |c| {
                if keyboard { paint::ring(c, t, [0., 0., w, h], r, s) } else { paint::lit(c, t, [0., 0., w, h], r, self.pressed == to, s) }
            })?)?;
        }
        Ok(())
    }

    fn tell(&mut self) {
        let s = self.place.monitor.scale;
        let c: Vec<_> = self.items.iter().filter(|i| i.part != Part::None).map(|i| {
            let [l, t, w, h] = i.area;
            let (l, t) = (l + ROOM[0], t + ROOM[1]);
            Control::new(i.part as u64, i.label.clone(), i.role(), Rect::new((l * s) as i32, (t * s) as i32, ((l + w) * s) as i32, ((t + h) * s) as i32)).state(i.state.clone()).disabled(i.disabled)
        }).collect();
        self.access.set("Control Center", Role::Dialog, &c, self.lit.filter(|_| self.keyboard).map_or(0, |p| p as u64));
    }
}

fn faint(c: Rgba, by: f32) -> Rgba { [c[0], c[1], c[2], c[3] * by] }
/// Background of a tile. Lighter than other fills, so text on it stays readable.
fn card(t: &Theme) -> Rgba { faint(t.fill, 0.6) }

fn draw(g: &Gfx, t: &Theme, i: &Item, s: f32) -> Result<CompositionSurfaceBrush> {
    let [_, _, w, h] = i.area.map(|n| (n * s).round());
    let (r, all) = (t.radius.medium * s, [0., 0., w, h]);
    let (ink, ink2) = if i.disabled { (faint(t.text, 0.4), faint(t.text2, 0.5)) } else { (t.text, t.text2) };
    let line = |c: &Canvas, text: &str, font: Font, px: f32, [x, y, wide, high]: [f32; 4], ink| c.text(text, font, px * s, [x * s, y * s, wide, high * s], Align::Left, ink);
    // Two lines, or one in the middle.
    let lines = |c: &Canvas, x: f32, wide: f32, a: &str, b: &str| {
        let mid = i.area[3] / 2.;
        if b.is_empty() { return line(c, a, Font::Bold, t.size.body, [x, 0., wide, i.area[3]], ink) }
        line(c, a, Font::Bold, t.size.body, [x, mid - 18., wide, 18.], ink)?;
        line(c, b, Font::Text, t.size.small, [x, mid + 0.5, wide, 17.], ink2)
    };
    g.draw(w, h, |c| match &i.look {
        Look::Card => paint::soft(c, t, all, r, card(t), 1.),
        Look::Icon(icon) => {
            let arrow = w < 30. * s;
            c.text(icon, Font::Icon, if arrow { 10. } else { 15. } * s, all, Align::Center, if arrow { ink2 } else { ink })
        }
        Look::Round(icon) => {
            c.fill(all, h / 2., ink)?;
            c.text(icon, Font::Icon, 15. * s, all, Align::Center, t.solid)
        }
        Look::Cover(p) => match p {
            Some(p) => c.picture(&p.pixels, p.size, [0., 0., w], t.radius.small * s),
            None => { paint::soft(c, t, all, t.radius.small * s, t.fill, s)?; c.text("\u{E8D6}", Font::Icon, 20. * s, all, Align::Center, ink) }
        },
        Look::Tile { icon, name, detail, on } => {
            let d = (36. * s).round();
            let b = [11. * s, ((h - d) / 2.).round(), d, d];
            if *on { c.fill(b, d / 2., t.accent)? } else { paint::soft(c, t, b, d / 2., t.fill, s)? }
            c.text(icon, Font::Icon, 16. * s, b, Align::Center, if *on { t.on_accent } else { ink })?;
            lines(c, 58., w - 58. * s, name, detail)
        }
        // Both are one bar. Its round corners at the left belong to the first, and each cuts the other's end off.
        Look::Cap(icon, muted) => {
            let bar = [0., 0., w + 2. * r, h];
            if *muted { paint::soft(c, t, bar, r, t.press, s)? } else { c.fill(bar, r, t.accent)? }
            c.text(icon, Font::Icon, 16. * s, all, Align::Center, if *muted { ink } else { t.on_accent })
        }
        Look::Slider(v) => {
            let (_, wide) = track([0., 0., i.area[2], 0.]);
            let at = (wide * s * *v as f32 / 100.).round();
            if *v > 0 {
                let end = 4. * s;
                c.fill([-2. * end, 0., at + 2. * end, h], end, t.accent)?;
                if at > 12. * s { c.fill([at - 8. * s, h * 0.28, 3. * s, h * 0.44], 1.5 * s, faint(t.on_accent, 0.75))? }
            }
            c.text(&v.to_string(), Font::Bold, t.size.small * s, [w - NUMBER * s, 0., (NUMBER - 6.) * s, h], Align::Right, ink)
        }
        Look::Track { title, artist } => lines(c, 0., w, title, artist),
        Look::Link { icon, text } => {
            c.text(icon, Font::Icon, 14. * s, [8. * s, 0., 20. * s, h], Align::Center, ink2)?;
            c.text(text, Font::Text, t.size.small * s, [34. * s, 0., w - 38. * s, h], Align::Left, ink2)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::theme::System;
    use shell_core::settings::Settings;

    #[test]
    fn text_on_tiles_is_readable_over_any_wallpaper() {
        for dark in [false, true] {
            let sys = System { dark, accent: [0, 120, 212], transparency: true, animations: true, energy_saver: false, contrast: None, wall: None };
            let t = Theme::new(&sys, &Settings::default());
            let over = |top: Rgba, under: Rgba| { let m = |i: usize| top[i] * top[3] + under[i] * (1. - top[3]); [m(0), m(1), m(2), 1.] };
            for wall in 0..8 {
                let back = t.mix.over([0, 1, 2].map(|i| (wall >> i & 1) as f32));
                for ink in [t.text, t.text2] {
                    let c = ui::theme::contrast(ink, over(card(&t), back));
                    assert!(c >= 4.5, "dark={dark} wall={wall}: {c}");
                }
            }
        }
    }
}

#[cfg(test)]
mod keyboard {
    use super::*;
    use platform::radio::Radio;
    use platform::status::Media;

    /// Uses a panel that is never shown.
    #[test]
    fn the_keyboard_keeps_its_place_when_items_come_and_go() {
        let Some(_session) = platform::window::start().unwrap() else { println!("skipped: another copy is running"); return };
        let g = Gfx::new().unwrap();
        let t = Theme::new(&platform::theme::read(), &Default::default());
        let monitor = platform::shell::monitors()[0];
        let mut p = Panel::new(&g, &t, Place { monitor, top: 8., keyboard: true, back: 0, from: None }).unwrap();
        let show = |p: &mut Panel, s: &Status| { let (items, height) = layout(s, None); p.fill(&g, &t, items, height).unwrap() };
        // Opened before Windows has told us about the Wi-Fi switch.
        let early = Status::default();
        let radio = Status { wifi: Some(Radio { on: true, ..Default::default() }), ..Default::default() };
        show(&mut p, &early);
        p.light(&g, &t, Some(Part::Network), true).unwrap();
        show(&mut p, &radio);
        assert_eq!((p.lit, p.keyboard), (Some(Part::Wifi), true));
        // The track ends while its button has the keyboard.
        show(&mut p, &Status { media: Some(Media { title: "A song".into(), artist: String::new(), playing: true, previous: true, next: true, cover: None }), ..radio.clone() });
        p.light(&g, &t, Some(Part::Play), true).unwrap();
        show(&mut p, &radio);
        assert!(p.lit.is_some() && p.keyboard);
        // The pointer has no place to keep.
        p.light(&g, &t, Some(Part::Wifi), false).unwrap();
        show(&mut p, &early);
        assert_eq!(p.lit, None);
    }
}

#[cfg(test)]
mod leaks {
    use super::*;
    use platform::radio::Radio;
    use platform::status::{Media, Volume};
    use platform::window::start;

    /// Lets Windows finish what was started.
    fn settle(control: WinId, ms: u32) { timer(control, 99, ms); platform::run(|e| !matches!(e, Event::Timer(99))) }
    /// Private memory of this process, in KB.
    fn memory() -> i64 {
        let ask = format!("(Get-Process -Id {}).PrivateMemorySize64 / 1KB", std::process::id());
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap() as i64
    }

    /// Makes panels without showing them: new ones each time, then one that keeps changing.
    /// cargo test --profile fast -p control-center leaks -- --ignored --nocapture
    #[test]
    #[ignore = "takes about a minute, and no copy of the app may run"]
    fn panels_leave_nothing() {
        let session = start().unwrap().expect("another copy is running");
        let (g, control) = (Gfx::new().unwrap(), session.id());
        let theme = Theme::new(&platform::theme::read(), &Default::default());
        let place = Place { monitor: platform::shell::monitors()[0], top: 8., keyboard: false, back: 0, from: None };
        let state = |n: u32| Status {
            wifi: Some(Radio { on: true, ..Default::default() }), bluetooth: Some(Radio { on: n.is_multiple_of(2), ..Default::default() }),
            brightness: Some((n % 100) as u8), volume: Some(Volume { percent: (n * 7 % 100) as u8, muted: false }),
            // Comes and goes, so the panel also changes its height.
            media: n.is_multiple_of(3).then(|| Media { title: "A song".into(), artist: "Someone".into(), playing: true, previous: true, next: true, cover: None }),
            ..Default::default()
        };
        let fill = |p: &mut Panel, n: u32| { let (items, height) = layout(&state(n), None); p.fill(&g, &theme, items, height).unwrap() };
        let mut kept = Panel::new(&g, &theme, place).unwrap();
        let mut opening = |n: u32| { let mut p = Panel::new(&g, &theme, place).unwrap(); fill(&mut p, n); p.sheet.grow(&g, &theme, p.opener()).unwrap() };
        let mut changing = |n: u32| for i in 0..4 { fill(&mut kept, n + i) };
        let kinds: [(&str, &mut dyn FnMut(u32)); 2] = [("opening", &mut opening), ("changing", &mut changing)];
        let mut worst: f32 = 0.;
        for (name, make) in kinds {
            let mut at = vec![];
            for _ in 0..6 { for n in 0..60 { make(n); settle(control, 15) } settle(control, 800); at.push(memory()) }
            // The first rounds fill caches.
            let each = (at[5] - at[2]) as f32 / 180.;
            println!("{name}: {each:.1} KB each at the end ({at:?} KB)");
            worst = worst.max(each);
        }
        assert!(worst < 20., "something leaves {worst} KB behind each time");
    }
}
