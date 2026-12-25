use crate::look::{Look, Mix, Radius, Shade, Size, TIDE, Time};
use platform::gfx::Rgba;
use platform::theme::{Rgb, System};
use shell_core::settings::{Mode, Settings, WINDOWS_ACCENT, parse_color};

/// The chosen look for the mode and the Windows settings of this moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub glass: bool,
    pub mix: Mix,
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
    pub mark: [f32; 3],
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

/// How well an accent colour must stand out from a panel.
const STAND_OUT: f32 = 4.5;
/// The same colour, made lighter or darker until it stands out.
fn fit(accent: Rgba, panel: Rgba, dark: bool) -> Rgba {
    let to = if dark { [1.; 4] } else { [0., 0., 0., 1.] };
    (0..=20).map(|i| blend(to, i as f32 * 0.04, accent)).find(|c| contrast(*c, panel) >= STAND_OUT).unwrap_or(to)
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
    pub fn new(sys: &System, set: &Settings) -> Self { Self::of(&TIDE, sys, set) }

    pub fn of(look: &Look, sys: &System, set: &Settings) -> Self {
        let dark = match set.mode { Mode::Auto => sys.dark, Mode::Light => false, Mode::Dark => true };
        let shade: &Shade = if dark { &look.dark } else { &look.light };
        let solid = rgba(shade.solid, 1.);
        let accent = match set.accent.as_deref() {
            None => rgba(shade.accent, 1.),
            Some(WINDOWS_ACCENT) => fit(rgba(sys.accent, 1.), solid, dark),
            Some(a) => fit(rgba(parse_color(a).unwrap_or(shade.accent), 1.), solid, dark),
        };
        let (white, black) = ([1.; 4], [0.04, 0.05, 0.06, 1.]);
        let on_accent = if contrast(accent, white) >= 4.5 || contrast(accent, white) > contrast(accent, black) { white } else { black };
        let (text, text2) = (rgba(shade.text, 1.), rgba(shade.text2, 1.));
        let mut t = Self {
            dark, glass: sys.transparency && !sys.energy_saver, mix: shade.mix, edge: shade.edge, shine: shade.shine, solid, card: shade.card, text, text2,
            fill: shade.fill, press: shade.press, line: shade.line, accent, on_accent, pick: [accent[0], accent[1], accent[2], shade.pick], on_pick: text,
            // The colour behind it takes some contrast away.
            on_pick2: blend(text, 0.6, text2),
            shadow: shade.shadow, tile: shade.tile.map(|c| rgba(c, 1.)), contrast: false, animate: sys.animations, radius: look.radius, size: look.size, time: look.time, mark: look.mark,
        };
        if let Some([window, ink, hi, hi_text]) = sys.contrast {
            let [w, i, h, ht] = [window, ink, hi, hi_text].map(|c| rgba(c, 1.));
            (t.glass, t.contrast, t.solid, t.card, t.edge, t.shine, t.text, t.text2) = (false, true, w, w, i, i, i, i);
            (t.fill, t.press, t.line, t.accent, t.on_accent, t.pick, t.on_pick, t.on_pick2) = (h, h, i, h, ht, h, ht, ht);
            (t.shadow, t.tile, t.dark) = ([0.; 4], [w, w], luminance(w) < 0.2);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sys(dark: bool, accent: Rgb) -> System { System { dark, accent, transparency: true, animations: true, energy_saver: false, contrast: None } }
    /// Black, white and every fully saturated colour: the worst a wallpaper can be.
    fn corners() -> impl Iterator<Item = [f32; 3]> { (0..8).map(|i| [0, 1, 2].map(|b| (i >> b & 1) as f32)) }

    #[test]
    fn text_is_readable_over_any_wallpaper() {
        for dark in [false, true] {
            let t = Theme::new(&sys(dark, [0, 120, 212]), &Settings::default());
            for back in corners() {
                let panel = t.mix.over(back);
                let (a, b) = (contrast(t.text, panel), contrast(t.text2, panel));
                assert!(a >= 4.5 && b >= 4.5, "dark={dark} back={back:?}: {a} {b}");
                // Rows that are selected, under the pointer or pressed have a colour of their own.
                for c in [t.pick, t.fill] { for ink in [t.on_pick, t.on_pick2] { let c = contrast(ink, blend(c, c[3], panel)); assert!(c >= 4.5, "dark={dark} back={back:?}: {c}") } }
                assert!(contrast(t.accent, panel) >= 3., "dark={dark} back={back:?}: the accent disappears");
            }
        }
    }
    #[test]
    fn light_stays_light_and_dark_stays_dark() {
        let of = |dark| Theme::new(&sys(dark, [0; 3]), &Settings::default());
        for back in corners() {
            assert!(luminance(of(false).mix.over(back)) > 0.55, "{back:?}");
            assert!(luminance(of(true).mix.over(back)) < 0.08, "{back:?}");
        }
    }
    #[test]
    fn any_accent_is_readable_and_stands_out() {
        for dark in [false, true] {
            for a in [[0, 120, 212], [255, 185, 0], [16, 124, 16], [255, 255, 255], [0, 0, 0], [118, 118, 118]] {
                let s = Settings { accent: Some(WINDOWS_ACCENT.into()), ..Default::default() };
                let t = Theme::new(&sys(dark, a), &s);
                assert!(contrast(t.accent, t.on_accent) >= 4.5 && contrast(t.accent, t.solid) >= STAND_OUT, "{a:?} dark={dark}");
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
