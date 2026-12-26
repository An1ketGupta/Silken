use crate::look::{Look, Mix, Radius, Shade, Size, Springs, TIDE, Time};
use platform::gfx::Rgba;
use platform::theme::{Rgb, System};
use shell_core::pixels::Dress;
use shell_core::settings::{Mode, Settings, WALL_ACCENT, WINDOWS_ACCENT, parse_color};
use shell_core::tint::{alike, lean};

/// The chosen look for the mode and the Windows settings of this moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub glass: bool,
    pub mix: Mix,
    pub veil: Mix,
    pub edge: Rgba,
    pub shine: Rgba,
    pub solid: Rgba,
    pub card: Rgba,
    pub text: Rgba,
    pub text2: Rgba,
    pub fill: Rgba,
    pub press: Rgba,
    pub line: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    /// The mark of an app that wants attention.
    pub alert: Rgba,
    /// A selected row and the text on it.
    pub pick: Rgba,
    pub on_pick: Rgba,
    pub on_pick2: Rgba,
    pub shadow: Rgba,
    pub tile: [Rgba; 2],
    /// Windows is set to high contrast. Areas are then outlined rather than filled, as fills are solid colours.
    pub contrast: bool,
    pub animate: bool,
    pub radius: Radius,
    pub size: Size,
    pub time: Time,
    pub springs: Springs,
    pub mark: [f32; 4],
}

fn rgba([r, g, b]: Rgb, a: f32) -> Rgba { [r as f32 / 255., g as f32 / 255., b as f32 / 255., a] }

/// WCAG relative luminance.
fn luminance(c: Rgba) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// `part` of `a` over `b`.
pub fn blend(a: Rgba, part: f32, b: Rgba) -> Rgba { let m = |i: usize| a[i] * part + b[i] * (1. - part); [m(0), m(1), m(2), 1.] }

/// How much of the wallpaper's hue light and dark panels take.
const TINT: [f32; 2] = [0.045, 0.05];
/// How well an accent colour must stand out from a panel.
const STAND_OUT: f32 = 4.5;
/// The same on glass, over the worst wallpaper there can be.
const STAND_OUT_ON_GLASS: f32 = 3.;
/// Black, white and every fully saturated colour: the worst a wallpaper can be.
fn corners() -> impl Iterator<Item = [f32; 3]> { (0..8).map(|i| [0, 1, 2].map(|b| (i >> b & 1) as f32)) }
/// The same colour, made lighter or darker until it stands out.
fn fit(accent: Rgba, panel: Rgba, mixes: [&Mix; 2], card: Rgba, dark: bool) -> Rgba {
    let glass: Vec<Rgba> = corners().flat_map(|c| mixes.map(|m| m.over(c))).chain([card]).collect();
    let to = if dark { [1.; 4] } else { [0., 0., 0., 1.] };
    (0..=20).map(|i| blend(to, i as f32 * 0.04, accent)).find(|c| contrast(*c, panel) >= STAND_OUT && glass.iter().all(|g| contrast(*c, *g) >= STAND_OUT_ON_GLASS)).unwrap_or(to)
}

// Weights of red, green and blue in a grey, as graphics hardware and CSS filters use them.
const GREY: [f32; 3] = [0.2126, 0.7152, 0.0722];
impl Mix {
    /// For [`platform::gfx::Gfx::backdrop`]: a row for each of red, green, blue, alpha and what is added.
    pub fn matrix(&self) -> [f32; 20] {
        let mut m = [0.; 20];
        for from in 0..3 { for to in 0..3 { m[from * 4 + to] = self.keep * (GREY[from] * (1. - self.strength) + if from == to { self.strength } else { 0. }) } }
        m[15] = 1.;
        m[16..19].copy_from_slice(&self.base);
        m
    }
    /// What a panel looks like over one colour.
    pub fn over(&self, back: [f32; 3]) -> Rgba {
        let m = self.matrix();
        let at = |to: usize| (m[16 + to] + (0..3).map(|from| back[from] * m[from * 4 + to]).sum::<f32>()).clamp(0., 1.);
        [at(0), at(1), at(2), 1.]
    }
    /// The nearest thing without the effect: one colour over the plain backdrop.
    pub fn tint(&self) -> Rgba { let a = 1. - self.keep; [self.base[0] / a, self.base[1] / a, self.base[2] / a, a].map(|v| v.min(1.)) }
}

