//! Draws the launcher and knows where everything in it is.
use crate::preview::{self, Preview};
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::files::Drops;
use platform::gfx::{Align, Canvas, Font, Gfx, Scene};
use platform::shell::Monitor;
use platform::system;
use platform::window::{self, Keys, Surface};
use platform::{Interface, Rect, Result, WinId};
use shell_core::{apps::App, commands::icon, edit::Line, peek::{Inside, Peek}, search::{Hit, Kind, Open}};
use std::collections::HashMap;
use ui::glass::{ROOM as EDGE, rounded};
use ui::motion::{appear, blink, resize, v2, v3};
use ui::{Glass, Theme, paint};

const WIDTH: f32 = 660.;
const FIELD: f32 = 64.;
/// Where the typed text starts, after the magnifying glass.
const LEFT: f32 = 57.;
const ROW: f32 = 46.;
const SUM: f32 = 60.;
const HEAD: f32 = 28.;
/// How high the row of kinds is, and each of them.
pub const KINDS: f32 = 36.;
const CHIP: f32 = 28.;
const PAD: f32 = 8.;
/// How high the marks at the right of the chosen row are, and how wide the button among them is.
const KEY: f32 = 20.;
const MORE: f32 = 28.;
const ICON: f32 = 28.;
/// Where icons and headings start.
const SIDE: f32 = 23.;
const HINT: &str = "Search apps and files, or calculate";
const NAME: &str = "New name";
/// Pictures kept, about 7 KB each at 125% scaling.
const PICTURES: usize = 120;

const FIELD_ID: u64 = 1;
const LIST_ID: u64 = 2;
const NEWS_ID: u64 = 3;
pub const MORE_ID: u64 = 4;
const KINDS_ID: u64 = 5;
const PEEK_ID: u64 = 6;
const NOTE_ID: u64 = 7;
const ROWS: u64 = 10;
const CHIPS: u64 = 100;

fn heading(h: &Hit) -> &'static str {
    match h.open { Open::Copy(_) => "Calculator", Open::App(_) => "Apps", Open::Page(_) => "Settings", Open::File { .. } => "Files", Open::Window { .. } => "Open windows", Open::Do(_) => "Commands", Open::Clip(_) => "Copied before", Open::Site(_) => "Web address", Open::Web(_) => "Web" }
}

/// Whether there is more to do with it than opening it.
pub fn has_more(h: &Hit) -> bool { matches!(h.open, Open::App(_) | Open::File { .. }) }
/// The button for that in a row, at 100% scaling.
fn more_in((y, high, _): (f32, f32, bool)) -> [f32; 4] { [WIDTH - SIDE + 3. - MORE, y + (high - KEY) / 2., MORE, KEY] }

/// The name of the group while nothing is typed yet.
const RECENT: &str = "Recently opened";

/// Everything the launcher shows at a moment.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub line: &'a Line,
    /// The line holds a new name for a file, not a search.
    pub naming: bool,
    /// The kinds to choose from, and the one that is chosen.
    pub kind: Option<Kind>,
    /// Something to say, in place of the kinds.
    pub note: Option<&'a str>,
    pub hits: &'a [Hit],
    pub recent: bool,
    pub chosen: Option<usize>,
    /// The user picked that one.
    pub moved: bool,
    pub peek: Option<&'a Peek>,
}
impl View<'_> { fn strip(&self) -> bool { self.kind.is_some() || self.note.is_some() } }

/// Where the results start.
fn top(kinds: bool) -> f32 { if kinds { FIELD + KINDS } else { FIELD } }
/// The top and height of each row, whether it starts a group, and the height of it all. At 100% scaling.
fn layout(hits: &[Hit], recent: bool, kinds: bool) -> (Vec<(f32, f32, bool)>, f32) {
    let (mut at, mut last, mut rows) = (top(kinds), "", vec![]);
    for h in hits {
        let (group, high) = (if recent { RECENT } else { heading(h) }, if matches!(h.open, Open::Copy(_)) { SUM } else { ROW });
        let new = group != last;
        if new { at += HEAD }
        rows.push((at, high, new));
        (at, last) = (at + high, group);
    }
    (rows, if hits.is_empty() && !kinds { at } else { at + PAD })
}

