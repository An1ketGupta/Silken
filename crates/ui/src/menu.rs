use crate::{Glass, Sheet, Theme, glass::ROOM, motion::{v2, v3}, paint::picked};
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Scene};
use platform::window::{Kind, Surface};
use platform::{Event, Key, Rect, Result, WinId};
use shell_core::pointer::Pointer;
use std::rc::Rc;

/// A small square picture, as wide as this many pixels.
pub type Picture = Rc<(u32, Vec<u8>)>;

/// What stands before a label. If any row has a picture, all leave room for one.
#[derive(Clone)]
enum Before { Nothing, Check, Picture(Option<Picture>) }

pub enum Row<A> {
    #[allow(private_interfaces)]
    Item { label: String, before: Before, action: A },
    Line,
    /// A line, and a heading for what follows.
    Title(String),
}
impl<A> Row<A> {
    pub fn new(label: impl Into<String>, action: A) -> Self { Self::check(label, false, action) }
    pub fn check(label: impl Into<String>, checked: bool, action: A) -> Self { Row::Item { label: label.into(), before: if checked { Before::Check } else { Before::Nothing }, action } }
    /// A picture that isn't there yet can follow with [`Menu::set_picture`].
    pub fn picture(label: impl Into<String>, picture: Option<Picture>, action: A) -> Self { Row::Item { label: label.into(), before: Before::Picture(picture), action } }
    fn high(&self) -> f32 { match self { Row::Item { .. } => ROW, Row::Line => LINE, Row::Title(_) => LINE + TITLE } }
    /// Draws an item with its corner at `(x, y)`. Labels start `indent` further right.
    fn draw(&self, c: &Canvas, [x, y, w]: [f32; 3], indent: f32, colour: [f32; 4], s: f32) -> Result<()> {
        let Row::Item { label, before, .. } = self else { return Ok(()) };
        match before {
            Before::Check => c.text("\u{E73E}", Font::Icon, 12. * s, [x + 8. * s, y, 20. * s, ROW * s], Align::Left, colour)?,
            Before::Picture(Some(p)) => { let d = PICTURE * s; c.picture(&p.1, (p.0, p.0), [(x + 6. * s).round(), (y + (ROW * s - d) / 2.).round(), d, d], 0.)? }
            Before::Picture(None) | Before::Nothing => {}
        }
        c.text(label, Font::Text, 13. * s, [x + indent, y, w - indent, ROW * s], Align::Left, colour)
    }
}
/// How far the labels are from the edge of their rows, at 100% scaling.
fn indent<A>(rows: &[Row<A>]) -> f32 {
    rows.iter().map(|r| match r { Row::Item { before: Before::Picture(_), .. } => 38., Row::Item { before: Before::Check, .. } => 34., _ => 12. }).fold(12., f32::max)
}

pub enum Outcome<A> { Open, Closed, Picked(A) }

/// Which corner of the menu sits at the anchor point.
#[derive(Clone, Copy)]
pub enum From { Below, Above, RightOf, LeftOf }

