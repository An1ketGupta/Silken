//! One monitor's share of the overview.
use crate::Icons;
use platform::access::{Access, Control, Role, State};
use platform::comp::*;
use platform::files::Thumb;
use platform::gfx::{Align, Font, Gfx, Rgba, Scene};
use platform::shell::Monitor;
use platform::window::{Kind, Surface};
use platform::{Interface, Rect, Result, WinId};
use shell_core::apps::{Handle, Window};
use shell_core::layout::contain;
use shell_core::overview::{Area, Room, Tile, arrange};
use shell_core::pointer::Pointer;
use std::cell::Cell;
use ui::Theme;
use ui::glass::backdrop;
use ui::motion::{fade, v2, v3};

/// Free space at the sides, and at the top and bottom.
const MARGIN: (f32, f32) = (48., 44.);
const GAP: f32 = 28.;
const CAPTION: f32 = 40.;
/// How far the highlight reaches around a window.
const RING: f32 = 8.;
const RADIUS: f32 = 14.;
const TITLE: f32 = 13.;
const SMALL_ICON: f32 = 20.;
const LARGE_ICON: f32 = 64.;
const BUTTON: f32 = 28.;
/// Size of the card for a minimised window, as a share of the monitor.
const CARD: (f32, f32) = (0.36, 0.36);
/// The list in the accessibility tree. Windows use the ids below it.
const LIST: u64 = 9_999;

/// What assistive tools hear about one window.
pub struct Said { pub id: u64, pub name: String, pub screen: usize, pub place: Area, pub button: Area }

pub struct Screen {
    // Pictures must go before the window they are drawn in.
    thumbs: Vec<(Handle, Thumb)>,
    access: Access,
    scene: Scene,
    surface: Surface,
    pub monitor: Monitor,
    main: bool,
    ring: SpriteVisual,
    content: ContainerVisual,
    button: SpriteVisual,
    cross: [CompositionSurfaceBrush; 2],
    hint: SpriteVisual,
    icons: Vec<SpriteVisual>,
    /// Windows shown as an icon on a card, because there is no picture.
    cards: Vec<bool>,
    lit: Cell<Option<usize>>,
    /// In client pixels.
    tiles: Vec<Tile>,
    pub pointer: Pointer,
}

fn inside([x, y, w, h]: Area, a: f32, b: f32) -> bool { a >= x && a < x + w && b >= y && b < y + h }
fn pixels([x, y, w, h]: Area) -> Rect { Rect::new(x.round() as i32, y.round() as i32, (x + w).round() as i32, (y + h).round() as i32) }

impl Screen {
    pub fn new(g: &Gfx, t: &Theme, monitor: Monitor, main: bool) -> Result<Self> {
        let s = monitor.scale;
        // Only one window can have the keyboard. Clicks on the others must not take it away.
        let surface = Surface::new(if main { Kind::Popup } else { Kind::Panel }, "Window overview")?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let all = scene.root.Children()?;
        all.InsertAtTop(&backdrop(g, t)?)?;

        // One small stretched picture, so moving the highlight draws nothing.
        let side = (2. * RADIUS + 12.) * s;
        let img = g.draw(side.round(), side.round(), |c| {
            let side = side.round();
            // High contrast uses solid colours, which would cover the title.
            if t.fill[3] < 1. { c.fill([0., 0., side, side], RADIUS * s, faint(t.fill))? }
            c.stroke([1.5 * s, 1.5 * s, side - 3. * s, side - 3. * s], (RADIUS - 1.5) * s, 3. * s, t.accent)
        })?;
        img.SetStretch(CompositionStretch::Fill)?;
        let nine = g.comp.CreateNineGridBrush()?;
        nine.SetSource(&img)?;
        nine.SetInsets(((RADIUS + 4.) * s).round())?;
        let ring = g.comp.CreateSpriteVisual()?;
        ring.SetBrush(&nine)?;
        ring.SetIsVisible(false)?;
        all.InsertAtTop(&ring)?;
        let content = g.comp.CreateContainerVisual()?;
        content.SetRelativeSizeAdjustment(v2(1., 1.))?;
        all.InsertAtTop(&content)?;

        let b = (BUTTON * s).round();
        let cross = |hot: bool| g.draw(b, b, |c| {
            if hot { c.fill([0., 0., b, b], b / 2., t.accent)? }
            c.text("\u{E8BB}", Font::Icon, 11. * s, [0., 0., b, b], Align::Center, if hot { t.on_accent } else { t.text })
        });
        let cross = [cross(false)?, cross(true)?];
        let button = g.comp.CreateSpriteVisual()?;
        button.SetSize(v2(b, b))?;
        button.SetIsVisible(false)?;
        all.InsertAtTop(&button)?;

        let (w, h) = ((460. * s).round(), (28. * s).round());
        let hint = g.comp.CreateSpriteVisual()?;
        if main { hint.SetBrush(&g.draw(w, h, |c| c.text("Enter switches  \u{2022}  Delete closes the window  \u{2022}  Esc goes back", Font::Text, 12. * s, [0., 0., w, h], Align::Center, t.text))?)? }
        hint.SetSize(v2(w, h))?;
        hint.SetOffset(v3(((monitor.rect.width() as f32 - w) / 2.).round(), (monitor.rect.height() as f32 - h - 8. * s).round()))?;
        hint.SetIsVisible(false)?;
        all.InsertAtTop(&hint)?;
        surface.place(monitor.rect);
        Ok(Self { thumbs: vec![], access, scene, surface, monitor, main, ring, content, button, cross, hint, icons: vec![], cards: vec![], lit: Cell::new(None), tiles: vec![], pointer: Pointer::default() })
    }