/// Where each kind starts and how wide it is, in physical pixels.
fn chips(g: &Gfx, size: f32, s: f32) -> Vec<(f32, f32)> {
    let text: Vec<f32> = Kind::EVERY.iter().map(|k| g.text_width(k.1, Font::Bold, size * s)).collect();
    // Closer together if Windows' text is large.
    let pad = (((WIDTH - 2. * (SIDE - 9.)) * s - text.iter().sum::<f32>()) / text.len() as f32).min(24. * s);
    let mut at = (SIDE - 9.) * s;
    text.into_iter().map(|w| { let x = at; at += w + pad; (x, w + pad) }).collect()
}
fn paint_kinds(c: &Canvas, t: &Theme, chips: &[(f32, f32)], now: Kind, s: f32) -> Result<()> {
    for ((x, w), (k, name)) in chips.iter().zip(Kind::EVERY) {
        let area = [*x, (2. * s).round(), *w, CHIP * s];
        if k == now { c.fill(area, CHIP / 2. * s, t.pick)? }
        c.text(name, if k == now { Font::Bold } else { Font::Text }, t.size.body * s, area, Align::Center, if k == now { t.on_pick } else { t.text2 })?;
    }
    Ok(())
}

/// What to ask Windows for a picture of.
fn subject(h: &Hit) -> Option<App> {
    match &h.open { Open::App(a) | Open::Window { app: a, .. } => Some(a.clone()), Open::File { path, .. } => Some(App::new("", None, Some(path))), _ => None }
}

/// Draws the rows, with the end of the search line at the top.
#[allow(clippy::too_many_arguments)]
fn paint_rows(g: &Gfx, c: &Canvas, t: &Theme, hits: &[Hit], rows: &[(f32, f32, bool)], recent: bool, chosen: Option<usize>, top: f32, w: f32, s: f32) -> Result<()> {
    let top = top * s;
    for (i, (hit, (y, high, new))) in hits.iter().zip(rows).enumerate() {
        let (y, high) = (y * s - top, high * s);
        if *new { c.text(if recent { RECENT } else { heading(hit) }, Font::Bold, t.size.small * s, [SIDE * s, y - HEAD * s, w - 40. * s, HEAD * s], Align::Left, t.text2)? }
        let (main, side) = if chosen == Some(i) { (t.on_pick, t.on_pick2) } else { (t.text, t.text2) };
        let sum = matches!(hit.open, Open::Copy(_));
        let icon = match hit.open { Open::Page(_) => "\u{E713}", Open::Site(_) | Open::Web(_) => "\u{E774}", Open::Clip(_) => "\u{E77F}", Open::Do(d) => icon(d), _ => "" };
        if !icon.is_empty() { c.text(icon, Font::Icon, 19. * s, [SIDE * s, y, ICON * s, high], Align::Center, main)? }
        let from = if sum { SIDE } else { SIDE + ICON + 14. } * s;
        let aside = g.text_width(&hit.detail, Font::Text, t.size.small * s).min(200. * s);
        let mut until = w - SIDE * s - aside;
        if chosen == Some(i) {
            let mark = |area, text: &str, font| {
                if t.contrast { paint::outline(c, area, 5. * s, s, t.on_pick)? } else { c.fill(area, 5. * s, t.press)? }
                c.text(text, font, 11. * s, area, Align::Center, t.on_pick)
            };
            let tall = KEY * s;
            let mut right = w - (SIDE - 3.) * s;
            if has_more(hit) {
                let wide = MORE * s;
                mark([(right - wide).round(), (y + (high - tall) / 2.).round(), wide, tall], "\u{E712}", Font::Icon)?;
                (right, until) = (right - wide - 6. * s, until - wide - 6. * s);
            }
            // What opens it.
            let wide = (g.text_width("Enter", Font::Bold, 11. * s) + 14. * s).ceil();
            mark([(right - wide).round(), (y + (high - tall) / 2.).round(), wide, tall], "Enter", Font::Bold)?;
            until -= wide + 8. * s;
        }
        c.text(&hit.name, if sum || chosen == Some(i) { Font::Bold } else { Font::Text }, if sum { 24. } else { t.size.list } * s, [from, y, until - from - 12. * s, high], Align::Left, main)?;
        c.text(&hit.detail, Font::Text, t.size.small * s, [until, y, aside + 1., high], Align::Right, side)?;
    }
    Ok(())
}