pub struct Menu<A> {
    surface: Surface,
    _scene: Scene,
    _sheet: Sheet,
    labels: SpriteVisual,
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
const TITLE: f32 = 24.;
/// How large pictures in the rows are, with the room around them that `dress` leaves.
pub const PICTURE: f32 = 24.;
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
        let indent = indent(&rows) * s;
        let widest = rows.iter().map(|r| match r { Row::Item { label, .. } => g.text_width(label, Font::Text, 13. * s), Row::Line | Row::Title(_) => 0. }).fold(0., f32::max);
        let w = (widest + indent + (12. + 2. * PAD) * s).clamp(190. * s, 380. * s).ceil();
        let (mut tops, mut at) = (vec![], PAD * s);
        for r in &rows { tops.push(at); at += r.high() * s }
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
        let mut me = Self { surface, _scene: scene, _sheet: sheet, labels, highlight, access, rows, tops, size: (w, h), scale, selected: None, pointer: Pointer::default(), theme: theme.clone(), pressed: false };
        me.write(g)?;
        if keyboard { me.step(g, 1)? } else { me.tell(title) }
        // It grows out of the place it was opened from.
        me._sheet.grow(g, theme, ((x - left + e) as f32, (y - top + e) as f32))?;
        Ok(me)
    }

    pub fn id(&self) -> WinId { self.surface.id() }

    /// Draws every row.
    fn write(&self, g: &Gfx) -> Result<()> {
        let ((w, h), s, theme) = (self.size, self.scale, &self.theme);
        let indent = indent(&self.rows) * s;
        self.labels.SetBrush(&g.draw(w, h, |c| {
            for (r, top) in self.rows.iter().zip(&self.tops) {
                if matches!(r, Row::Line | Row::Title(_)) { c.fill([14. * s, top + 5. * s, w - 28. * s, 1.], 0., theme.line)? }
                if let Row::Title(text) = r { c.text(text, Font::Bold, theme.size.small * s, [PAD * s + indent, top + LINE * s, w - 2. * PAD * s - indent, TITLE * s], Align::Left, theme.text2)? }
                r.draw(c, [PAD * s, *top, w - 2. * PAD * s], indent, theme.text, s)?
            }
            Ok(())
        })?)
    }
    /// Fills in the picture of the rows whose action is the wanted one.
    pub fn set_picture(&mut self, g: &Gfx, picture: &Picture, wanted: impl Fn(&A) -> bool) -> Result<()> {
        let mut any = false;
        for r in &mut self.rows { if let Row::Item { before: Before::Picture(p), action, .. } = r && wanted(action) { *p = Some(picture.clone()); any = true } }
        if any { self.write(g)?; self.light(g)? }
        Ok(())
    }

    fn tell(&mut self, title: &str) {
        let e = EDGE * self.scale;
        let c: Vec<_> = self.rows.iter().zip(&self.tops).enumerate().filter_map(|(i, (r, t))| match r {
            Row::Item { label, before, .. } => Some(Control::new(
                i as u64 + 1, if matches!(before, Before::Check) { format!("{label}, on") } else { label.clone() }, Role::MenuItem,
                Rect::new(e as i32, (e + t) as i32, (e + self.size.0) as i32, (e + t + ROW * self.scale) as i32),
            )),
            Row::Title(text) => Some(Control::new(i as u64 + 1, text, Role::Label, Rect::new(e as i32, (e + t) as i32, (e + self.size.0) as i32, (e + t + r.high() * self.scale) as i32))),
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
        if let Some(i) = to {
            let (s, t) = (self.scale, &self.theme);
            let w = self.size.0 - 2. * PAD * s;
            self.highlight.SetOffset(v3(PAD * s, self.tops[i]))?;
            self.highlight.SetBrush(&g.draw(w, ROW * s, |c| {
                picked(c, t, [0., 0., w, ROW * s], pressed, s)?;
                if t.contrast { self.rows[i].draw(c, [0., 0., w], indent(&self.rows) * s, t.on_pick, s)? }
                Ok(())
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

    fn pick(&self, i: usize) -> Outcome<A> { match &self.rows[i] { Row::Item { action, .. } => Outcome::Picked(action.clone()), Row::Line | Row::Title(_) => Outcome::Open } }

    /// Call with every event meant for this window.
    pub fn handle(&mut self, g: &Gfx, e: &Event) -> Result<Outcome<A>> {
        match *e {
            // The menu may open under a resting pointer. Only real movement takes over from the keyboard, or Enter
            // could pick something the user never chose, such as restarting the PC.
            Event::Move { x, y, .. } => if self.pointer.moved(x, y) { let i = self.at(x, y); self.select(g, i)? },
            Event::Leave { .. } => self.select(g, None)?,
            Event::Down { x, y, .. } => if let Some(i) = self.at(x, y) { self.select(g, Some(i))?; self.pressed = true; self.light(g)? },
            // Windows' own menus take the right button, too.
            Event::Up { x, y, .. } | Event::RightUp { x, y, .. } => match self.at(x, y) {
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
                if !matches!(self.rows[id as usize - 1], Row::Item { .. }) { return Ok(Outcome::Open) }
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

    /// Uses menus that are never shown. One test, because only one can be the running copy.
    #[test]
    fn only_what_the_user_chose() {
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

        // A heading is passed over, and can't be clicked.
        let rows = vec![Row::new("Open", 1), Row::Title("Recent".into()), Row::new("Plan.docx", 2)];
        let mut m = Menu::build(&g, &theme, 1., "An app", (0, 0), From::Below, Rect::new(0, 0, 800, 600), rows, true).unwrap();
        let win = m.id();
        assert_eq!(m.at(EDGE as i32 + 50, (EDGE + m.tops[1]) as i32 + 20), None);
        assert!(matches!(m.handle(&g, &Event::Access { win, id: 2, focus: false }).unwrap(), Outcome::Open));
        m.handle(&g, &Event::Key { win, key: Key::Down, with: Default::default() }).unwrap();
        assert!(matches!(m.handle(&g, &Event::Key { win, key: Key::Enter, with: Default::default() }).unwrap(), Outcome::Picked(2)));
    }
    #[test]
    fn labels_line_up_beside_pictures() {
        assert_eq!(indent(&[Row::new("a", ()), Row::Line]), 12.);
        assert_eq!(indent(&[Row::new("a", ()), Row::check("b", true, ())]), 34.);
        assert_eq!(indent(&[Row::picture("a", None, ()), Row::Line, Row::new("b", ())]), 38.);
    }
    /// Draws the list of background apps on plain colours into `target/pictures`: cargo test -p ui pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures() {
        let _session = start().unwrap().expect("another copy is running");
        let g = Gfx::new().unwrap();
        let (w, h, s) = (300u32, 340u32, 1.5);
        let mut all = vec![];
        for dark in [true, false] {
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Default::default());
            // Two plain shapes stand in for icons.
            let icon = |round: f32, c: [f32; 4]| Some(Rc::new((36, g.pixels(36, 36, |p| p.fill([3., 3., 30., 30.], round, c)).unwrap())));
            let rows = [Row::picture("Messages", icon(15., [0.1, 0.7, 0.3, 1.]), ()), Row::picture("Notes (didn't quit)", icon(6., [0.2, 0.4, 0.9, 1.]), ()), Row::picture("Still loading", None, ()), Row::Line, Row::new("Show Windows taskbar", ())];
            all.extend(g.pixels(w, h, |c| {
                c.fill([0., 0., w as f32, h as f32], 0., t.solid)?;
                picked(c, &t, [PAD * s, PAD * s, w as f32 - 2. * PAD * s, ROW * s], false, s)?;
                let mut y = PAD * s;
                for r in &rows {
                    if matches!(r, Row::Line) { c.fill([14. * s, y + 5. * s, w as f32 - 28. * s, 1.], 0., t.line)?; y += LINE * s; continue }
                    r.draw(c, [PAD * s, y, w as f32 - 2. * PAD * s], indent(&rows) * s, t.text, s)?;
                    y += ROW * s;
                }
                Ok(())
            }).unwrap());
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = b"BM".to_vec();
        for v in [54 + all.len() as u32, 0, 54, 40, w, (2 * h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(all);
        std::fs::write(dir.join("menu-background.bmp"), f).unwrap();
    }
}
