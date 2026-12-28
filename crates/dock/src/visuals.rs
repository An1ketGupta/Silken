//! What the dock looks like. Magnification is a formula of the pointer position that
//! the compositor evaluates itself, so moving the pointer only sets one number.
use platform::comp::*;
use platform::gfx::{Align, Font, Gfx, Scene};
use platform::window::{Kind, Surface};
use platform::{Interface, Rect, Result, h};
use shell_core::apps::App;
use shell_core::layout::{Metrics, Rest};
use shell_core::pixels::ROOM;
use shell_core::settings::Edge;
use std::collections::HashMap;
use ui::glass::rounded;
use ui::motion::{blink, fade, follow, ms, settle, slide, spring, v2, v3};
use ui::{Glass, Theme, paint};

/// How much larger the icon under the pointer is.
pub const GROWN: f32 = 0.5;
/// How large an icon is while it is pressed.
const PRESSED: f32 = 0.92;

/// What the mark under an icon says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark { None, Running, Active, /** A window wants to be looked at. */ Waiting }

/// How far a point at `x` moves away from the pointer. `P.p` is the pointer and
/// `P.h` runs from 0 (at rest) to 1 (magnified). Mirrors `layout::magnify`.
fn shifted(x: &str) -> String { format!("({x} + P.h * A * 0.5 * (Clamp({x} - P.p, -R, R) + R / K * Sin(K * Clamp({x} - P.p, -R, R) / R)))") }
fn scaled(x: &str) -> String { format!("(1 + P.h * A * 0.5 * (1 + Cos(K * Clamp({x} - P.p, -R, R) / R)))") }

struct Icon {
    /// Moves and scales with magnification. Its properties hold `c`, the resting centre.
    root: ContainerVisual,
    /// Holds the picture; hops inside `root`.
    picture: SpriteVisual,
    mark: ContainerVisual,
    mark_props: CompositionPropertySet,
    pixels: u32,
    state: Option<Mark>,
}

pub struct Visuals {
    surface: Surface,
    _scene: Scene,
    /// Everything that slides away when the dock hides.
    body: ContainerVisual,
    glass: Glass,
    icons: HashMap<String, Icon>,
    lines: Vec<SpriteVisual>,
    p: CompositionPropertySet,
    label: SpriteVisual,
    ring: SpriteVisual,
    scale: f32,
    metrics: Metrics,
    edge: Edge,
    magnified: bool,
    ready: bool,
}

impl Visuals {
    pub fn new(g: &Gfx, t: &Theme, scale: f32) -> Result<Self> {
        let surface = Surface::new(Kind::Picture, "Dock picture")?;
        let scene = g.scene(&surface)?;
        let body = g.comp.CreateContainerVisual()?;
        scene.root.Children()?.InsertAtTop(&body)?;
        let glass = Glass::new(g, t, t.radius.large * scale, scale)?;
        body.Children()?.InsertAtBottom(&glass.root)?;
        let p = g.comp.CreatePropertySet()?;
        for (n, v) in [(h!("p"), 0.), (h!("h"), 0.), (h!("a"), 0.), (h!("b"), 0.)] { p.InsertScalar(n, v)? }
        let (label, ring) = (g.comp.CreateSpriteVisual()?, g.comp.CreateSpriteVisual()?);
        label.SetOpacity(0.)?;
        ring.SetIsVisible(false)?;
        body.Children()?.InsertAtTop(&ring)?;
        body.Children()?.InsertAtTop(&label)?;
        Ok(Self { surface, _scene: scene, body, glass, icons: HashMap::new(), lines: vec![], p, label, ring, scale, metrics: Metrics::new(48., 0.5, scale), edge: Edge::Bottom, magnified: false, ready: false })
    }

    pub fn place(&self, r: Rect) {
        self.surface.place(r);
        // Formulas can't read relative sizes, so `body` gets a real one.
        let _ = self.body.SetSize(v2(r.width() as f32, r.height() as f32));
    }
    pub fn show(&self, on: bool) { self.surface.show(on) }