pub struct Panel {
    /// Says when something dragged from here leaves the window. Nothing can be dropped on it.
    _drops: Option<Drops>,
    access: Access,
    scene: Scene,
    surface: Surface,
    pub monitor: Monitor,
    glass: Glass,
    field: SpriteVisual,
    caret: SpriteVisual,
    /// The kinds to choose from, while they are shown.
    kinds: SpriteVisual,
    kind: Option<Kind>,
    note: Option<String>,
    chips: Vec<(f32, f32)>,
    /// Everything on the glass. Cut off where the glass ends, as that grows and shrinks.
    list: SpriteVisual,
    glow: SpriteVisual,
    icons: ContainerVisual,
    /// By app key. The number says when each was last shown. No brush means it was asked for.
    pictures: HashMap<String, (Option<CompositionSurfaceBrush>, u64)>,
    clock: u64,
    /// How far long text has moved to the left.
    shift: f32,
    height: f32,
    /// In physical pixels: how high the window is, which may still be shrinking.
    window: i32,
    text: f32,
    shown: bool,
    rows: Vec<(f32, f32, bool)>,
    /// The row that shows the button for more.
    more: Option<usize>,
    /// Made when it is first needed.
    preview: Option<Preview>,
    /// How large the preview is while there is one, at 100% scaling.
    aside: Option<(f32, f32)>,
    /// The corner of the window on the screen.
    corner: (i32, i32),
    blinks: bool,
}

impl Panel {
    pub fn new(g: &Gfx, t: &Theme, monitor: Monitor) -> Result<Self> {
        let s = monitor.scale;
        let surface = Surface::new(window::Kind::Popup, "Launcher")?;
        surface.keys(Keys::Typing);
        let access = Access::new(&surface);
        let drops = Drops::new(&surface).ok();
        let scene = g.scene(&surface)?;
        let glass = Glass::new(g, t, t.radius.large * s, s)?;
        scene.root.Children()?.InsertAtTop(&glass.root)?;
        let sprite = || g.comp.CreateSpriteVisual();
        let kinds = sprite()?;
        kinds.SetIsVisible(false)?;
        let (field, caret, list, glow, icons) = (sprite()?, sprite()?, sprite()?, sprite()?, g.comp.CreateContainerVisual()?);
        caret.SetSize(v2((2. * s).max(1.).round(), 26. * s))?;
        caret.SetBrush(&g.solid(t.accent)?)?;
        let on = g.comp.CreateContainerVisual()?;
        on.SetRelativeSizeAdjustment(v2(1., 1.))?;
        on.SetClip(&rounded(&g.comp, &glass.root.cast()?, t.radius.large * s)?)?;
        glass.root.Children()?.InsertAtTop(&on)?;
        let top = on.Children()?;
        for v in [&glow, &list, &kinds, &field, &caret] { top.InsertAtTop(v)? }
        top.InsertAtTop(&icons)?;
        let mut p = Self { _drops: drops, access, scene, surface, monitor, glass, field, caret, kinds, kind: None, note: None, chips: chips(g, t.size.body, s), list, glow, icons, pictures: HashMap::new(), clock: 0, shift: 0., height: FIELD, window: 0, text: t.size.input, shown: false, rows: vec![], more: None, preview: None, aside: None, corner: (0, 0), blinks: t.animate };
        p.draw(g, t, View { line: &Line::default(), naming: false, kind: None, note: None, hits: &[], recent: false, chosen: None, moved: false, peek: None })?;
        Ok(p)
    }
    pub fn id(&self) -> WinId { self.surface.id() }
    pub fn activate(&self) { self.surface.activate(); }
    /// A point in the window, on the screen.
    pub fn on_screen(&self, x: i32, y: i32) -> (i32, i32) { (self.corner.0 + x, self.corner.1 + y) }
    /// Where the menu of the chosen row belongs: below its button.
    pub fn below_more(&self) -> (i32, i32) {
        let [x, y, _, h] = self.more.and_then(|i| self.rows.get(i)).map_or([0.; 4], |r| more_in(*r));
        let s = self.monitor.scale;
        self.on_screen(((EDGE + x) * s) as i32, ((EDGE + y + h + 4.) * s) as i32)
    }
    /// Where a question about a row belongs: below its name.
    pub fn below_row(&self, i: usize) -> (i32, i32) {
        let (y, h, _) = self.rows.get(i).copied().unwrap_or_default();
        let s = self.monitor.scale;
        self.on_screen(((EDGE + SIDE + ICON) * s) as i32, ((EDGE + y + h) * s) as i32)
    }
    /// Whether this is the button for more. It takes the whole height of the row, so it is easy to hit.
    pub fn on_more(&self, x: i32, y: i32) -> bool {
        let row = self.row(x, y);
        row.is_some() && row == self.more && self.inside(x, y).0 >= more_in(self.rows[row.unwrap()])[0] - 3.
    }

