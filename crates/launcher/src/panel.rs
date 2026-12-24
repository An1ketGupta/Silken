//! Draws the launcher and knows where everything in it is.
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::gfx::{Align, Font, Gfx, Scene};
use platform::shell::Monitor;
use platform::window::{Keys, Kind, Surface};
use platform::{Interface, Rect, Result, WinId};
use shell_core::{apps::App, edit::Line, search::{Hit, Open}};
use std::collections::HashMap;
use ui::motion::{appear, blink, v2, v3};
use ui::{Glass, Theme};

const WIDTH: f32 = 640.;
const FIELD: f32 = 60.;
const TEXT: f32 = 20.;
/// Where the typed text starts, after the magnifying glass.
const LEFT: f32 = 54.;
const ROW: f32 = 42.;
const SUM: f32 = 60.;
const HEAD: f32 = 28.;
const PAD: f32 = 8.;
const ICON: f32 = 26.;
/// Room for the shadow.
const EDGE: f32 = 20.;
const HINT: &str = "Search apps and files, or calculate";
/// Pictures kept, about 7 KB each at 125% scaling.
const PICTURES: usize = 120;

const FIELD_ID: u64 = 1;
const LIST_ID: u64 = 2;
const NEWS_ID: u64 = 3;
const ROWS: u64 = 10;

fn heading(h: &Hit) -> &'static str {
    match h.open { Open::Copy(_) => "Calculator", Open::App(_) => "Apps", Open::Page(_) => "Settings", Open::File { .. } => "Files", Open::Web(_) => "Web" }
}

/// The top and height of each row, whether it starts a group, and the height of it all. At 100% scaling.
fn layout(hits: &[Hit]) -> (Vec<(f32, f32, bool)>, f32) {
    let (mut at, mut last, mut rows) = (FIELD, "", vec![]);
    for h in hits {
        let (group, high) = (heading(h), if matches!(h.open, Open::Copy(_)) { SUM } else { ROW });
        let new = group != last;
        if new { at += HEAD }
        rows.push((at, high, new));
        (at, last) = (at + high, group);
    }
    (rows, if hits.is_empty() { at } else { at + PAD })
}

/// What to ask Windows for a picture of.
fn subject(h: &Hit) -> Option<App> {
    match &h.open { Open::App(a) => Some(a.clone()), Open::File { path, .. } => Some(App::new("", None, Some(path))), _ => None }
}

pub struct Panel {
    access: Access,
    scene: Scene,
    surface: Surface,
    pub monitor: Monitor,
    glass: Glass,
    field: SpriteVisual,
    caret: SpriteVisual,
    list: SpriteVisual,
    glow: SpriteVisual,
    icons: ContainerVisual,
    /// By app key. The number says when each was last shown. No brush means it was asked for.
    pictures: HashMap<String, (Option<CompositionSurfaceBrush>, u64)>,
    clock: u64,
    /// How far long text has moved to the left.
    shift: f32,
    height: f32,
    rows: Vec<(f32, f32, bool)>,
    blinks: bool,
}

impl Panel {
    pub fn new(g: &Gfx, t: &Theme, monitor: Monitor) -> Result<Self> {
        let s = monitor.scale;
        let surface = Surface::new(Kind::Popup, "Launcher")?;
        surface.keys(Keys::Typing);
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let glass = Glass::new(g, t, 22. * s, s)?;
        scene.root.Children()?.InsertAtTop(&glass.root)?;
        let sprite = || g.comp.CreateSpriteVisual();
        let (field, caret, list, glow, icons) = (sprite()?, sprite()?, sprite()?, sprite()?, g.comp.CreateContainerVisual()?);
        caret.SetSize(v2((1.5 * s).max(1.).round(), 24. * s))?;
        caret.SetBrush(&g.solid(t.text)?)?;
        let top = glass.root.Children()?;
        for v in [&glow, &list, &field, &caret] { top.InsertAtTop(v)? }
        top.InsertAtTop(&icons)?;
        let mut p = Self { access, scene, surface, monitor, glass, field, caret, list, glow, icons, pictures: HashMap::new(), clock: 0, shift: 0., height: FIELD, rows: vec![], blinks: t.animate };
        p.draw(g, t, &Line::default(), &[], None, false)?;
        Ok(p)
    }
    pub fn id(&self) -> WinId { self.surface.id() }