impl Theme {
    /// What goes around app icons, with or without the shared tile.
    pub fn dress(&self, tiles: bool) -> Dress {
        let c = |v: Rgba| [0, 1, 2].map(|i| (v[i] * 255.).round() as u8);
        Dress { tile: (tiles && !self.contrast).then(|| self.tile.map(c)), shadow: if self.contrast { 0. } else { 0.3 } }
    }
    pub fn new(sys: &System, set: &Settings) -> Self { Self::of(&TIDE, sys, set) }
    /// The dark look on solid black, whatever the mode is. High contrast keeps its own colours.
    pub fn black(sys: &System, set: &Settings) -> Self {
        let t = Self::new(sys, &Settings { mode: Mode::Dark, ..set.clone() });
        if t.contrast { return Self { glass: false, ..t } }
        Self { glass: false, solid: [0., 0., 0., 1.], edge: [0.; 4], shine: [0.; 4], ..t }
    }

    pub fn of(look: &Look, sys: &System, set: &Settings) -> Self {
        let dark = match set.mode { Mode::Auto => sys.dark, Mode::Light => false, Mode::Dark => true };
        let shade: &Shade = if dark { &look.dark } else { &look.light };
        // A panel takes a little of the wallpaper's hue, and stays as bright.
        let wall = sys.wall.filter(|_| set.accent.as_deref() == Some(WALL_ACCENT));
        let hue = wall.map_or([0.; 3], lean).map(|v| v * if dark { TINT[1] } else { TINT[0] });
        let warm = |c: Rgba| [c[0] + hue[0], c[1] + hue[1], c[2] + hue[2], c[3]].map(|v| v.clamp(0., 1.));
        let (solid, card) = (warm(rgba(shade.solid, 1.)), warm(shade.card));
        let [mix, veil] = [shade.mix, shade.veil].map(|m| Mix { base: [0, 1, 2].map(|i| m.base[i] + hue[i]), ..m });
        let accent = match set.accent.as_deref() {
            None => rgba(shade.accent, 1.),
            Some(WINDOWS_ACCENT) => fit(rgba(sys.accent, 1.), solid, [&mix, &veil], card, dark),
            Some(WALL_ACCENT) => wall.map_or(rgba(shade.accent, 1.), |w| fit(rgba(w, 1.), solid, [&mix, &veil], card, dark)),
            Some(a) => fit(rgba(parse_color(a).unwrap_or(shade.accent), 1.), solid, [&mix, &veil], card, dark),
        };
        let (white, black) = ([1.; 4], [0.04, 0.05, 0.06, 1.]);
        let on_accent = if contrast(accent, white) >= 4.5 || contrast(accent, white) > contrast(accent, black) { white } else { black };
        let (text, text2) = (rgba(shade.text, 1.), rgba(shade.text2, 1.));
        // Next to an orange accent, orange would say nothing.
        let alert = rgba(shade.alert, 1.);
        let alert = if alike([alert[0], alert[1], alert[2]], [accent[0], accent[1], accent[2]]) { text } else { alert };
        let mut t = Self {
            dark, glass: sys.transparency && !sys.energy_saver, mix, veil, edge: shade.edge, shine: shade.shine, solid, card, text, text2,
            fill: shade.fill, press: shade.press, line: shade.line, accent, on_accent, alert, pick: [accent[0], accent[1], accent[2], shade.pick], on_pick: text,
            // The colour behind it takes some contrast away.
            on_pick2: blend(text, 0.6, text2),
            shadow: shade.shadow, tile: shade.tile.map(|c| warm(rgba(c, 1.))), contrast: false, animate: sys.animations, radius: look.radius, size: look.size, time: look.time, springs: look.springs, mark: look.mark,
        };
        if let Some([window, ink, hi, hi_text]) = sys.contrast {
            let [w, i, h, ht] = [window, ink, hi, hi_text].map(|c| rgba(c, 1.));
            (t.glass, t.contrast, t.solid, t.card, t.edge, t.shine, t.text, t.text2) = (false, true, w, w, i, i, i, i);
            (t.fill, t.press, t.line, t.accent, t.on_accent, t.pick, t.on_pick, t.on_pick2) = (h, h, i, h, ht, h, ht, ht);
            t.alert = h;
            (t.shadow, t.tile, t.dark) = ([0.; 4], [w, w], luminance(w) < 0.2);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sys(dark: bool, accent: Rgb) -> System { System { dark, accent, transparency: true, animations: true, energy_saver: false, contrast: None, wall: None } }
    /// The theme's own look, and with the main colour of all kinds of wallpapers.
    fn looks(dark: bool) -> Vec<Theme> {
        let of = |wall| Theme::new(&System { wall, ..sys(dark, [0, 120, 212]) }, &Settings { accent: wall.map(|_| WALL_ACCENT.into()), ..Default::default() });
        let hues = [[214, 46, 46], [214, 130, 46], [214, 214, 46], [46, 214, 46], [46, 214, 214], [46, 46, 214], [214, 46, 214], [214, 46, 130]];
        std::iter::once(None).chain(hues.map(Some)).map(of).collect()
    }

    #[test]
    fn text_is_readable_over_any_wallpaper() {
        for (dark, t) in [false, true].into_iter().flat_map(|d| looks(d).into_iter().map(move |t| (d, t))) {
            for (back, panel) in corners().flat_map(|b| [(b, t.mix.over(b)), (b, t.veil.over(b)), (b, t.card)]) {
                let (a, b) = (contrast(t.text, panel), contrast(t.text2, panel));
                assert!(a >= 4.5 && b >= 4.5, "dark={dark} back={back:?}: {a} {b}");
                // Rows that are selected, under the pointer or pressed have a colour of their own.
                for c in [t.pick, t.fill] { for ink in [t.on_pick, t.on_pick2] { let c = contrast(ink, blend(c, c[3], panel)); assert!(c >= 4.5, "dark={dark} back={back:?}: {c}") } }
                assert!(contrast(t.accent, panel) >= 3., "dark={dark} back={back:?}: the accent disappears");
                assert!(contrast(t.alert, panel) >= 3., "dark={dark} back={back:?}: the alert disappears");
            }
        }
    }
    #[test]
    fn everything_is_readable_on_black() {
        for accent in [None, Some(WINDOWS_ACCENT), Some("#7C3AED"), Some("#64748B")] {
            for dark in [false, true] {
                let t = Theme::black(&sys(dark, [0, 120, 212]), &Settings { mode: Mode::Light, accent: accent.map(Into::into), ..Default::default() });
                assert!(!t.glass && t.solid == [0., 0., 0., 1.]);
                for c in [t.solid, t.card] { for ink in [t.text, t.text2, t.accent] { assert!(contrast(ink, c) >= 4.5, "{accent:?}: {ink:?} on {c:?}") } }
                assert!(contrast(t.accent, t.on_accent) >= 4.5 && contrast(t.alert, t.solid) >= 4.5);
            }
        }
        let high = Theme::black(&System { contrast: Some([[255; 3], [0; 3], [55, 0, 110], [255; 3]]), ..sys(false, [0; 3]) }, &Settings::default());
        assert_eq!((high.solid, high.text), ([1.; 4], [0., 0., 0., 1.]));
    }
    #[test]
    fn light_stays_light_and_dark_stays_dark() {
        for back in corners() {
            for t in looks(false) { assert!(luminance(t.mix.over(back)) > 0.55, "{back:?}") }
            for t in looks(true) { assert!(luminance(t.mix.over(back)) < 0.08, "{back:?}") }
        }
    }
    #[test]
    fn the_wallpaper_colours_the_panels_only_when_asked() {
        for dark in [false, true] {
            let sys = System { wall: Some([214, 46, 46]), ..sys(dark, [0; 3]) };
            let of = |accent: Option<&str>| Theme::new(&sys, &Settings { accent: accent.map(Into::into), ..Default::default() });
            let (own, red) = (of(None), of(Some(WALL_ACCENT)));
            assert!(red.mix.base[0] > own.mix.base[0] && red.solid[2] < own.solid[2] && red.accent[0] > red.accent[2]);
            assert_eq!(of(Some(WINDOWS_ACCENT)).mix, own.mix);
            // A grey wallpaper has nothing to give.
            let grey = Theme::new(&System { wall: None, ..sys.clone() }, &Settings { accent: Some(WALL_ACCENT.into()), ..Default::default() });
            assert_eq!(grey, own);
        }
    }
    #[test]
    fn any_accent_is_readable_and_stands_out() {
        for dark in [false, true] {
            for a in [[0, 120, 212], [255, 185, 0], [16, 124, 16], [255, 255, 255], [0, 0, 0], [118, 118, 118]] {
                let s = Settings { accent: Some(WINDOWS_ACCENT.into()), ..Default::default() };
                let t = Theme::new(&sys(dark, a), &s);
                assert!(contrast(t.accent, t.on_accent) >= 4.5 && contrast(t.accent, t.solid) >= STAND_OUT, "{a:?} dark={dark}");
                for back in corners() { assert!(contrast(t.accent, t.mix.over(back)) >= STAND_OUT_ON_GLASS, "{a:?} dark={dark} back={back:?}") }
            }
        }
    }
    #[test]
    fn an_app_that_wants_attention_never_looks_like_the_active_one() {
        for dark in [false, true] {
            for a in [None, Some("#EA580C"), Some("#DC2626"), Some("#2563EB")] {
                let t = Theme::new(&sys(dark, [0; 3]), &Settings { accent: a.map(Into::into), ..Default::default() });
                assert!(!alike([t.alert[0], t.alert[1], t.alert[2]], [t.accent[0], t.accent[1], t.accent[2]]), "{a:?} dark={dark}");
            }
        }
    }
    #[test]
    fn settings_override_windows() {
        let s = Settings { mode: Mode::Dark, accent: Some("#FF0000".into()), ..Default::default() };
        let t = Theme::new(&sys(false, [0, 0, 0]), &s);
        assert!(t.dark && t.text[0] > 0.9 && t.accent[0] > 0.9 && t.accent[1] < 0.5);
        assert_eq!(Theme::new(&sys(false, [0, 0, 0]), &Settings::default()).accent, rgba(TIDE.light.accent, 1.));
    }
    #[test]
    fn glass_turns_off_when_windows_says_so() {
        let s = Settings::default();
        assert!(!Theme::new(&System { energy_saver: true, ..sys(true, [0; 3]) }, &s).glass);
        assert!(!Theme::new(&System { transparency: false, ..sys(true, [0; 3]) }, &s).glass);
        let t = Theme::new(&System { contrast: Some([[0; 3], [255; 3], [255, 255, 0], [0; 3]]), ..sys(false, [0; 3]) }, &s);
        assert!(!t.glass && t.contrast && t.dark && contrast(t.on_pick, t.pick) > 4.5);
    }
    #[test]
    fn a_matrix_without_strength_or_base_changes_nothing() {
        let m = Mix { base: [0.; 3], keep: 1., strength: 1. };
        assert_eq!(m.over([0.25, 0.5, 0.75]), [0.25, 0.5, 0.75, 1.]);
    }
}