    pub fn show(&mut self, g: &Gfx, t: &Theme) -> Result<()> {
        let s = self.monitor.scale;
        appear(&g.comp, &self.scene.root.cast()?, ((WIDTH / 2. + EDGE) * s, (FIELD / 2. + EDGE) * s), t)?;
        self.shown = true;
        blink(&g.comp, &self.caret.cast()?, self.blinks)?;
        self.surface.show(true);
        self.surface.take_over();
        Ok(())
    }
    /// Gets the keyboard, and says whether it has it.
    pub fn take_over(&self) -> bool { self.surface.take_over() }
    pub fn hide(&mut self) -> Result<()> {
        self.shown = false;
        self.surface.show(false);
        self.caret.StopAnimation(&"Opacity".into())
    }

    /// Space below the search line's usual place.
    fn room(&self) -> f32 { self.monitor.rect.height() as f32 / self.monitor.scale * 0.8 - 2. * PAD }
    pub fn fits(&self, hits: &[Hit], recent: bool, kinds: bool) -> bool { layout(hits, recent, kinds).1 <= self.room() }

    /// Draws it all. True if the window should get smaller, with [`Panel::settle`], once the glass has.
    pub fn draw(&mut self, g: &Gfx, t: &Theme, v: View) -> Result<bool> {
        let View { line, hits, recent, chosen, .. } = v;
        let s = self.monitor.scale;
        let (rows, height) = layout(hits, recent, v.strip());
        (self.rows, self.height) = (rows, height);
        self.more = chosen.filter(|i| hits.get(*i).is_some_and(has_more));
        let (w, h) = ((WIDTH * s).round(), (height * s).round());
        let r = self.monitor.rect;
        self.aside = v.peek.and_then(|_| self.beside());
        // On a very low screen, move up rather than run off the bottom.
        let usual = r.top + (r.height() as f32 * 0.2) as i32;
        let raised = usual > r.bottom - h as i32 - (PAD * s) as i32;
        let smooth = self.shown && t.animate && !raised;
        // The window has to be large enough before the glass grows, and may only shrink after it.
        let later = smooth && h as i32 != self.window && (h as i32) < self.window;
        // A preview needs its room at once.
        self.fit(if later { self.window } else { h as i32 });
        let e = (EDGE * s).round();
        self.glass.root.SetOffset(v3(e, e))?;
        resize(&g.comp, &self.glass.root.cast()?, w, h, t.time.open, smooth)?;
        self.draw_field(g, t, line, v.naming, w)?;
        self.draw_strip(g, t, v.kind, v.note, w)?;
        self.draw_list(g, t, hits, recent, chosen, w, h)?;
        self.draw_icons(g, hits)?;
        self.draw_preview(g, t, v.peek)?;
        self.tell(&v);
        Ok(later)
    }
    /// Makes the window as high as the glass.
    pub fn settle(&mut self) { self.fit((self.height * self.monitor.scale).round() as i32) }
    fn fit(&mut self, h: i32) {
        self.window = h;
        let (r, s) = (self.monitor.rect, self.monitor.scale);
        let (w, e) = ((WIDTH * s).round() as i32, (EDGE * s).round() as i32);
        let (more, high) = self.aside.map_or((0, 0), |(w, h)| (((preview::GAP + w) * s).round() as i32, (h * s).round() as i32));
        let (all, h) = (w + more, h.max(high));
        // It only moves aside if the preview has no room beside it.
        let left = (r.left + (r.width() - w) / 2).min(r.right - all - (PAD * s) as i32).max(r.left);
        let top = (r.top + (r.height() as f32 * 0.2) as i32).min(r.bottom - h - (PAD * s) as i32).max(r.top);
        self.corner = (left - e, top - e);
        self.surface.place(Rect::new(left - e, top - e, left + all + e, top + h + e));
    }

