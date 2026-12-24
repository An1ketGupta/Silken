//! What the dock looks like. Magnification is a formula of the pointer position that
//! the compositor evaluates itself, so moving the pointer only sets one number.
use platform::comp::*;
use platform::gfx::{Align, Font, Gfx, Scene};
use platform::window::{Kind, Surface};
use platform::{Interface, Rect, Result, h};
use shell_core::apps::App;
use shell_core::layout::{Metrics, Rest};
use shell_core::settings::Edge;
use std::collections::HashMap;
use ui::motion::{fade, follow, ms, slide, spring, v2, v3};
use ui::{Glass, Theme};

/// How far a point at `x` moves away from the pointer. `P.p` is the pointer and
/// `P.h` runs from 0 (at rest) to 1 (magnified). Mirrors `layout::magnify`.
fn shifted(x: &str) -> String { format!("({x} + P.h * A * 0.5 * (Clamp({x} - P.p, -R, R) + R / K * Sin(K * Clamp({x} - P.p, -R, R) / R)))") }
fn scaled(x: &str) -> String { format!("(1 + P.h * A * 0.5 * (1 + Cos(K * Clamp({x} - P.p, -R, R) / R)))") }

struct Icon {
    /// Moves and scales with magnification. Its properties hold `c`, the resting centre.
    root: ContainerVisual,
    /// Holds the picture; bounces inside `root`.
    picture: SpriteVisual,
    mark: ContainerVisual,
    mark_props: CompositionPropertySet,
    pixels: u32,
    state: Option<(bool, bool)>,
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
        let glass = Glass::new(g, t, 22. * scale, scale)?;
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

    fn anchor(&self) -> platform::Vector2 { match self.edge { Edge::Bottom => v2(0.5, 1.), Edge::Left => v2(0., 0.5), Edge::Right => v2(1., 0.5) } }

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
        spring(c, &self.p, "a", origin, 60, animate)?;
        spring(c, &self.p, "b", origin + rest.length, 60, animate)?;

