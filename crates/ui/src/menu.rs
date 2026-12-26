use crate::{Glass, Sheet, Theme, glass::ROOM, motion::{v2, v3}, paint::picked};
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Align, Font, Gfx, Scene};
use platform::window::{Kind, Surface};
use platform::{Event, Key, Rect, Result, WinId};
use shell_core::pointer::Pointer;

pub enum Row<A> {
    Item { label: String, checked: bool, action: A },
    Line,
}
impl<A> Row<A> {
    pub fn new(label: impl Into<String>, action: A) -> Self { Row::Item { label: label.into(), checked: false, action } }
    pub fn check(label: impl Into<String>, checked: bool, action: A) -> Self { Row::Item { label: label.into(), checked, action } }
}

pub enum Outcome<A> { Open, Closed, Picked(A) }

/// Which corner of the menu sits at the anchor point.
#[derive(Clone, Copy)]
pub enum From { Below, Above, RightOf, LeftOf }

pub struct Menu<A> {
    surface: Surface,
    _scene: Scene,
    _sheet: Sheet,
    highlight: SpriteVisual,
    access: Access,
    rows: Vec<Row<A>>,
    tops: Vec<f32>,
    size: (f32, f32),
    scale: f32,
    selected: Option<usize>,
    pointer: Pointer,
    theme: Theme,
    pressed: bool,
}

const PAD: f32 = 6.;
const ROW: f32 = 32.;
const LINE: f32 = 11.;
/// Room around the panel for its shadow.
const EDGE: f32 = ROOM;