    /// How large a preview can be on this screen, at 100% scaling.
    fn beside(&self) -> Option<(f32, f32)> {
        let wide = (self.monitor.rect.width() as f32 / self.monitor.scale - WIDTH - preview::GAP - 2. * PAD).min(preview::WIDTH);
        (wide >= preview::LEAST).then(|| (wide, preview::HIGH.min(self.room())))
    }
    /// How large pictures in a preview may be, in pixels. Nothing if the screen is too narrow for one.
    pub fn peek_room(&self) -> Option<(u32, u32)> { self.beside().map(|(w, h)| preview::room(w, h, self.monitor.scale)) }
    fn draw_preview(&mut self, g: &Gfx, t: &Theme, p: Option<&Peek>) -> Result<()> {
        let s = self.monitor.scale;
        let (Some(p), Some((w, h))) = (p, self.aside) else { return self.preview.as_mut().map_or(Ok(()), Preview::hide) };
        if self.preview.is_none() { self.preview = Some(Preview::new(g, t, &self.scene.root, s)?) }
        let e = (EDGE * s).round();
        let area = [e + ((WIDTH + preview::GAP) * s).round(), e, (w * s).round(), (h * s).round()];
        self.preview.as_mut().map_or(Ok(()), |v| v.show(g, t, p, area, system::now(), s))
    }