    pub fn show(&self, g: &Gfx, t: &Theme) -> Result<()> {
        let s = self.monitor.scale;
        appear(&g.comp, &self.scene.root.cast()?, ((WIDTH / 2. + EDGE) * s, (FIELD / 2. + EDGE) * s), t.animate)?;
        self.surface.show(true);
        self.surface.activate();
        Ok(())
    }
    pub fn hide(&mut self) -> Result<()> {
        self.surface.show(false);
        self.caret.StopAnimation(&"Opacity".into())
    }

    /// Space below the search line's usual place.
    fn room(&self) -> f32 { self.monitor.rect.height() as f32 / self.monitor.scale * 0.76 - 2. * PAD }
    pub fn fits(&self, hits: &[Hit]) -> bool { layout(hits).1 <= self.room() }

    pub fn draw(&mut self, g: &Gfx, t: &Theme, line: &Line, hits: &[Hit], chosen: Option<usize>, moved: bool) -> Result<()> {
        let s = self.monitor.scale;
        let (rows, height) = layout(hits);
        (self.rows, self.height) = (rows, height);
        let (w, h) = ((WIDTH * s).round(), (height * s).round());
        let r = self.monitor.rect;
        let (left, top) = (r.left + (r.width() - w as i32) / 2, r.top + (r.height() as f32 * 0.24) as i32);
        // On a very low screen, move up rather than run off the bottom.
        let top = top.min(r.bottom - h as i32 - (PAD * s) as i32).max(r.top);
        let e = (EDGE * s) as i32;
        self.surface.place(Rect::new(left - e, top - e, left + w as i32 + e, top + h as i32 + e));
        self.glass.place(e as f32, e as f32, w, h)?;
        self.draw_field(g, t, line, w)?;
        self.draw_list(g, t, hits, chosen, w, h)?;
        self.draw_icons(g, hits)?;
        self.tell(line, hits, chosen, moved);
        Ok(())
    }

    fn draw_field(&mut self, g: &Gfx, t: &Theme, line: &Line, w: f32) -> Result<()> {
        let s = self.monitor.scale;
        let (h, px, wide) = (FIELD * s, TEXT * s, w - (LEFT + 20.) * s);
        let caret = g.text_at(line.text(), Font::Text, px, line.cursor());
        // Keep the cursor in view when the text is longer than the line.
        self.shift = self.shift.min(caret).max(caret - wide);
        if g.text_width(line.text(), Font::Text, px) <= wide { self.shift = 0. }
        let (from, to) = line.selection();
        let marks = (from != to).then(|| (g.text_at(line.text(), Font::Text, px, from), g.text_at(line.text(), Font::Text, px, to)));
        let shift = self.shift;
        self.field.SetSize(v2(w, h))?;
        self.field.SetBrush(&g.draw(w, h, |c| {
            if let Some((a, b)) = marks {
                let (a, b) = ((a - shift).max(0.), (b - shift).min(wide));
                c.fill([LEFT * s + a, 16. * s, b - a, h - 32. * s], 4. * s, [t.accent[0], t.accent[1], t.accent[2], 0.45])?;
            }
            c.within([LEFT * s - 1., 0., wide + 2., h], |c| {
                if line.is_empty() { c.text(HINT, Font::Text, px, [LEFT * s, 0., wide, h], Align::Left, t.text2) }
                else { c.text(line.text(), Font::Text, px, [LEFT * s - shift, 0., 100_000., h], Align::Left, t.text) }
            })?;
            c.text("\u{E721}", Font::Icon, 20. * s, [20. * s, 0., 24. * s, h], Align::Left, t.text2)
        })?)?;
        let x = LEFT * s + caret - shift;
        self.caret.SetOffset(v3(x.round(), 18. * s))?;
        blink(&g.comp, &self.caret.cast()?, self.blinks)?;
        self.surface.typing_at((EDGE * s + x) as i32, ((EDGE + 16.) * s) as i32);
        Ok(())
    }