    fn numbers(&self) -> [(&'static str, f32); 3] { [("A", self.metrics.amp), ("R", self.metrics.radius), ("K", std::f32::consts::PI)] }

    /// Turns (along, distance from the screen edge) into a position formula.
    fn at(&self) -> &'static str {
        match self.edge { Edge::Bottom => "Vector3(ALONG, H.Size.Y - D, 0)", Edge::Left => "Vector3(D, ALONG, 0)", Edge::Right => "Vector3(H.Size.X - D, ALONG, 0)" }
    }
    fn stick(&self, g: &Gfx, v: &impl Interface, along: &str, from_edge: f32, owner: Option<&ContainerVisual>) -> Result<()> {
        let (p, root) = (self.p.cast::<CompositionObject>()?, self.frame()?);
        let mut objects = vec![("P", &p), ("H", &root)];
        let own;
        if let Some(o) = owner { own = o.Properties()?.cast::<CompositionObject>()?; objects.push(("I", &own)) }
        let mut n = self.numbers().to_vec();
        n.push(("D", from_edge));
        follow(&g.comp, v, "Offset", &self.at().replace("ALONG", along), &objects, &n)
    }
    /// The window's size as something formulas can read.
    fn frame(&self) -> Result<CompositionObject> { self.body.cast() }

    fn anchor(&self) -> platform::Vector2 { self.anchor_in(0.) }
    /// The middle of the side towards the screen edge, `inset` inside a picture. As a share of its size.
    fn anchor_in(&self, inset: f32) -> platform::Vector2 { match self.edge { Edge::Bottom => v2(0.5, 1. - inset), Edge::Left => v2(inset, 0.5), Edge::Right => v2(1. - inset, 0.5) } }
    /// Icons are drawn at their largest size, then scaled down. Their shadow needs some room.
    pub fn picture_size(m: &Metrics) -> u32 { (m.icon * (1. + GROWN) * ROOM).round() as u32 }

    /// Puts every icon in its place, and returns the apps whose pictures are missing.
    #[allow(clippy::too_many_arguments)]
    pub fn arrange(&mut self, g: &Gfx, t: &Theme, m: &Metrics, edge: Edge, origin: f32, rest: &Rest, apps: &[Option<App>], animate: bool) -> Result<Vec<App>> {
        let c = &g.comp;
        let animate = animate && self.ready;
        let changed = !self.ready || *m != self.metrics || edge != self.edge;
        (self.metrics, self.edge) = (*m, edge);
        let margin = 8. * self.scale;
        let full = m.thickness() + margin;
        if changed {
            let (p, body) = (self.p.cast::<CompositionObject>()?, self.frame()?);
            let (a, b) = (shifted("P.a"), shifted("P.b"));
            let (offset, size) = match edge {
                Edge::Bottom => (format!("Vector3({a}, H.Size.Y - D, 0)"), format!("Vector2({b} - {a}, T)")),
                Edge::Left => (format!("Vector3(D - T, {a}, 0)"), format!("Vector2(T, {b} - {a})")),
                Edge::Right => (format!("Vector3(H.Size.X - D, {a}, 0)"), format!("Vector2(T, {b} - {a})")),
            };
            let mut n = self.numbers().to_vec();
            n.extend([("D", full), ("T", m.thickness())]);
            let o = [("P", &p), ("H", &body)];
            follow(c, &self.glass.root, "Offset", &offset, &o, &n)?;
            follow(c, &self.glass.root, "Size", &size, &o, &n)?;
        }
        spring(c, &self.p, "a", origin, t.springs.place, animate)?;
        spring(c, &self.p, "b", origin + rest.length, t.springs.place, animate)?;

        for l in self.lines.drain(..) { self.body.Children()?.Remove(&l)? }
        let keys: Vec<&str> = apps.iter().flatten().map(|a| a.key.as_str()).collect();
        let gone: Vec<String> = self.icons.keys().filter(|k| !keys.contains(&k.as_str())).cloned().collect();
        for k in gone {
            let i = self.icons.remove(&k).unwrap();
            self.body.Children()?.Remove(&i.root)?;
            self.body.Children()?.Remove(&i.mark)?;
        }
        let mut missing = vec![];
        let big = Self::picture_size(m);
        for (app, center) in apps.iter().zip(&rest.centers) {
            let at = origin + center;
            let Some(app) = app else {
                let l = c.CreateSpriteVisual()?;
                let long = m.icon * 0.66;
                l.SetSize(if edge == Edge::Bottom { v2(self.scale.round(), long) } else { v2(long, self.scale.round()) })?;
                l.SetAnchorPoint(v2(0.5, 0.5))?;
                l.SetBrush(&g.solid([t.text2[0], t.text2[1], t.text2[2], if t.contrast { 1. } else { 0.3 }])?)?;
                l.Properties()?.InsertScalar(h!("c"), at)?;
                self.stick(g, &l, &shifted("I.c"), margin + m.thickness() / 2., Some(&l.cast()?))?;
                self.body.Children()?.InsertAbove(&l, &self.glass.root)?;
                self.lines.push(l);
                continue;
            };
            let fresh = !self.icons.contains_key(&app.key);
            if fresh {
                let root = c.CreateContainerVisual()?;
                let picture = c.CreateSpriteVisual()?;
                root.Children()?.InsertAtTop(&picture)?;
                root.Properties()?.InsertScalar(h!("c"), at)?;
                let mark = c.CreateContainerVisual()?;
                mark.SetClip(&rounded(c, &mark.cast()?, t.mark[1] / 2. * self.scale)?)?;
                mark.SetAnchorPoint(v2(0.5, 0.5))?;
                mark.SetOpacity(0.)?;
                let mark_props = c.CreatePropertySet()?;
                mark_props.InsertScalar(h!("w"), t.mark[2] * self.scale)?;
                self.body.Children()?.InsertAbove(&root, &self.glass.root)?;
                self.body.Children()?.InsertAbove(&mark, &self.glass.root)?;
                if animate { root.SetOpacity(0.)?; fade(c, &root.cast()?, 1., 180)? }
                self.icons.insert(app.key.clone(), Icon { root, picture, mark, mark_props, pixels: 0, state: None });
            }
            let i = &self.icons[&app.key];
            if i.pixels != big { missing.push(app.clone()) }
            if changed || fresh {
                // The root is a point on the icon's inner edge, so scaling grows it away from the screen edge.
                i.picture.SetSize(v2(m.icon * ROOM, m.icon * ROOM))?;
                i.picture.SetAnchorPoint(self.anchor_in((1. - 1. / ROOM) / 2.))?;
                self.stick(g, &i.root, &shifted("I.c"), margin + m.pad + 1., Some(&i.root))?;
                let (p, own) = (self.p.cast::<CompositionObject>()?, i.root.Properties()?.cast::<CompositionObject>()?);
                let s = scaled("I.c");
                follow(c, &i.root, "Scale", &format!("Vector3({s}, {s}, 1)"), &[("P", &p), ("I", &own)], &self.numbers())?;
                self.stick(g, &i.mark, &shifted("I.c"), margin + 4. * self.scale, Some(&i.root))?;
                let w = i.mark_props.cast::<CompositionObject>()?;
                let size = if edge == Edge::Bottom { "Vector2(W.w, H4)" } else { "Vector2(H4, W.w)" };
                follow(c, &i.mark, "Size", size, &[("W", &w)], &[("H4", t.mark[1] * self.scale)])?;
            }
            spring(c, &i.root.Properties()?, "c", at, t.springs.place, animate && !fresh)?;
        }
        self.ready = true;
        Ok(missing)
    }

    pub fn set_icon(&mut self, g: &Gfx, key: &str, size: u32, px: &[u8]) -> Result<()> {
        if let Some(i) = self.icons.get_mut(key) { i.picture.SetBrush(&g.image(size, px)?)?; i.pixels = size }
        Ok(())
    }

    pub fn mark(&mut self, g: &Gfx, t: &Theme, key: &str, mark: Mark) -> Result<()> {
        let s = self.scale;
        let Some(i) = self.icons.get_mut(key) else { return Ok(()) };
        if i.state == Some(mark) { return Ok(()) }
        // It has started, or was looked at, so it stops hopping.
        if matches!(i.state, Some(Mark::None | Mark::Waiting)) && t.animate {
            slide(&g.comp, &i.picture.cast()?, v3(0., 0.), t.time.travel, true)?;
            settle(&g.comp, &i.picture.cast()?, 1., t.springs.release)?;
        }
        i.state = Some(mark);
        // Width tells them apart as well as colour does.
        let (colour, wide) = match mark { Mark::Active => (t.accent, t.mark[0]), Mark::Waiting => (t.alert, t.mark[3]), _ => (t.text2, t.mark[2]) };
        let fill = g.comp.CreateSpriteVisual()?;
        fill.SetRelativeSizeAdjustment(v2(1., 1.))?;
        fill.SetBrush(&g.solid(colour)?)?;
        i.mark.Children()?.RemoveAll()?;
        i.mark.Children()?.InsertAtTop(&fill)?;
        // Flashes a few times and then stays, as an endless one would make Windows draw all the time.
        if mark == Mark::Waiting && t.animate { blink(&g.comp, &fill.cast()?, true)? }
        spring(&g.comp, &i.mark_props, "w", wide * s, t.springs.mark, t.animate)?;
        fade(&g.comp, &i.mark.cast()?, if mark == Mark::None { 0. } else { 1. }, 150)
    }

    /// Sets the pointer position along the dock, or None once it has left.
    pub fn pointer(&mut self, g: &Gfx, t: &Theme, at: Option<f32>) -> Result<()> {
        if let Some(x) = at { self.p.InsertScalar(h!("p"), x)? }
        if self.magnified != at.is_some() {
            self.magnified = at.is_some();
            spring(&g.comp, &self.p, "h", if self.magnified { 1. } else { 0. }, t.springs.follow, t.animate)?;
        }
        Ok(())
    }

    pub fn drag(&self, key: &str, at: f32) -> Result<()> {
        let Some(i) = self.icons.get(key) else { return Ok(()) };
        self.body.Children()?.Remove(&i.root)?;
        self.body.Children()?.InsertAtTop(&i.root)?;
        let p = i.root.Properties()?;
        p.StopAnimation(h!("c"))?;
        p.InsertScalar(h!("c"), at)
    }

    /// Eases an icon's resting place to `at`.
    pub fn nudge(&self, g: &Gfx, t: &Theme, key: &str, at: f32) -> Result<()> {
        self.icons.get(key).map_or(Ok(()), |i| spring(&g.comp, &i.root.Properties()?, "c", at, t.springs.place, t.animate))
    }

    /// An icon gives way a little while it is pressed.
    pub fn press(&self, g: &Gfx, t: &Theme, key: &str, down: bool) -> Result<()> {
        let Some(i) = self.icons.get(key).filter(|_| t.animate) else { return Ok(()) };
        let half = self.metrics.icon * ROOM / 2.;
        i.picture.SetCenterPoint(v3(half, half))?;
        // It springs back when let go.
        if !down { return settle(&g.comp, &i.picture.cast()?, PRESSED, t.springs.release) }
        let a = g.comp.CreateVector3KeyFrameAnimation()?;
        a.InsertKeyFrame(1., platform::Vector3 { X: PRESSED, Y: PRESSED, Z: 1. })?;
        a.SetDuration(ms(t.time.quick))?;
        i.picture.StartAnimation(h!("Scale"), &a)
    }

    /// An icon crouches, jumps, stretches on the way and lands softly. `times` must be small: nothing may hop for good.
    pub fn hop(&self, g: &Gfx, t: &Theme, key: &str, times: i32) -> Result<()> {
        let Some(i) = self.icons.get(key).filter(|_| t.animate) else { return Ok(()) };
        let up = |part: f32| { let d = 15. * self.scale * part; match self.edge { Edge::Bottom => v3(0., -d), Edge::Left => v3(d, 0.), Edge::Right => v3(-d, 0.) } };
        // Along the dock, and away from the screen edge.
        let shape = |along: f32, away: f32| if self.edge == Edge::Bottom { platform::Vector3 { X: along, Y: away, Z: 1. } } else { platform::Vector3 { X: away, Y: along, Z: 1. } };
        let (d, foot) = (self.metrics.icon * ROOM, self.anchor_in((1. - 1. / ROOM) / 2.));
        i.picture.SetCenterPoint(v3(d * foot.X, d * foot.Y))?;
        let ease = |x1, y1, x2, y2| g.comp.CreateCubicBezierEasingFunction(v2(x1, y1), v2(x2, y2));
        let (rise, fall, soft) = (ease(0.2, 0.6, 0.4, 1.)?, ease(0.6, 0., 0.8, 0.4)?, ease(0.4, 0., 0.6, 1.)?);
        let (at, scale) = (g.comp.CreateVector3KeyFrameAnimation()?, g.comp.CreateVector3KeyFrameAnimation()?);
        for (when, to, how) in [(0., 0., &soft), (0.12, 0., &soft), (0.4, 1., &rise), (0.68, 0., &fall), (0.82, 0.16, &rise), (0.94, 0., &fall), (1., 0., &soft)] { at.InsertKeyFrameWithEasingFunction(when, up(to), how)? }
        for (when, along, away) in [(0., 1., 1.), (0.12, 1.07, 0.9), (0.28, 0.95, 1.06), (0.45, 1., 1.), (0.68, 1., 1.), (0.75, 1.07, 0.91), (0.88, 0.99, 1.02), (1., 1., 1.)] { scale.InsertKeyFrameWithEasingFunction(when, shape(along, away), &soft)? }
        for (a, name) in [(at, h!("Offset")), (scale, h!("Scale"))] {
            a.SetDuration(ms(640))?;
            a.SetIterationCount(times)?;
            i.picture.StartAnimation(name, &a)?;
        }
        Ok(())
    }

    pub fn icon(&self, key: &str) -> Option<CompositionBrush> { self.icons.get(key).and_then(|i| i.picture.Brush().ok()) }

    /// Shows `text` beside its icon.
    pub fn label(&self, g: &Gfx, t: &Theme, app: Option<&App>, text: &str) -> Result<()> {
        let v = self.label.cast::<Visual>()?;
        let Some(icon) = app.and_then(|a| self.icons.get(&a.key)) else { return fade(&g.comp, &v, 0., t.time.quick) };
        let s = self.scale;
        let px = t.size.body * s;
        let w = (g.text_width(text, Font::Bold, px) + 22. * s).min(290. * s).ceil();
        let high = 28. * s;
        self.label.SetSize(v2(w, high))?;
        self.label.SetAnchorPoint(self.anchor())?;
        self.label.SetBrush(&g.draw(w, high, |c| {
            c.fill([0., 0., w, high], t.radius.small * s, t.solid)?;
            paint::outline(c, [0., 0., w, high], t.radius.small * s, 1., t.line)?;
            c.text(text, Font::Bold, px, [11. * s, 0., w - 20. * s, high], Align::Left, t.text)
        })?)?;
        let away = 8. * s + self.metrics.pad + self.metrics.icon * (1. + self.metrics.amp) + 8. * s;
        self.stick(g, &self.label, &shifted("I.c"), away, Some(&icon.root))?;
        fade(&g.comp, &v, 1., t.time.quick)
    }

    /// Keyboard focus ring.
    pub fn focus(&self, g: &Gfx, t: &Theme, app: Option<&App>) -> Result<()> {
        self.label(g, t, app, app.map_or("", |a| &a.name))?;
        self.ring.SetIsVisible(false)?;
        let Some(icon) = app.and_then(|a| self.icons.get(&a.key)) else { return Ok(()) };
        let (s, d) = (self.scale, self.metrics.icon + 8. * self.scale);
        self.ring.SetSize(v2(d, d))?;
        self.ring.SetAnchorPoint(self.anchor())?;
        self.ring.SetBrush(&g.draw(d, d, |c| paint::ring(c, t, [0., 0., d, d], t.radius.medium * s, s))?)?;
        self.stick(g, &self.ring, &shifted("I.c"), 8. * s + self.metrics.pad + 1. - 4. * s, Some(&icon.root))?;
        self.ring.SetIsVisible(true)
    }

    /// Slides the dock past the screen edge, or to `up` pixels from its usual place.
    pub fn tuck(&self, g: &Gfx, t: &Theme, away: bool, up: i32, time: u32, animate: bool) -> Result<()> {
        let d = if away { self.metrics.thickness() + 34. * self.scale } else { -up as f32 };
        let to = match self.edge { Edge::Bottom => v3(0., d), Edge::Left => v3(-d, 0.), Edge::Right => v3(d, 0.) };
        slide(&g.comp, &self.body.cast()?, to, time, animate && t.animate)
    }
}