    fn draw_field(&mut self, g: &Gfx, t: &Theme, line: &Line, naming: bool, w: f32) -> Result<()> {
        let s = self.monitor.scale;
        let (h, px, wide) = (FIELD * s, self.text * s, w - (LEFT + 20.) * s);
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
                c.fill([LEFT * s + a, 17. * s, b - a, h - 34. * s], 4. * s, [t.accent[0], t.accent[1], t.accent[2], if t.contrast { 0.45 } else { 0.3 }])?;
            }
            c.within([LEFT * s - 1., 0., wide + 2., h], |c| {
                if line.is_empty() { c.text(if naming { NAME } else { HINT }, Font::Text, px, [LEFT * s, 0., wide, h], Align::Left, t.text2) }
                else { c.text(line.text(), Font::Text, px, [LEFT * s - shift, 0., 100_000., h], Align::Left, t.text) }
            })?;
            c.text(if naming { "\u{E8AC}" } else { "\u{E721}" }, Font::Icon, 20. * s, [SIDE * s, 0., 24. * s, h], Align::Left, t.text2)
        })?)?;
        let x = LEFT * s + caret - shift;
        self.caret.SetOffset(v3(x.round(), (h - 26. * s) / 2.))?;
        blink(&g.comp, &self.caret.cast()?, self.blinks && self.shown)?;
        self.surface.typing_at((EDGE * s + x) as i32, ((EDGE + 16.) * s) as i32);
        Ok(())
    }

    /// The kinds, or a line of text in their place.
    fn draw_strip(&mut self, g: &Gfx, t: &Theme, kind: Option<Kind>, note: Option<&str>, w: f32) -> Result<()> {
        if kind == self.kind && note == self.note.as_deref() { return Ok(()) }
        (self.kind, self.note) = (kind, note.map(Into::into));
        self.kinds.SetIsVisible(kind.is_some() || note.is_some())?;
        let s = self.monitor.scale;
        self.kinds.SetOffset(v3(0., (FIELD * s).round()))?;
        self.kinds.SetSize(v2(w, (KINDS * s).round()))?;
        self.kinds.SetBrush(&g.draw(w, (KINDS * s).round(), |c| match (note, kind) {
            (Some(n), _) => c.text(n, Font::Text, t.size.body * s, [SIDE * s, 2. * s, w - 2. * SIDE * s, CHIP * s], Align::Left, t.text2),
            (_, Some(k)) => paint_kinds(c, t, &self.chips, k, s),
            _ => Ok(()),
        })?)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_list(&mut self, g: &Gfx, t: &Theme, hits: &[Hit], recent: bool, chosen: Option<usize>, w: f32, h: f32) -> Result<()> {
        let s = self.monitor.scale;
        self.list.SetIsVisible(!hits.is_empty())?;
        self.glow.SetIsVisible(chosen.is_some())?;
        if hits.is_empty() { return Ok(()) }
        let from = self.top();
        let top = from * s;
        self.list.SetOffset(v3(0., top))?;
        self.list.SetSize(v2(w, h - top))?;
        let rows = &self.rows;
        self.list.SetBrush(&g.draw(w, h - top, |c| paint_rows(g, c, t, hits, rows, recent, chosen, from, w, s))?)?;
        if let Some((y, high, _)) = chosen.and_then(|i| rows.get(i)) {
            let (gw, gh) = (w - 2. * PAD * s, high * s);
            self.glow.SetOffset(v3(PAD * s, y * s))?;
            self.glow.SetSize(v2(gw, gh))?;
            self.glow.SetBrush(&g.draw(gw, gh, |c| paint::picked(c, t, [0., 0., gw, gh], false, s))?)?;
        }
        Ok(())
    }

    fn top(&self) -> f32 { top(self.kind.is_some() || self.note.is_some()) }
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
            v.SetOffset(v3((SIDE * s).round(), (y * s + (high * s - d) / 2.).round()))?;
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
    pub fn kind_at(&self, x: i32, y: i32) -> Option<Kind> {
        let (x, y) = self.inside(x, y);
        if self.kind.is_none() || self.note.is_some() || !(FIELD..FIELD + KINDS).contains(&y) { return None }
        let x = x * self.monitor.scale;
        self.chips.iter().zip(Kind::EVERY).find(|((from, w), _)| (*from..from + w).contains(&x)).map(|(_, k)| k.0)
    }
    pub fn kind_of(id: u64) -> Option<Kind> { Kind::EVERY.get(id.checked_sub(CHIPS)? as usize).map(|k| k.0) }
    pub fn in_field(&self, x: i32, y: i32) -> bool { let (x, y) = self.inside(x, y); (0. ..WIDTH).contains(&x) && (0. ..FIELD).contains(&y) }
    /// Whether this is neither on the launcher nor on the preview.
    pub fn outside(&self, x: i32, y: i32) -> bool {
        let (x, y) = self.inside(x, y);
        let on = |from: f32, w: f32, h: f32| (from..from + w).contains(&x) && (0. ..h).contains(&y);
        !on(0., WIDTH, self.height) && !self.aside.is_some_and(|(w, h)| on(WIDTH + preview::GAP, w, h))
    }
    /// Whether the pointer has left the window, also during a drag.
    pub fn left(&self) -> bool { let (x, y) = platform::shell::pointer(); !self.surface.area().contains(x, y) }
    pub fn text_at(&self, g: &Gfx, line: &Line, x: i32) -> usize {
        let s = self.monitor.scale;
        g.text_hit(line.text(), Font::Text, self.text * s, x as f32 - (EDGE + LEFT) * s + self.shift)
    }

    pub fn row_of(id: u64) -> Option<usize> { id.checked_sub(ROWS).map(|i| i as usize) }
    fn tell(&mut self, v: &View) {
        let View { line, hits, recent, chosen, moved, .. } = *v;
        let s = self.monitor.scale;
        let area = |y: f32, h: f32| Rect::new((EDGE * s) as i32, ((EDGE + y) * s) as i32, ((EDGE + WIDTH) * s) as i32, ((EDGE + y + h) * s) as i32);
        let (called, hint) = if v.naming { (NAME, NAME) } else { ("Search", HINT) };
        let hint = State::Text { line: line.clone(), hint: hint.into() };
        let mut c = vec![Control::new(FIELD_ID, called, Role::TextInput, area(0., FIELD)).state(hint)];
        if let Some(n) = v.note { c.push(Control::new(NOTE_ID, n, Role::Label, area(FIELD, KINDS)).state(State::Live)) }
        if let Some(now) = self.kind.filter(|_| v.note.is_none()) {
            c.push(Control::new(KINDS_ID, "Show", Role::RadioGroup, area(FIELD, KINDS)));
            for (i, ((x, w), (k, name))) in self.chips.iter().zip(Kind::EVERY).enumerate() {
                let mut r = area(FIELD + 2., CHIP);
                (r.left, r.right) = ((EDGE * s + x) as i32, (EDGE * s + x + w) as i32);
                c.push(Control::new(CHIPS + i as u64, name, Role::RadioButton, r).state(State::Chosen(k == now)).inside(KINDS_ID));
            }
        }
        // Tab changes the kind while the keyboard stays in the search field, so it has to be read out.
        let only = self.kind.filter(|k| *k != Kind::All).map_or(String::new(), |k| format!("{}: ", Kind::EVERY[k as usize].1));
        if hits.is_empty() && !only.is_empty() { c.push(Control::new(NEWS_ID, format!("{only}no results"), Role::Label, area(FIELD, 1.)).state(State::Live)) }
        if !hits.is_empty() {
            // While typing, the first result is read out without moving the reader's focus.
            let first = &hits[0];
            let n = hits.len();
            c.push(Control::new(NEWS_ID, if recent { format!("{n} opened lately") } else { format!("{only}{}, {}. {n} result{}", first.name, first.detail, if n == 1 { "" } else { "s" }) }, Role::Label, area(FIELD, 1.)).state(State::Live));
            c.push(Control::new(LIST_ID, if recent { RECENT } else { "Results" }, Role::ListBox, area(self.top(), self.height - self.top())));
            for (i, (h, r)) in hits.iter().zip(&self.rows).enumerate() {
                c.push(Control::new(ROWS + i as u64, format!("{}, {}", h.name, h.detail), Role::ListBoxOption, area(r.0, r.1)).state(State::Chosen(chosen == Some(i))).inside(LIST_ID));
            }
            if let Some(i) = self.more {
                let [x, y, w, h] = more_in(self.rows[i]);
                c.push(Control::new(MORE_ID, "Options", Role::Button, Rect::new(((EDGE + x) * s) as i32, ((EDGE + y) * s) as i32, ((EDGE + x + w) * s) as i32, ((EDGE + y + h) * s) as i32)).help(hits[i].name.clone()));
            }
        }
        if let (Some(p), Some((w, h))) = (v.peek.filter(|p| p.inside != Inside::Waiting), self.aside) {
            let mut r = area(0., h);
            (r.left, r.right) = (((EDGE + WIDTH + preview::GAP) * s) as i32, ((EDGE + WIDTH + preview::GAP + w) * s) as i32);
            let (at, folder) = preview::place(p, system::now());
            c.push(Control::new(PEEK_ID, format!("Preview of {}. {}. {at}. {folder}", p.name(), p.about()), Role::Label, r).state(State::Live));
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
        assert_eq!(layout(&[], true, false), (vec![], FIELD));
        assert_eq!(layout(&[], false, true), (vec![], FIELD + KINDS + PAD), "a kind without results");
        let (rows, all) = layout(&[hit(Open::Copy(String::new())), app(), app(), hit(Open::Web(String::new()))], false, false);
        assert_eq!(rows.iter().map(|r| r.2).collect::<Vec<_>>(), [true, true, false, true]);
        assert_eq!(layout(&[app(), hit(Open::Page("")), app()], true, false).0.iter().map(|r| r.2).collect::<Vec<_>>(), [true, false, false], "what was opened lately is one group");
        assert_eq!(all, FIELD + 3. * HEAD + SUM + 3. * ROW + PAD);
    }
    /// Draws the results into `target/pictures`, without a window: cargo test -p launcher pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures() {
        let _session = platform::window::start().unwrap().expect("another copy is running");
        let g = Gfx::new().unwrap();
        preview::tests::draw(&g);
        let hits = [
            Hit { open: Open::App(App::new("Visual Studio Code", None, None)), name: "Visual Studio Code".into(), detail: "App".into() },
            Hit { open: Open::File { path: String::new(), folder: false }, name: "Notes about code.docx".into(), detail: "Documents".into() },
            Hit { open: Open::Web("code".into()), name: "Search the web for \u{201C}code\u{201D}".into(), detail: "Default browser".into() },
        ];
        let (rows, height) = layout(&hits, false, true);
        let s = 1.5;
        let (w, h) = ((WIDTH * s) as u32, ((height - FIELD) * s) as u32);
        let mut all = vec![];
        for (dark, chosen, kind) in [(true, 0, Kind::All), (false, 1, Kind::Documents), (true, 2, Kind::Inside)] {
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Default::default());
            all.extend(g.pixels(w, h, |c| {
                c.fill([0., 0., w as f32, h as f32], 0., t.solid)?;
                paint::picked(c, &t, [PAD * s, (rows[chosen].0 - FIELD) * s, w as f32 - 2. * PAD * s, ROW * s], false, s)?;
                paint_kinds(c, &t, &chips(&g, t.size.body, s), kind, s)?;
                paint_rows(&g, c, &t, &hits, &rows, false, Some(chosen), FIELD, w as f32, s)
            }).unwrap());
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = b"BM".to_vec();
        for v in [54 + all.len() as u32, 0, 54, 40, w, (3 * h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(all);
        std::fs::write(dir.join("launcher-rows.bmp"), f).unwrap();

        // Everything that isn't opened: windows, commands with their icons, and copied texts.
        use shell_core::{clips::Clip, commands::{State as Can, offers}};
        let clip = Clip { text: String::new(), what: Default::default(), pinned: false, at: 0 };
        let mut hits = vec![Hit { open: Open::Window { handle: 1, app: App::new("Excel", None, None) }, name: "Budget 2026 with a rather long name that can't fit in the room there is here.xlsx".into(), detail: "Excel".into() }];
        hits.extend(offers(&Can { dark: false, overview: true, muted: Some(false), track: Some((true, true, true)) }).into_iter().map(|o| Hit { open: Open::Do(o.what), name: o.name, detail: o.detail.into() }));
        hits.push(Hit { open: Open::Clip(clip), name: "ship to 5 Main Street".into(), detail: "Copied 3 minutes ago".into() });
        let (rows, height) = layout(&hits, false, true);
        let h = ((height - FIELD) * s) as u32;
        let mut both = vec![];
        for dark in [true, false] {
            let t = Theme::new(&platform::theme::System { dark, accent: [0, 120, 212], transparency: false, animations: true, energy_saver: false, contrast: None, wall: None }, &Default::default());
            both.push(g.pixels(w, h, |c| {
                c.fill([0., 0., w as f32, h as f32], 0., t.solid)?;
                paint::picked(c, &t, [PAD * s, (rows[1].0 - FIELD) * s, w as f32 - 2. * PAD * s, ROW * s], false, s)?;
                paint_kinds(c, &t, &chips(&g, t.size.body, s), Kind::All, s)?;
                paint_rows(&g, c, &t, &hits, &rows, false, Some(1), FIELD, w as f32, s)
            }).unwrap());
        }
        // Side by side.
        let line = w as usize * 4;
        let all: Vec<u8> = both[0].chunks(line).zip(both[1].chunks(line)).flat_map(|(a, b)| [a, b].concat()).collect();
        let mut f = b"BM".to_vec();
        for v in [54 + all.len() as u32, 0, 54, 40, 2 * w, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(all);
        std::fs::write(dir.join("launcher-commands.bmp"), f).unwrap();
    }
}