    pub fn id(&self) -> WinId { self.surface.id() }
    pub fn root(&self) -> Result<Visual> { self.scene.root.cast() }
    /// Size of a window's icon: small beside its title, or large on its card.
    pub fn icon(&self, at: usize) -> u32 { (if self.cards[at] { LARGE_ICON } else { SMALL_ICON } * self.monitor.scale).round() as u32 }
    pub fn set_icon(&self, at: usize, b: &CompositionSurfaceBrush) -> Result<()> { self.icons[at].SetBrush(b) }

    /// Shows these windows. `none` says that there are none on any monitor.
    pub fn fill(&mut self, g: &Gfx, t: &Theme, list: &[&Window], icons: &Icons, none: bool) -> Result<()> {
        let s = self.monitor.scale;
        let (w, h) = (self.monitor.rect.width() as f32, self.monitor.rect.height() as f32);
        self.thumbs.retain(|x| list.iter().any(|w| w.handle == x.0 && !w.minimized));
        for w in list.iter().filter(|w| !w.minimized) {
            if !self.thumbs.iter().any(|x| x.0 == w.handle) && let Some(p) = Thumb::new(&self.surface, w.handle) { self.thumbs.push((w.handle, p)) }
        }
        let sizes: Vec<_> = list.iter().map(|w| self.thumbs.iter().find(|x| x.0 == w.handle).map(|x| x.1.size()).filter(|z| z.0 > 0 && z.1 > 0)).collect();
        self.cards = sizes.iter().map(|z| z.is_none()).collect();
        let area = [MARGIN.0 * s, MARGIN.1 * s, w - 2. * MARGIN.0 * s, h - 2. * MARGIN.1 * s];
        let shapes: Vec<_> = sizes.iter().map(|z| z.map_or((w * CARD.0, h * CARD.1), |z| (z.0 as f32, z.1 as f32))).collect();
        self.tiles = arrange(&shapes, &Room { area, gap: GAP * s, caption: CAPTION * s, narrowest: 170. * s });

        let all = self.content.Children()?;
        all.RemoveAll()?;
        self.icons.clear();
        let sprite = |[x, y, w, h]: Area| -> Result<SpriteVisual> {
            let v = g.comp.CreateSpriteVisual()?;
            v.SetOffset(v3(x.round(), y.round()))?;
            v.SetSize(v2(w.round(), h.round()))?;
            all.InsertAtTop(&v)?;
            Ok(v)
        };
        if none {
            let (tw, th) = (400. * s, 40. * s);
            sprite([(w - tw) / 2., (h - th) / 2., tw, th])?.SetBrush(&g.draw(tw.round(), th.round(), |c| c.text("No open windows", Font::Text, 20. * s, [0., 0., tw, th], Align::Center, t.text))?)?;
        }
        for (i, (win, tile)) in list.iter().zip(&self.tiles).enumerate() {
            let [px, py, pw, ph] = tile.picture;
            let [x, _, tw, _] = tile.whole;
            let high = tile.whole[3] - ph;
            let d = self.icon(i) as f32;
            let title = if win.title.is_empty() { &win.app.name } else { &win.title };
            // The button gets its own room, so a long title never runs under it.
            let (edge, free) = (6. * s, tw - 2. * (BUTTON + 6.) * s);
            let place = if self.cards[i] {
                let (cw, ch) = (pw.round(), ph.round());
                sprite(tile.picture)?.SetBrush(&g.draw(cw, ch, |c| {
                    if t.fill[3] < 1. { c.fill([0., 0., cw, ch], RADIUS * s, faint(t.fill))? } else { c.stroke([s, s, cw - 2. * s, ch - 2. * s], RADIUS * s, s, t.edge)? }
                    if win.minimized && ch > d + 60. * s { c.text("Minimised", Font::Text, 12. * s, [0., (ch + d) / 2. + 2. * s, cw, 24. * s], Align::Center, t.text)? }
                    Ok(())
                })?)?;
                let d = d.min(ph * 0.7).min(pw * 0.7);
                [px + (pw - d) / 2., py + (ph - d) / 2. - if win.minimized && ph > d + 60. * s { 10. * s } else { 0. }, d, d]
            } else {
                if let (Some((_, p)), Some(z)) = (self.thumbs.iter().find(|x| x.0 == win.handle), sizes[i]) { p.place(pixels(contain((z.0 as f32, z.1 as f32), tile.picture))) }
                let long = g.text_width(title, Font::Text, TITLE * s) + d + 8. * s;
                [if long <= free { x + (tw - long) / 2. } else { x + edge }, py + ph + (high - d) / 2., d, d]
            };
            let icon = sprite(place)?;
            if let Some(b) = icons.get(&(win.app.key.clone(), d as u32)) { icon.SetBrush(b)? }
            self.icons.push(icon);
            let from = if self.cards[i] { x + (BUTTON + 6.) * s } else { place[0] + d + 8. * s };
            let wide = (x + tw - (BUTTON + 6.) * s - from).max(1.);
            let align = if self.cards[i] && g.text_width(title, Font::Text, TITLE * s) <= wide { Align::Center } else { Align::Left };
            let (wide, high) = (wide.round(), high.round());
            sprite([from, py + ph, wide, high])?.SetBrush(&g.draw(wide, high, |c| c.text(title, Font::Text, TITLE * s, [0., 0., wide, high], align, t.text))?)?;
        }
        Ok(())
    }

