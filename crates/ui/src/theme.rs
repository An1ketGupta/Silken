use platform::gfx::Rgba;
use platform::theme::{Rgb, System};
use shell_core::settings::{Mode, Settings, parse_color};

/// Colours for one mode, taken from docs/02-design-spec.md.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub glass: bool,
    pub tint: Rgba,
    pub edge: Rgba,
    pub solid: Rgba,
    pub text: Rgba,
    pub text2: Rgba,
    pub fill: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub shadow: f32,
    pub animate: bool,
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

impl Theme {
    pub fn new(sys: &System, set: &Settings) -> Self {
        let animate = sys.animations;
        if let Some([window, text, hi, hi_text]) = sys.contrast {
            let [w, t, h, ht] = [window, text, hi, hi_text].map(|c| rgba(c, 1.));
            return Self { glass: false, tint: w, edge: t, solid: w, text: t, text2: t, fill: h, accent: h, on_accent: ht, shadow: 0., animate };
        }
        let dark = match set.mode { Mode::Auto => sys.dark, Mode::Light => false, Mode::Dark => true };
        let glass = sys.transparency && !sys.energy_saver;
        let accent = rgba(set.accent.as_deref().and_then(parse_color).unwrap_or(sys.accent), 1.);
        let (white, black) = ([1.; 4], [0.04, 0.05, 0.06, 1.]);
        let on_accent = if contrast(accent, white) >= 4.5 || contrast(accent, white) > contrast(accent, black) { white } else { black };
        if dark {
            Self { glass, tint: rgba([27, 29, 34], 0.72), edge: [1., 1., 1., 0.12], solid: rgba([32, 34, 40], 1.), text: rgba([243, 244, 246], 1.), text2: rgba([180, 185, 196], 1.), fill: [1., 1., 1., 0.12], accent, on_accent, shadow: 0.30, animate }
        } else {
            Self { glass, tint: rgba([246, 247, 249], 0.72), edge: [1., 1., 1., 0.5], solid: rgba([241, 242, 245], 1.), text: rgba([22, 24, 29], 1.), text2: rgba([75, 81, 96], 1.), fill: [0.086, 0.094, 0.114, 0.10], accent, on_accent, shadow: 0.16, animate }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sys(dark: bool, accent: Rgb) -> System { System { dark, accent, transparency: true, animations: true, energy_saver: false, contrast: None } }
    fn over(t: Rgba, back: f32) -> Rgba { let m = |v: f32| v * t[3] + back * (1. - t[3]); [m(t[0]), m(t[1]), m(t[2]), 1.] }

    #[test]
    fn main_text_is_readable_over_any_wallpaper() {
        for dark in [false, true] {
            let t = Theme::new(&sys(dark, [0, 120, 212]), &Settings::default());
            for back in [0., 1.] {
                let c = contrast(t.text, over(t.tint, back));
                assert!(c >= 4.5, "dark={dark} back={back}: {c}");
            }
        }
    }
    #[test]
    fn text_on_any_accent_is_readable() {
        for a in [[0, 120, 212], [255, 185, 0], [16, 124, 16], [255, 255, 255], [0, 0, 0], [118, 118, 118]] {
            let t = Theme::new(&sys(false, a), &Settings::default());
            assert!(contrast(t.accent, t.on_accent) >= 4., "{a:?}");
        }
    }
    #[test]
    fn settings_override_windows() {
        let s = Settings { mode: Mode::Dark, accent: Some("#FF0000".into()), ..Default::default() };
        let t = Theme::new(&sys(false, [0, 0, 0]), &s);
        assert!(t.text[0] > 0.9 && t.accent[0] == 1. && t.accent[1] == 0.);
    }
    #[test]
    fn glass_turns_off_when_windows_says_so() {
        let s = Settings::default();
        assert!(!Theme::new(&System { energy_saver: true, ..sys(true, [0; 3]) }, &s).glass);
        assert!(!Theme::new(&System { transparency: false, ..sys(true, [0; 3]) }, &s).glass);
        assert!(!Theme::new(&System { contrast: Some([[0; 3], [255; 3], [255, 255, 0], [0; 3]]), ..sys(true, [0; 3]) }, &s).glass);
    }
}
