//! Live previews of an app's windows, shown while the pointer rests on its icon.
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::files::Thumb;
use platform::gfx::{Align, Font, Gfx, Scene};
use platform::window::{Kind, Surface};
use platform::{Event, Interface, Rect, Result, WinId, apps};
use shell_core::apps::Handle;
use shell_core::layout::contain;
use ui::motion::{fade, v2, v3};
use ui::{Glass, Theme, menu::From};

const PAD: f32 = 8.;
const WIDE: f32 = 200.;
const HIGH: f32 = 124.;
const TITLE: f32 = 26.;
/// Room for the shadow. Less than the gap to the dock, so we never cover its icons.
pub const EDGE: f32 = 12.;

pub struct Peek {
    // Pictures must go before the window they are drawn in.
    _thumbs: Vec<Thumb>,
    access: Access,
    _scene: Scene,
    surface: Surface,
    pub windows: Vec<Handle>,
    titles: Vec<String>,
    tiles: Vec<Rect>,
    glow: SpriteVisual,
}

impl Peek {
    /// `icon` stands in for windows that have no picture, such as minimised ones.
    #[allow(clippy::too_many_arguments)]
    pub fn open(g: &Gfx, t: &Theme, s: f32, name: &str, (x, y): (i32, i32), from: From, bounds: Rect, windows: &[Handle], icon: Option<CompositionBrush>) -> Result<Self> {
        let down = !matches!(from, From::Above | From::Below);
        let (tw, th) = ((WIDE * s).round(), ((HIGH + TITLE) * s).round());
        let room = if down { bounds.height() } else { bounds.width() } as f32 * 0.9;
        let most = ((room - PAD * s) / (if down { th } else { tw } + PAD * s)) as usize;
        let windows: Vec<Handle> = windows.iter().take(most.max(1)).copied().collect();
        let n = windows.len() as f32;
        let (w, h) = if down { (tw + 2. * PAD * s, n * (th + PAD * s) + PAD * s) } else { (n * (tw + PAD * s) + PAD * s, th + 2. * PAD * s) };
        let (w, h) = (w.ceil(), h.ceil());

        let surface = Surface::new(Kind::Panel, "Window previews")?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let glass = Glass::new(g, t, 14. * s, s)?;
        glass.place(EDGE * s, EDGE * s, w, h)?;
        scene.root.Children()?.InsertAtTop(&glass.root)?;
        let glow = g.comp.CreateSpriteVisual()?;
        glow.SetIsVisible(false)?;
        glow.SetSize(v2(tw, th))?;
        glow.SetBrush(&g.draw(tw, th, |c| if t.glass { c.fill([0., 0., tw, th], 8. * s, t.fill) } else { c.stroke([s, s, tw - 2. * s, th - 2. * s], 8. * s, 2. * s, t.accent) })?)?;
        scene.root.Children()?.InsertAtTop(&glow)?;

        let (mut tiles, mut thumbs, mut titles) = (vec![], vec![], vec![]);
        for (i, win) in windows.iter().enumerate() {
            let step = i as f32 * (if down { th } else { tw } + PAD * s);
            let at = (EDGE + PAD) * s;
            let (l, top) = if down { (at, at + step) } else { (at + step, at) };
            let title = Some(apps::title(*win)).filter(|t| !t.is_empty()).unwrap_or_else(|| name.into());
            let label = g.comp.CreateSpriteVisual()?;
            label.SetOffset(v3(l, top + HIGH * s))?;
            label.SetSize(v2(tw, TITLE * s))?;
            let wide = g.text_width(&title, Font::Text, 12. * s);
            let align = if wide > tw - 16. * s { Align::Left } else { Align::Center };
            label.SetBrush(&g.draw(tw, TITLE * s, |c| c.text(&title, Font::Text, 12. * s, [8. * s, 0., tw - 16. * s, TITLE * s], align, t.text))?)?;
            scene.root.Children()?.InsertAtTop(&label)?;

            let inner = 6. * s;
            let picture = if apps::minimized(*win) { None } else { Thumb::new(&surface, *win).filter(|t| t.size().0 > 0 && t.size().1 > 0) };
            match picture {
                Some(p) => {
                    let (sw, sh) = p.size();
                    let [px, py, pw, ph] = contain((sw as f32, sh as f32), [l + inner, top + inner, tw - 2. * inner, HIGH * s - inner]);
                    p.place(Rect::new(px as i32, py as i32, (px + pw) as i32, (py + ph) as i32));
                    thumbs.push(p);
                }
                None => if let Some(b) = &icon {
                    let v = g.comp.CreateSpriteVisual()?;
                    let d = 56. * s;
                    v.SetSize(v2(d, d))?;
                    v.SetOffset(v3(l + (tw - d) / 2., top + (HIGH * s - d) / 2.))?;
                    v.SetBrush(b)?;
                    scene.root.Children()?.InsertAtTop(&v)?;
                },
            }
            tiles.push(Rect::new(l as i32, top as i32, (l + tw) as i32, (top + th) as i32));
            titles.push(title);
        }

        let (wi, hi, e) = (w as i32, h as i32, (EDGE * s) as i32);
        let (left, top) = match from { From::Below => (x - wi / 2, y), From::Above => (x - wi / 2, y - hi), From::RightOf => (x, y - hi / 2), From::LeftOf => (x - wi, y - hi / 2) };
        let left = left.clamp(bounds.left + 8, (bounds.right - wi - 8).max(bounds.left + 8));
        let top = top.clamp(bounds.top + 8, (bounds.bottom - hi - 8).max(bounds.top + 8));
        surface.place(Rect::new(left - e, top - e, left + wi + e, top + hi + e));
        if t.animate { scene.root.SetOpacity(0.)?; fade(&g.comp, &scene.root.cast()?, 1., 120)? }
        surface.show(true);
        let mut me = Self { _thumbs: thumbs, access, _scene: scene, surface, windows, titles, tiles, glow };
        me.tell(name);
        Ok(me)
    }

    pub fn id(&self) -> WinId { self.surface.id() }

    fn tell(&mut self, name: &str) {
        let c: Vec<_> = self.titles.iter().zip(&self.tiles).enumerate().map(|(i, (t, r))| Control { id: i as u64 + 1, label: t.clone(), role: Role::Button, rect: *r }).collect();
        self.access.set(&format!("{name} windows"), Role::Toolbar, &c, 0);
    }

    /// Returns the window the user chose, if any.
    pub fn handle(&mut self, e: &Event) -> Result<Option<Handle>> {
        let at = |x: i32, y: i32| self.tiles.iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
        match *e {
            Event::Move { x, y, .. } => {
                let i = at(x, y);
                self.glow.SetIsVisible(i.is_some())?;
                if let Some(r) = i.map(|i| self.tiles[i]) { self.glow.SetOffset(v3(r.left as f32, r.top as f32))? }
            }
            Event::Leave { .. } => self.glow.SetIsVisible(false)?,
            Event::Up { x, y, .. } => return Ok(at(x, y).map(|i| self.windows[i])),
            Event::Access { id, focus: false, .. } if id > 0 => return Ok(self.windows.get(id as usize - 1).copied()),
            _ => {}
        }
        Ok(None)
    }
}
