//! What the companion says, in a bubble above its head.
use platform::access::{Access, Control, Role};
use platform::comp::*;
use platform::gfx::{Align, Canvas, Font, Gfx, Rgba, Scene};
use platform::window::{Kind, Surface};
use platform::{Event, Interface, Rect, Result};
use shell_core::companion::Say;
use ui::Theme;
use ui::motion::{appear, v2, v3};
use ui::paint::{lit, outline, soft};

/// Around the bubble for its shadow, and how high the point at its bottom is.
pub const EDGE: f32 = 16.;
const TIP: f32 = 9.;
const PAD: f32 = 14.;
const WIDE: (f32, f32) = (130., 270.);
const BUTTON: f32 = 30.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked { Go, Later }

pub struct Bubble {
    access: Access,
    scene: Scene,
    surface: Surface,
    on: SpriteVisual,
    say: Say,
    /// The bubble without its edge and point, and the height of the text below the title, all in pixels.
    size: (f32, f32),
    text: f32,
    scale: f32,
    hover: Option<Picked>,
}

/// The outline: round corners, and a point in the middle of the lower side, `at` from the left.
pub fn outline_of([x, y, w, h]: [f32; 4], r: f32, tip: f32, at: f32) -> String {
    let (x2, y2, a) = (x + w, y + h, at.clamp(x + r + tip, x + w - r - tip));
    format!("M{} {y} L{} {y} Q{x2} {y} {x2} {} L{x2} {} Q{x2} {y2} {} {y2} L{} {y2} L{a} {} L{} {y2} L{} {y2} Q{x} {y2} {x} {} L{x} {} Q{x} {y} {} {y}Z", x + r, x2 - r, y + r, y2 - r, x2 - r, a + tip, y2 + tip, a - tip, x + r, y2 - r, y + r, x + r)
}