    fn draw_list(&mut self, g: &Gfx, t: &Theme, hits: &[Hit], chosen: Option<usize>, w: f32, h: f32) -> Result<()> {
        let s = self.monitor.scale;
        self.list.SetIsVisible(!hits.is_empty())?;
        self.glow.SetIsVisible(chosen.is_some())?;
        if hits.is_empty() { return Ok(()) }
        let top = FIELD * s;
        self.list.SetOffset(v3(0., top))?;
        self.list.SetSize(v2(w, h - top))?;
        let rows = &self.rows;
        self.list.SetBrush(&g.draw(w, h - top, |c| {
            c.fill([0., 0., w, 1.], 0., t.fill)?;
            for (i, (hit, (y, high, new))) in hits.iter().zip(rows).enumerate() {
                let (y, high) = (y * s - top, high * s);
                if *new { c.text(heading(hit), Font::Bold, 12. * s, [20. * s, y - HEAD * s, w - 40. * s, HEAD * s], Align::Left, t.text2)? }
                let (main, side) = if chosen == Some(i) { (t.on_accent, t.on_accent) } else { (t.text, t.text2) };
                let sum = matches!(hit.open, Open::Copy(_));
                let icon = match hit.open { Open::Page(_) => "\u{E713}", Open::Web(_) => "\u{E774}", _ => "" };
                if !icon.is_empty() { c.text(icon, Font::Icon, 18. * s, [20. * s, y, ICON * s, high], Align::Center, main)? }
                let from = if sum { 20. } else { 20. + ICON + 12. } * s;
                let aside = g.text_width(&hit.detail, Font::Text, 12. * s).min(200. * s);
                let until = w - 20. * s - aside;
                c.text(&hit.name, if sum { Font::Bold } else { Font::Text }, if sum { 24. } else { 14. } * s, [from, y, until - from - 12. * s, high], Align::Left, main)?;
                c.text(&hit.detail, Font::Text, 12. * s, [until, y, aside + 1., high], Align::Right, side)?;
            }
            Ok(())
        })?)?;
        if let Some((y, high, _)) = chosen.and_then(|i| rows.get(i)) {
            let (gw, gh) = (w - 2. * PAD * s, high * s);
            self.glow.SetOffset(v3(PAD * s, y * s))?;
            self.glow.SetSize(v2(gw, gh))?;
            self.glow.SetBrush(&g.draw(gw, gh, |c| c.fill([0., 0., gw, gh], 10. * s, t.accent))?)?;
        }
        Ok(())
    }

    fn picture_size(&self) -> u32 { (ICON * self.monitor.scale).round() as u32 }

    fn draw_icons(&mut self, g: &Gfx, hits: &[Hit]) -> Result<()> {
        let s = self.monitor.scale;
        let all = self.icons.Children()?;
        all.RemoveAll()?;
        self.clock += 1;
        for (h, (y, high, _)) in hits.iter().zip(&self.rows) {
            let Some(p) = subject(h).and_then(|a| self.pictures.get_mut(&a.key)) else { continue };
            p.1 = self.clock;
            let Some(b) = &p.0 else { continue };
            let v = g.comp.CreateSpriteVisual()?;
            let d = (ICON * s).round();
            v.SetSize(v2(d, d))?;
            v.SetOffset(v3((20. * s).round(), (y * s + (high * s - d) / 2.).round()))?;
            v.SetBrush(b)?;
            all.InsertAtTop(&v)?;
        }
        Ok(())
    }
    /// Pictures that haven't been asked for yet.
    pub fn wanted(&mut self, hits: &[Hit]) -> Vec<(App, u32)> {
        let size = self.picture_size();
        while self.pictures.len() > PICTURES {
            let oldest = self.pictures.iter().min_by_key(|p| p.1.1).unwrap().0.clone();
            self.pictures.remove(&oldest);
        }
        let new: Vec<App> = hits.iter().filter_map(subject).filter(|a| !self.pictures.contains_key(&a.key)).collect();
        for a in &new { self.pictures.insert(a.key.clone(), (None, self.clock)); }
        new.into_iter().map(|a| (a, size)).collect()
    }
    pub fn picture(&mut self, g: &Gfx, key: &str, size: u32, px: &[u8], hits: &[Hit]) -> Result<()> {
        if size != self.picture_size() { return Ok(()) }
        let Some(p) = self.pictures.get_mut(key) else { return Ok(()) };
        p.0 = Some(g.image(size, px)?);
        self.draw_icons(g, hits)
    }