    fn button_at(&self, at: usize) -> Area {
        let (s, [x, y, w, h], high) = (self.monitor.scale, self.tiles[at].whole, self.tiles[at].picture[3]);
        let b = (BUTTON * s).round();
        [(x + w - b).round(), (y + high + (h - high - b) / 2.).round(), b, b]
    }
    fn on_screen(&self, [x, y, w, h]: Area) -> Area { [x + self.monitor.rect.left as f32, y + self.monitor.rect.top as f32, w, h] }
    /// Where a window's picture and title are, in screen pixels.
    pub fn place(&self, at: usize) -> Area { self.on_screen(self.tiles[at].whole) }
    pub fn button_place(&self, at: usize) -> Area { self.on_screen(self.button_at(at)) }

    /// The window at a point, and whether that is on its close button.
    pub fn at(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let (x, y, r) = (x as f32, y as f32, RING * self.monitor.scale);
        let i = self.tiles.iter().position(|t| inside([t.whole[0] - r, t.whole[1] - r, t.whole[2] + 2. * r, t.whole[3] + 2. * r], x, y))?;
        // A finger could hit the button before it is shown.
        Some((i, self.lit.get() == Some(i) && inside(self.button_at(i), x, y)))
    }

    /// Highlights a window, or its close button.
    pub fn light(&self, to: Option<(usize, bool)>, keyboard: bool) -> Result<()> {
        self.lit.set(to.map(|l| l.0));
        self.ring.SetIsVisible(to.is_some())?;
        self.button.SetIsVisible(to.is_some())?;
        self.hint.SetIsVisible(self.main && keyboard)?;
        let Some((i, close)) = to else { return Ok(()) };
        let (r, [x, y, w, h]) = ((RING * self.monitor.scale).round(), self.tiles[i].whole);
        self.ring.SetOffset(v3(x.round() - r, y.round() - r))?;
        self.ring.SetSize(v2(w.round() + 2. * r, h.round() + 2. * r))?;
        let [x, y, ..] = self.button_at(i);
        self.button.SetOffset(v3(x, y))?;
        self.button.SetBrush(&self.cross[close as usize])
    }

    pub fn show(&self, g: &Gfx, animate: bool) -> Result<()> {
        if animate { self.scene.root.SetOpacity(0.)?; fade(&g.comp, &self.root()?, 1., 140)? }
        self.surface.show(true);
        if self.main { self.surface.activate(); }
        Ok(())
    }
    /// Removes the live pictures, which can't fade.
    pub fn empty(&mut self) { self.thumbs.clear() }

    /// Describes the windows, or only those on monitor `only`.
    pub fn tell(&mut self, all: &[Said], only: Option<usize>, focus: u64) {
        let (l, t) = (self.monitor.rect.left as f32, self.monitor.rect.top as f32);
        let here = |[x, y, w, h]: Area| pixels([x - l, y - t, w, h]);
        let mut c = vec![Control::new(LIST, "Open windows", Role::ListBox, Rect::new(0, 0, self.monitor.rect.width(), self.monitor.rect.height()))];
        for x in all.iter().filter(|x| only.is_none_or(|o| x.screen == o)) {
            c.push(Control::new(x.id, x.name.clone(), Role::ListBoxOption, here(x.place)).state(State::Chosen(focus == x.id)).help("Press Delete to close it").inside(LIST));
            c.push(Control::new(x.id + 1, format!("Close {}", x.name), Role::Button, here(x.button)));
        }
        if all.is_empty() { c = vec![Control::new(LIST, "No open windows", Role::Label, Rect::new(0, 0, self.monitor.rect.width(), self.monitor.rect.height()))] }
        self.access.set("Window overview", Role::Dialog, &c, focus);
    }
}

/// Background of a card. Lighter than other fills, so text on it stays readable.
pub fn faint(c: Rgba) -> Rgba { [c[0], c[1], c[2], c[3] * 0.6] }