impl<A: Clone> Menu<A> {
    /// Opens at `at` in screen pixels, kept inside `bounds`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(g: &Gfx, theme: &Theme, scale: f32, title: &str, at: (i32, i32), from: From, bounds: Rect, rows: Vec<Row<A>>, keyboard: bool) -> Result<Self> {
        let me = Self::build(g, theme, scale, title, at, from, bounds, rows, keyboard)?;
        me.surface.show(true);
        me.surface.activate();
        Ok(me)
    }

    /// Everything but showing it.
    #[allow(clippy::too_many_arguments)]
    fn build(g: &Gfx, theme: &Theme, scale: f32, title: &str, (x, y): (i32, i32), from: From, bounds: Rect, rows: Vec<Row<A>>, keyboard: bool) -> Result<Self> {
        let s = scale;
        let checks = rows.iter().any(|r| matches!(r, Row::Item { checked: true, .. }));
        let indent = if checks { 34. } else { 12. } * s;
        let widest = rows.iter().map(|r| match r { Row::Item { label, .. } => g.text_width(label, Font::Text, 13. * s), Row::Line => 0. }).fold(0., f32::max);
        let w = (widest + indent + (12. + 2. * PAD) * s).clamp(190. * s, 380. * s).ceil();
        let (mut tops, mut at) = (vec![], PAD * s);
        for r in &rows { tops.push(at); at += if matches!(r, Row::Line) { LINE } else { ROW } * s }
        let h = (at + PAD * s).ceil();

        let surface = Surface::new(Kind::Popup, title)?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let radius = theme.radius.medium * s;
        let sheet = Sheet::new(g, Glass::new(g, theme, radius, s)?, radius)?;
        sheet.place(g, [EDGE * s, EDGE * s, w, h])?;
        scene.root.Children()?.InsertAtTop(&sheet.glass.root)?;
        let on = sheet.on.Children()?;
        let labels = g.comp.CreateSpriteVisual()?;
        labels.SetSize(v2(w, h))?;
        labels.SetBrush(&g.draw(w, h, |c| {
            for (r, top) in rows.iter().zip(&tops) {
                match r {
                    Row::Line => c.fill([14. * s, top + 5. * s, w - 28. * s, 1.], 0., theme.line)?,
                    Row::Item { label, checked, .. } => {
                        if *checked { c.text("\u{E73E}", Font::Icon, 12. * s, [PAD * s + 8. * s, *top, 20. * s, ROW * s], Align::Left, theme.text)? }
                        c.text(label, Font::Text, 13. * s, [indent + PAD * s, *top, w - indent - 2. * PAD * s, ROW * s], Align::Left, theme.text)?
                    }
                }
            }
            Ok(())
        })?)?;
        let highlight = g.comp.CreateSpriteVisual()?;
        highlight.SetSize(v2(w - 2. * PAD * s, ROW * s))?;
        highlight.SetIsVisible(false)?;
        // In high contrast the highlight is solid, so it goes on top and brings its own text.
        if theme.contrast { on.InsertAtTop(&labels)? }
        on.InsertAtTop(&highlight)?;
        if !theme.contrast { on.InsertAtTop(&labels)? }

        let (wi, hi, e) = (w as i32, h as i32, (EDGE * s) as i32);
        let (left, top) = match from {
            From::Below => (x, y), From::Above => (x - wi / 2, y - hi), From::RightOf => (x, y - hi / 2), From::LeftOf => (x - wi, y - hi / 2),
        };
        let left = left.clamp(bounds.left + 8, (bounds.right - wi - 8).max(bounds.left + 8));
        let top = top.clamp(bounds.top + 8, (bounds.bottom - hi - 8).max(bounds.top + 8));
        surface.place(Rect::new(left - e, top - e, left + wi + e, top + hi + e));
        let mut me = Self { surface, _scene: scene, _sheet: sheet, highlight, access, rows, tops, size: (w, h), scale, selected: None, pointer: Pointer::default(), theme: theme.clone(), pressed: false };
        if keyboard { me.step(g, 1)? } else { me.tell(title) }
        // It grows out of the place it was opened from.
        me._sheet.grow(g, theme, ((x - left + e) as f32, (y - top + e) as f32))?;
        Ok(me)
    }

    pub fn id(&self) -> WinId { self.surface.id() }

    fn tell(&mut self, title: &str) {
        let e = EDGE * self.scale;
        let c: Vec<_> = self.rows.iter().zip(&self.tops).enumerate().filter_map(|(i, (r, t))| match r {
            Row::Item { label, checked, .. } => Some(Control::new(
                i as u64 + 1, if *checked { format!("{label}, on") } else { label.clone() }, Role::MenuItem,
                Rect::new(e as i32, (e + t) as i32, (e + self.size.0) as i32, (e + t + ROW * self.scale) as i32),
            )),
            Row::Line => None,
        }).collect();
        self.access.set(title, Role::Menu, &c, self.selected.map_or(0, |i| i as u64 + 1));
    }

    /// On the shadow, which belongs to our window but looks like the desktop.
    fn outside(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x as f32 - EDGE * self.scale, y as f32 - EDGE * self.scale);
        x < 0. || y < 0. || x > self.size.0 || y > self.size.1
    }
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y, s) = (x as f32 - EDGE * self.scale, y as f32 - EDGE * self.scale, self.scale);
        if x < 0. || x > self.size.0 { return None }
        self.tops.iter().zip(&self.rows).position(|(t, r)| matches!(r, Row::Item { .. }) && y >= *t && y < t + ROW * s)
    }

    fn select(&mut self, g: &Gfx, to: Option<usize>) -> Result<()> {
        if to == self.selected { return Ok(()) }
        self.selected = to;
        self.pressed = false;
        self.light(g)?;
        self.tell("Menu");
        Ok(())
    }

    fn light(&mut self, g: &Gfx) -> Result<()> {
        let (to, pressed) = (self.selected, self.pressed);
        self.highlight.SetIsVisible(to.is_some())?;
        if let Some(i) = to && let Row::Item { label, checked, .. } = &self.rows[i] {
            let (s, t) = (self.scale, &self.theme);
            let w = self.size.0 - 2. * PAD * s;
            let indent = if self.rows.iter().any(|r| matches!(r, Row::Item { checked: true, .. })) { 34. } else { 12. } * s;
            self.highlight.SetOffset(v3(PAD * s, self.tops[i]))?;
            self.highlight.SetBrush(&g.draw(w, ROW * s, |c| {
                picked(c, t, [0., 0., w, ROW * s], pressed, s)?;
                if !t.contrast { return Ok(()) }
                if *checked { c.text("\u{E73E}", Font::Icon, 12. * s, [8. * s, 0., 20. * s, ROW * s], Align::Left, t.on_pick)? }
                c.text(label, Font::Text, 13. * s, [indent, 0., w - indent, ROW * s], Align::Left, t.on_pick)
            })?)?;
        }
        Ok(())
    }

    fn step(&mut self, g: &Gfx, by: isize) -> Result<()> {
        let n = self.rows.len() as isize;
        let mut i = self.selected.map_or(if by > 0 { -1 } else { n }, |i| i as isize);
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if matches!(self.rows[i as usize], Row::Item { .. }) { return self.select(g, Some(i as usize)) }
        }
        Ok(())
    }

    fn pick(&self, i: usize) -> Outcome<A> { match &self.rows[i] { Row::Item { action, .. } => Outcome::Picked(action.clone()), Row::Line => Outcome::Open } }

    /// Call with every event meant for this window.
    pub fn handle(&mut self, g: &Gfx, e: &Event) -> Result<Outcome<A>> {
        match *e {
            // The menu may open under a resting pointer. Only real movement takes over from the keyboard, or Enter
            // could pick something the user never chose, such as restarting the PC.
            Event::Move { x, y, .. } => if self.pointer.moved(x, y) { let i = self.at(x, y); self.select(g, i)? },
            Event::Leave { .. } => self.select(g, None)?,
            Event::Down { x, y, .. } => if let Some(i) = self.at(x, y) { self.select(g, Some(i))?; self.pressed = true; self.light(g)? },
            Event::Up { x, y, .. } => match self.at(x, y) {
                Some(i) => return Ok(self.pick(i)),
                None if self.outside(x, y) => return Ok(Outcome::Closed),
                None => { self.pressed = false; self.light(g)? }
            },
            Event::Key { key, with, .. } => match key {
                Key::Tab if with.shift => self.step(g, -1)?,
                Key::Home => { self.selected = None; self.step(g, 1)? }
                Key::End => { self.selected = None; self.step(g, -1)? }
                Key::Down | Key::Tab => self.step(g, 1)?,
                Key::Up => self.step(g, -1)?,
                Key::Enter => if let Some(i) = self.selected { return Ok(self.pick(i)) },
                Key::Escape | Key::Left => return Ok(Outcome::Closed),
                _ => {}
            },
            Event::Access { id, focus, .. } if id > 0 && (id as usize) <= self.rows.len() => {
                if focus { self.select(g, Some(id as usize - 1))? } else { return Ok(self.pick(id as usize - 1)) }
            }
            Event::Deactivated { .. } => return Ok(Outcome::Closed),
            _ => {}
        }
        Ok(Outcome::Open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::window::start;

    /// Uses a menu that is never shown.
    #[test]
    fn a_resting_pointer_does_not_choose() {
        let Some(_session) = start().unwrap() else { println!("skipped: another copy is running"); return };
        let g = Gfx::new().unwrap();
        let theme = Theme::new(&platform::theme::read(), &Default::default());
        let rows = vec![Row::new("Cancel", false), Row::new("Restart now", true)];
        let mut m = Menu::build(&g, &theme, 1., "Restart this PC?", (0, 0), From::Below, Rect::new(0, 0, 800, 600), rows, true).unwrap();
        let win = m.id();
        let (x, y) = (EDGE as i32 + 50, (EDGE + m.tops[1]) as i32 + 10);
        assert_eq!(m.at(x, y), Some(1));
        let mut enter = |moves: &[(i32, i32)]| {
            for &(x, y) in moves { m.handle(&g, &Event::Move { win, x, y }).unwrap(); }
            match m.handle(&g, &Event::Key { win, key: Key::Enter, with: Default::default() }).unwrap() { Outcome::Picked(a) => Some(a), _ => None }
        };
        assert_eq!(enter(&[(x, y), (x, y)]), Some(false), "a pointer at rest took over");
        assert_eq!(enter(&[(x + 5, y)]), Some(true), "real movement should choose");
    }
}