    fn inside(&self, x: i32, y: i32) -> (f32, f32) { let s = self.monitor.scale; (x as f32 / s - EDGE, y as f32 / s - EDGE) }
    pub fn row(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = self.inside(x, y);
        (PAD..WIDTH - PAD).contains(&x).then(|| self.rows.iter().position(|r| y >= r.0 && y < r.0 + r.1)).flatten()
    }
    pub fn in_field(&self, x: i32, y: i32) -> bool { let (x, y) = self.inside(x, y); (0. ..WIDTH).contains(&x) && (0. ..FIELD).contains(&y) }
    pub fn outside(&self, x: i32, y: i32) -> bool { let (x, y) = self.inside(x, y); !(0. ..WIDTH).contains(&x) || !(0. ..self.height).contains(&y) }
    pub fn text_at(&self, g: &Gfx, line: &Line, x: i32) -> usize {
        let s = self.monitor.scale;
        g.text_hit(line.text(), Font::Text, TEXT * s, x as f32 - (EDGE + LEFT) * s + self.shift)
    }

    pub fn row_of(id: u64) -> Option<usize> { id.checked_sub(ROWS).map(|i| i as usize) }
    fn tell(&mut self, line: &Line, hits: &[Hit], chosen: Option<usize>, moved: bool) {
        let s = self.monitor.scale;
        let area = |y: f32, h: f32| Rect::new((EDGE * s) as i32, ((EDGE + y) * s) as i32, ((EDGE + WIDTH) * s) as i32, ((EDGE + y + h) * s) as i32);
        let hint = State::Text { line: line.clone(), hint: HINT.into() };
        let mut c = vec![Control::new(FIELD_ID, "Search", Role::TextInput, area(0., FIELD)).state(hint)];
        if !hits.is_empty() {
            // While typing, the first result is read out without moving the reader's focus.
            let first = &hits[0];
            let n = hits.len();
            c.push(Control::new(NEWS_ID, format!("{}, {}. {n} result{}", first.name, first.detail, if n == 1 { "" } else { "s" }), Role::Label, area(FIELD, 1.)).state(State::Live));
            c.push(Control::new(LIST_ID, "Results", Role::ListBox, area(FIELD, self.height - FIELD)));
            for (i, (h, r)) in hits.iter().zip(&self.rows).enumerate() {
                c.push(Control::new(ROWS + i as u64, format!("{}, {}", h.name, h.detail), Role::ListBoxOption, area(r.0, r.1)).state(State::Chosen(chosen == Some(i))).inside(LIST_ID));
            }
        }
        self.access.set_with("Launcher", Role::Dialog, &c, FIELD_ID, chosen.filter(|_| moved).map_or(0, |i| ROWS + i as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_get_one_heading_each() {
        let hit = |open| Hit { open, name: String::new(), detail: String::new() };
        let app = || hit(Open::App(App::new("a", None, None)));
        assert_eq!(layout(&[]), (vec![], FIELD));
        let (rows, all) = layout(&[hit(Open::Copy(String::new())), app(), app(), hit(Open::Web(String::new()))]);
        assert_eq!(rows.iter().map(|r| r.2).collect::<Vec<_>>(), [true, true, false, true]);
        assert_eq!(all, FIELD + 3. * HEAD + SUM + 3. * ROW + PAD);
    }
}