impl Bubble {
    pub fn new(g: &Gfx, t: &Theme, s: f32, say: &Say) -> Result<Self> {
        let surface = Surface::new(Kind::Panel, "Companion")?;
        let access = Access::new(&surface);
        let scene = g.scene(&surface)?;
        let (small, body) = (t.size.small * s, t.size.body * s);
        let need = g.text_width(&say.title, Font::Bold, body).max(g.text_width(&say.more, Font::Text, small)) + 2.;
        let w = need.clamp(WIDE.0 * s, WIDE.1 * s).ceil();
        let text = g.para_high(&say.more, Font::Text, small, w).min(small * 4.2).ceil();
        let h = (2. * PAD + 20. + 2.) * s + text + if say.window.is_some() { (BUTTON + 10.) * s } else { 0. };
        let on = g.comp.CreateSpriteVisual()?;
        scene.root.Children()?.InsertAtTop(&on)?;
        let mut me = Self { access, scene, surface, on, say: say.clone(), size: (w + 2. * PAD * s, h.ceil()), text, scale: s, hover: None };
        me.draw(g, t)?;
        Ok(me)
    }
    pub fn whole(&self) -> (f32, f32) { let e = 2. * EDGE * self.scale; ((self.size.0 + e).ceil(), (self.size.1 + e).ceil()) }
    /// The buttons, in client pixels.
    fn buttons(&self) -> Vec<(Picked, &'static str, [f32; 4])> {
        let Some(window) = self.say.window else { return vec![] };
        let s = self.scale;
        let (x, y) = ((EDGE + PAD) * s, EDGE * s + self.size.1 - (PAD + BUTTON) * s);
        let w = self.size.0 - 2. * PAD * s;
        // It isn't always known where the agent is.
        if window == 0 { return vec![(Picked::Later, "OK", [x, y, w, BUTTON * s])] }
        let one = ((w - 8. * s) / 2.).floor();
        vec![(Picked::Go, "Go there", [x, y, one, BUTTON * s]), (Picked::Later, "Later", [x + one + 8. * s, y, one, BUTTON * s])]
    }
    pub fn paint(&self, c: &Canvas, t: &Theme) -> Result<()> {
        let (s, (w, h)) = (self.scale, self.size);
        let (e, r) = (EDGE * s, t.radius.medium * s);
        let shape = c.path(&outline_of([e, e, w, h], r, TIP * s, e + w / 2.))?;
        // A soft shadow out of a few wide lines.
        if !t.contrast { for i in (1..=12).rev() { c.at([0., 2. * s], |c| c.stroke_path(&shape, i as f32 * 1.8 * s, [0., 0., 0., if t.dark { 0.02 } else { 0.009 }]))? } }
        c.fill_path(&shape, t.solid)?;
        c.stroke_path(&shape, s, if t.contrast { t.edge } else { t.line })?;
        let x = e + PAD * s;
        let wide = w - 2. * PAD * s;
        c.text(&self.say.title, Font::Bold, t.size.body * s, [x, e + PAD * s, wide, 20. * s], Align::Left, t.text)?;
        c.paragraph(&self.say.more, Font::Text, t.size.small * s, [x, e + (PAD + 22.) * s, wide, self.text + s], t.text2)?;
        for (what, label, a) in self.buttons() {
            let (r, main) = (t.radius.small * s, what == Picked::Go);
            let over = self.hover == Some(what);
            if main { c.fill(a, r, t.accent)?; if over { outline(c, a, r, 1.5 * s, t.on_accent)? } } else { soft(c, t, a, r, t.fill, s)?; if over { lit(c, t, a, r, false, s)? } }
            let ink: Rgba = if main { t.on_accent } else { t.text };
            c.text(label, Font::Bold, t.size.small * s, a, Align::Center, ink)?;
        }
        Ok(())
    }
    fn draw(&mut self, g: &Gfx, t: &Theme) -> Result<()> {
        let (w, h) = self.whole();
        self.on.SetSize(v2(w, h))?;
        self.on.SetOffset(v3(0., 0.))?;
        self.on.SetBrush(&g.draw(w, h, |c| self.paint(c, t))?)?;
        let rect = |[x, y, w, h]: [f32; 4]| Rect::new(x as i32, y as i32, (x + w) as i32, (y + h) as i32);
        let e = EDGE * self.scale;
        let mut all = vec![Control::new(1, format!("{}. {}", self.say.title, self.say.more), Role::Label, rect([e, e, self.size.0, self.size.1]))];
        all.extend(self.buttons().into_iter().enumerate().map(|(i, (_, label, a))| Control::new(2 + i as u64, label, Role::Button, rect(a))));
        self.access.set("Companion says", Role::Window, &all, 0);
        // Clicks beside it go to what is below.
        self.surface.region(&[rect([0., 0., w, e + self.size.1 + TIP * self.scale + e / 2.])]);
        Ok(())
    }
    /// Above the head, but always on the screen.
    pub fn place(&self, [x, y]: [f32; 2], free: Rect) {
        let ((w, h), e) = (self.whole(), EDGE * self.scale);
        let left = (x - w / 2.).clamp(free.left as f32 - e / 2., (free.right as f32 - w + e / 2.).max(free.left as f32));
        let top = (y - h + e - (TIP + 2.) * self.scale).max(free.top as f32);
        self.surface.place(Rect::new(left as i32, top as i32, (left + w) as i32, (top + h) as i32));
    }
    #[cfg(test)]
    pub fn id(&self) -> platform::WinId { self.surface.id() }
    pub fn private(&self, on: bool) { self.surface.private(on); }
    pub fn show(&self, g: &Gfx, t: &Theme) -> Result<()> {
        let (w, h) = self.whole();
        self.surface.show(true);
        appear(&g.comp, &self.scene.root.cast()?, (w / 2., h - EDGE * self.scale), t)
    }
    pub fn handle(&mut self, g: &Gfx, t: &Theme, e: &Event) -> Result<Option<Picked>> {
        let me = self.surface.id();
        let at = |x: i32, y: i32| self.buttons().into_iter().find(|b| { let ([l, t, w, h], x, y) = (b.2, x as f32, y as f32); x >= l && x < l + w && y >= t && y < t + h }).map(|b| b.0);
        match *e {
            Event::Move { win, x, y } if win == me => { let to = at(x, y); if to != self.hover { self.hover = to; self.draw(g, t)? } }
            Event::Leave { win } if win == me => if self.hover.take().is_some() { self.draw(g, t)? },
            // Without a button, a click anywhere closes it.
            Event::Up { win, x, y } if win == me => return Ok(at(x, y).or(self.say.window.is_none().then_some(Picked::Later))),
            Event::Access { win, id, focus: false } if win == me && id >= 2 => return Ok(self.buttons().get(id as usize - 2).map(|b| b.0)),
            _ => {}
        }
        Ok(None)
    }
}
