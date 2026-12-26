//! The main colour of a picture.

/// Hues are counted in this many steps around the colour circle.
const STEPS: usize = 36;
/// Pixels with less colour than this look grey.
const GREY: f32 = 0.08;
/// A picture needs this much colour on average to have a main one.
const ENOUGH: f32 = 0.02;

/// Hue from 0 to 1, how much colour there is, and the brightest channel.
fn hue([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    if d <= 0. { return (0., 0., most) }
    let h = if most == r { (g - b) / d } else if most == g { 2. + (b - r) / d } else { 4. + (r - g) / d };
    ((h / 6.).rem_euclid(1.), d, most)
}
/// The strongest form of a hue.
fn pure(h: f32) -> [f32; 3] { [0., 4., 2.].map(|n| ((h * 6. + n) % 6. - 3.).abs() - 1.).map(|v: f32| v.clamp(0., 1.)) }

/// The hue that most of a picture has, as a clear colour. None if the picture is mostly grey.
/// `px` is BGRA. A small copy of the picture is enough.
pub fn main_colour(px: &[u8]) -> Option<[u8; 3]> {
    let (mut all, mut n) = ([0f32; STEPS], 0);
    for p in px.as_chunks::<4>().0 {
        n += 1;
        let (h, d, _) = hue([p[2], p[1], p[0]].map(|v| v as f32 / 255.));
        // The difference between channels is small for grey, black and white alike.
        if d >= GREY { all[(h * STEPS as f32) as usize % STEPS] += d }
    }
    if n == 0 || all.iter().sum::<f32>() / (n as f32) < ENOUGH { return None }
    // Neighbours count in part, so one colour on a border between two steps isn't split in half.
    let near = |i: usize| all[i] + 0.6 * (all[(i + 1) % STEPS] + all[(i + STEPS - 1) % STEPS]);
    let best = (0..STEPS).max_by(|a, b| near(*a).total_cmp(&near(*b)))?;
    let (left, right) = (all[(best + STEPS - 1) % STEPS] * 0.6, all[(best + 1) % STEPS] * 0.6);
    let exact = (best as f32 + 0.5 + (right - left) / near(best)) / STEPS as f32;
    // Between grey and pure, as pure colours glare.
    Some(pure(exact.rem_euclid(1.)).map(|v| ((0.18 + v * 0.66) * 255.).round() as u8))
}

/// How a colour differs from the grey that is as bright: zero for greys. Adding a part of it to a colour
/// changes the hue and hardly the brightness, so text stays as readable.
pub fn lean(c: [u8; 3]) -> [f32; 3] {
    let p = pure(hue(c.map(|v| v as f32 / 255.)).0);
    if hue(c.map(|v| v as f32 / 255.)).1 < 0.02 { return [0.; 3] }
    let grey = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    p.map(|v| v - grey)
}

/// Paper and ink for a card in the colour of a picture: a soft form of the colour, and a very dark one that is easy to read on it.
pub fn poster(c: [u8; 3]) -> [[u8; 3]; 2] {
    let p = pure(hue(c.map(|v| v as f32 / 255.)).0);
    // Pure blue is dark and pure yellow is light, so each gets as much white as it needs.
    let (paper, ink) = ((0..=20).map(|i| p.map(|v| 0.95 * (v + (1. - v) * (0.4 + i as f32 * 0.025)))).find(|c| light(*c) >= 0.52).unwrap_or([0.9; 3]), p.map(|v| 0.03 + v * 0.12));
    [paper, ink].map(|c| c.map(|v| (v * 255.).round() as u8))
}
/// WCAG relative luminance.
fn light(c: [f32; 3]) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

/// Whether two colours have about the same hue, and could be taken for each other. Greys have none.
pub fn alike(a: [f32; 3], b: [f32; 3]) -> bool {
    let ((x, p, _), (y, q, _)) = (hue(a), hue(b));
    let d = (x - y).abs();
    p > 0.1 && q > 0.1 && d.min(1. - d) < 0.09
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> { parts.iter().flat_map(|(c, n)| [c[2], c[1], c[0], 255].repeat(*n)).collect() }
    fn far(a: f32, b: f32) -> f32 { let d = (a - b).abs(); d.min(1. - d) }
    fn hue_of(c: [u8; 3]) -> f32 { hue(c.map(|v| v as f32 / 255.)).0 }

    #[test]
    fn finds_the_colour_there_is_most_of() {
        for c in [[30, 90, 200], [200, 40, 40], [40, 160, 60], [240, 170, 30], [150, 60, 190], [255, 0, 10]] {
            let found = main_colour(&picture(&[(c, 60), ([128, 128, 128], 100), ([200, 190, 40], 8)])).expect("a colour");
            assert!(far(hue_of(found), hue_of(c)) < 0.03, "{c:?} gave {found:?}");
        }
    }
    #[test]
    fn grey_pictures_have_none() {
        assert_eq!(main_colour(&picture(&[([0, 0, 0], 50), ([255, 255, 255], 50), ([120, 122, 125], 50)])), None);
        // A few coloured pixels don't make a colourful picture.
        assert_eq!(main_colour(&picture(&[([90, 90, 90], 500), ([255, 0, 0], 5)])), None);
        assert_eq!(main_colour(&[]), None);
    }
    #[test]
    fn a_card_in_any_colour_is_readable() {
        for h in 0..36 {
            let c = pure(h as f32 / 36.).map(|v| (v * 255.) as u8);
            let [paper, ink] = poster(c).map(|c| c.map(|v| v as f32 / 255.));
            // The second line is the ink at 75%.
            let soft = [0, 1, 2].map(|i| ink[i] * 0.75 + paper[i] * 0.25);
            for i in [ink, soft] { let r = (light(paper) + 0.05) / (light(i) + 0.05); assert!(r >= 4.5, "{c:?}: {r}") }
            assert!(alike(paper, c.map(|v| v as f32 / 255.)), "{c:?} became {paper:?}");
        }
    }
    #[test]
    fn knows_similar_colours() {
        assert!(alike([1., 0.7, 0.33], [0.85, 0.4, 0.2]) && alike([1., 0., 0.1], [1., 0.1, 0.]));
        assert!(!alike([1., 0.7, 0.33], [0.39, 0.83, 0.78]) && !alike([1., 0.7, 0.33], [0.5, 0.5, 0.5]));
    }
    #[test]
    fn leaning_keeps_the_brightness() {
        for c in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [200, 120, 40]] {
            let l = lean(c);
            assert!((0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]).abs() < 1e-5 && l.iter().any(|v| *v > 0.2), "{l:?}");
        }
        assert_eq!(lean([77, 77, 77]), [0.; 3]);
    }
}