        for l in self.lines.drain(..) { self.body.Children()?.Remove(&l)? }
        let keys: Vec<&str> = apps.iter().flatten().map(|a| a.key.as_str()).collect();
        let gone: Vec<String> = self.icons.keys().filter(|k| !keys.contains(&k.as_str())).cloned().collect();
        for k in gone {
            let i = self.icons.remove(&k).unwrap();
            self.body.Children()?.Remove(&i.root)?;
            self.body.Children()?.Remove(&i.mark)?;
        }
        let mut missing = vec![];
        let big = (m.icon * 1.5).round();
        for (app, center) in apps.iter().zip(&rest.centers) {
            let at = origin + center;
            let Some(app) = app else {
                let l = c.CreateSpriteVisual()?;
                let long = m.icon * 0.7;
                l.SetSize(if edge == Edge::Bottom { v2(self.scale.round(), long) } else { v2(long, self.scale.round()) })?;
                l.SetAnchorPoint(v2(0.5, 0.5))?;
                l.SetBrush(&g.solid([t.text2[0], t.text2[1], t.text2[2], 0.35])?)?;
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
                let clip = c.CreateRectangleClip()?;
                let r = v2(2. * self.scale, 2. * self.scale);
                clip.SetTopLeftRadius(r)?; clip.SetTopRightRadius(r)?; clip.SetBottomLeftRadius(r)?; clip.SetBottomRightRadius(r)?;
                let me = mark.cast::<CompositionObject>()?;
                follow(c, &clip, "Right", "v.Size.X", &[("v", &me)], &[])?;
                follow(c, &clip, "Bottom", "v.Size.Y", &[("v", &me)], &[])?;
                mark.SetClip(&clip)?;
                mark.SetAnchorPoint(v2(0.5, 0.5))?;
                mark.SetOpacity(0.)?;
                let mark_props = c.CreatePropertySet()?;
                mark_props.InsertScalar(h!("w"), 5. * self.scale)?;
                self.body.Children()?.InsertAbove(&root, &self.glass.root)?;
                self.body.Children()?.InsertAbove(&mark, &self.glass.root)?;
                if animate { root.SetOpacity(0.)?; fade(c, &root.cast()?, 1., 180)? }
                self.icons.insert(app.key.clone(), Icon { root, picture, mark, mark_props, pixels: 0, state: None });
            }
            let i = &self.icons[&app.key];
            if i.pixels != big as u32 { missing.push(app.clone()) }
            if changed || fresh {
                // The root is a point on the icon's inner edge, so scaling grows it away from the screen edge.
                i.picture.SetSize(v2(m.icon, m.icon))?;
                i.picture.SetAnchorPoint(self.anchor())?;
                self.stick(g, &i.root, &shifted("I.c"), margin + m.pad + 1., Some(&i.root))?;
                let (p, own) = (self.p.cast::<CompositionObject>()?, i.root.Properties()?.cast::<CompositionObject>()?);
                let s = scaled("I.c");
                follow(c, &i.root, "Scale", &format!("Vector3({s}, {s}, 1)"), &[("P", &p), ("I", &own)], &self.numbers())?;
                self.stick(g, &i.mark, &shifted("I.c"), margin + 4. * self.scale, Some(&i.root))?;
                let w = i.mark_props.cast::<CompositionObject>()?;
                let size = if edge == Edge::Bottom { "Vector2(W.w, H4)" } else { "Vector2(H4, W.w)" };
                follow(c, &i.mark, "Size", size, &[("W", &w)], &[("H4", 4. * self.scale)])?;
            }
            spring(c, &i.root.Properties()?, "c", at, 60, animate && !fresh)?;
        }
        self.ready = true;
        Ok(missing)
    }

    pub fn set_icon(&mut self, g: &Gfx, key: &str, size: u32, px: &[u8]) -> Result<()> {
        if let Some(i) = self.icons.get_mut(key) { i.picture.SetBrush(&g.image(size, px)?)?; i.pixels = size }
        Ok(())
    }

    pub fn mark(&mut self, g: &Gfx, t: &Theme, key: &str, run: bool, active: bool) -> Result<()> {
        let s = self.scale;
        let Some(i) = self.icons.get_mut(key) else { return Ok(()) };
        if i.state == Some((run, active)) { return Ok(()) }
        if run && i.state.is_some_and(|o| !o.0) { slide(&g.comp, &i.picture.cast()?, v3(0., 0.), 200, t.animate)? }
        i.state = Some((run, active));
        let fill = g.comp.CreateSpriteVisual()?;
        fill.SetRelativeSizeAdjustment(v2(1., 1.))?;
        fill.SetBrush(&g.solid(if active { t.accent } else { t.text2 })?)?;
        i.mark.Children()?.RemoveAll()?;
        i.mark.Children()?.InsertAtTop(&fill)?;
        spring(&g.comp, &i.mark_props, "w", if active { 18. } else { 5. } * s, 50, t.animate)?;
        fade(&g.comp, &i.mark.cast()?, if run { 1. } else { 0. }, 150)
    }

    /// Sets the pointer position along the dock, or None once it has left.
    pub fn pointer(&mut self, g: &Gfx, t: &Theme, at: Option<f32>) -> Result<()> {
        if let Some(x) = at { self.p.InsertScalar(h!("p"), x)? }
        if self.magnified != at.is_some() {
            self.magnified = at.is_some();
            spring(&g.comp, &self.p, "h", if self.magnified { 1. } else { 0. }, 45, t.animate)?;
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
        self.icons.get(key).map_or(Ok(()), |i| spring(&g.comp, &i.root.Properties()?, "c", at, 50, t.animate))
    }

    pub fn bounce(&self, g: &Gfx, t: &Theme, key: &str) -> Result<()> {
        let Some(i) = self.icons.get(key).filter(|_| t.animate) else { return Ok(()) };
        let up = 14. * self.scale;
        let to = match self.edge { Edge::Bottom => v3(0., -up), Edge::Left => v3(up, 0.), Edge::Right => v3(-up, 0.) };
        let a = g.comp.CreateVector3KeyFrameAnimation()?;
        let ease = |x1, y1, x2, y2| g.comp.CreateCubicBezierEasingFunction(v2(x1, y1), v2(x2, y2));
        a.InsertKeyFrameWithEasingFunction(0.45, to, &ease(0.2, 0.6, 0.4, 1.)?)?;
        a.InsertKeyFrameWithEasingFunction(1., v3(0., 0.), &ease(0.6, 0., 0.8, 0.4)?)?;
        a.SetDuration(ms(520))?;
        a.SetIterationCount(3)?;
        i.picture.StartAnimation(h!("Offset"), &a)
    }

    pub fn icon(&self, key: &str) -> Option<CompositionBrush> { self.icons.get(key).and_then(|i| i.picture.Brush().ok()) }

    /// Shows `text` beside its icon.
    pub fn label(&self, g: &Gfx, t: &Theme, app: Option<&App>, text: &str) -> Result<()> {
        let v = self.label.cast::<Visual>()?;
        let Some(icon) = app.and_then(|a| self.icons.get(&a.key)) else { return fade(&g.comp, &v, 0., 80) };
        let s = self.scale;
        let w = (g.text_width(text, Font::Text, 13. * s) + 22. * s).min(290. * s).ceil();
        let high = 28. * s;
        self.label.SetSize(v2(w, high))?;
        self.label.SetAnchorPoint(self.anchor())?;
        self.label.SetBrush(&g.draw(w, high, |c| {
            c.fill([0., 0., w, high], 8. * s, t.solid)?;
            c.stroke([0.5, 0.5, w - 1., high - 1.], 8. * s, 1., t.fill)?;
            c.text(text, Font::Text, 13. * s, [11. * s, 0., w - 20. * s, high], Align::Left, t.text)
        })?)?;
        let away = 8. * s + self.metrics.pad + self.metrics.icon * (1. + self.metrics.amp) + 8. * s;
        self.stick(g, &self.label, &shifted("I.c"), away, Some(&icon.root))?;
        fade(&g.comp, &v, 1., 80)
    }

    /// Keyboard focus ring.
    pub fn focus(&self, g: &Gfx, t: &Theme, app: Option<&App>) -> Result<()> {
        self.label(g, t, app, app.map_or("", |a| &a.name))?;
        self.ring.SetIsVisible(false)?;
        let Some(icon) = app.and_then(|a| self.icons.get(&a.key)) else { return Ok(()) };
        let (s, d) = (self.scale, self.metrics.icon + 8. * self.scale);
        self.ring.SetSize(v2(d, d))?;
        self.ring.SetAnchorPoint(self.anchor())?;
        self.ring.SetBrush(&g.draw(d, d, |c| c.stroke([1.5 * s, 1.5 * s, d - 3. * s, d - 3. * s], 12. * s, 2. * s, t.text))?)?;
        self.stick(g, &self.ring, &shifted("I.c"), 8. * s + self.metrics.pad + 1. - 4. * s, Some(&icon.root))?;
        self.ring.SetIsVisible(true)
    }

    /// Slides the dock past the screen edge, or back.
    pub fn tuck(&self, g: &Gfx, t: &Theme, away: bool, animate: bool) -> Result<()> {
        let d = if away { self.metrics.thickness() + 34. * self.scale } else { 0. };
        let to = match self.edge { Edge::Bottom => v3(0., d), Edge::Left => v3(-d, 0.), Edge::Right => v3(d, 0.) };
        slide(&g.comp, &self.body.cast()?, to, 200, animate && t.animate)
    }
}
