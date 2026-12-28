//! How the companions look. Each is filled up to the battery's level, in the colour of the theme.
//! They are drawn on a page of their own: about 200 wide, with the feet at 200.
use crate::Theme;
use crate::theme::blend;
use platform::Result;
use platform::gfx::{Align, Canvas, Font, Rgba};
use shell_core::companion::Mood;
use shell_core::settings::Friend;

pub const FRIENDS: [(Friend, &str); 4] = [(Friend::Drop, "Drop"), (Friend::Cat, "Cat"), (Friend::Ghost, "Ghost"), (Friend::Robot, "Robot")];
/// The part of the page that is needed with everything around them: left, top, width and height.
pub const PAGE: [f32; 4] = [-64., -52., 328., 268.];
/// Where the feet are on it.
pub const FEET: f32 = 200.;
/// What of a companion takes clicks.
pub const SOLID: [f32; 4] = [28., 20., 144., 180.];
/// How far the pupils go.
pub const GAZE: [f32; 2] = [6.5, 8.];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints { light: Rgba, main: Rgba, deep: Rgba, ink: Rgba, warm: Rgba }
const WHITE: Rgba = [1.; 4];
const BLACK: Rgba = [0., 0., 0., 1.];
const BLUSH: Rgba = [1., 0.45, 0.42, 0.5];
fn part(c: Rgba, a: f32) -> Rgba { [c[0], c[1], c[2], c[3] * a] }
impl Paints {
    /// The accent colour, neither so dark nor so light that the face gets lost on it.
    pub fn of(t: &Theme) -> Self { Self::from(t.accent, t.alert) }
    pub fn from(accent: Rgba, warm: Rgba) -> Self {
        let bright = |c: Rgba| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let main = (0..=20).map(|i| i as f32 * 0.04).find_map(|k| [WHITE, BLACK].into_iter().map(|to| blend(to, k, accent)).find(|c| (0.42..=0.74).contains(&bright(*c)))).unwrap_or(accent);
        Self { light: blend(WHITE, 0.58, main), main, deep: blend(BLACK, 0.45, main), ink: blend(BLACK, 0.86, main), warm }
    }
}

struct Build { shape: &'static str, /** The height of the eyes, and where they are. */ eyes: f32, at: [f32; 2], mouth: f32, top: f32, sides: [f32; 2], /** Where headphones go over the head. */ head: f32 }
const fn build(who: Friend) -> Build {
    match who {
        Friend::Drop => Build { shape: "M100 10 C108 44 172 78 172 132 C172 174 140 198 100 198 C60 198 28 174 28 132 C28 78 92 44 100 10Z", eyes: 124., at: [74., 126.], mouth: 152., top: 10., sides: [30., 170.], head: 52. },
        Friend::Cat => Build { shape: "M36 74 C32 48 36 26 45 21 C54 19 70 34 80 47 C92 43 108 43 120 47 C130 34 146 19 155 21 C164 26 168 48 164 74 C176 92 180 116 177 142 C173 180 142 198 100 198 C58 198 27 180 23 142 C20 116 24 92 36 74Z", eyes: 112., at: [70., 130.], mouth: 140., top: 21., sides: [24., 176.], head: 46. },
        Friend::Ghost => Build { shape: "M100 14 C148 14 170 50 170 98 L170 184 C162 200 150 200 142 188 C134 178 126 178 121 188 C113 202 87 202 79 188 C74 178 66 178 58 188 C50 200 38 200 30 184 L30 98 C30 50 52 14 100 14Z", eyes: 90., at: [74., 126.], mouth: 120., top: 14., sides: [31., 169.], head: 24. },
        Friend::Robot => Build { shape: "M64 58 L136 58 C158 58 170 70 170 92 L170 164 C170 186 158 198 136 198 L64 198 C42 198 30 186 30 164 L30 92 C30 70 42 58 64 58Z", eyes: 110., at: [76., 124.], mouth: 136., top: 58., sides: [31., 169.], head: 52. },
    }
}

/// Puts the page with its corner at the corner of the area, `k` pixels to a unit.
pub fn page(c: &Canvas, k: f32, f: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> { c.turned(0., k, [0., 0.], |c| c.at([-PAGE[0], -PAGE[1]], f)) }
/// Its size in pixels.
pub fn size(k: f32) -> [f32; 2] { [(PAGE[2] * k).ceil(), (PAGE[3] * k).ceil()] }

fn stroke(c: &Canvas, s: &str, wide: f32, ink: Rgba) -> Result<()> { c.stroke_path(&c.path(s)?, wide, ink) }
fn oval(c: &Canvas, [x, y]: [f32; 2], [rx, ry]: [f32; 2], ink: Rgba) -> Result<()> { c.fill([x - rx, y - ry, 2. * rx, 2. * ry], 1000., ink) }

/// Its shadow on the ground.
pub fn shadow(c: &Canvas) -> Result<()> { oval(c, [100., 203.], [56., 6.], [0., 0., 0., 0.22]) }
/// Everything but the eyes. `level` is how full it is, from 0 to 1.
pub fn body(c: &Canvas, who: Friend, p: &Paints, mood: Mood, level: f32) -> Result<()> {
    let b = build(who);
    let shape = c.path(b.shape)?;
    if who == Friend::Cat { stroke(c, "M158 182 C196 190 214 162 200 138 C196 130 188 132 189 140", 15., p.deep)? }
    if who != Friend::Ghost { for x in [78., 122.] { oval(c, [x, 197.], [16., 7.], p.deep)? } }
    if who == Friend::Robot {
        stroke(c, "M100 58 L100 36", 6., p.deep)?;
        oval(c, [100., 28.], [10., 10.], if mood == Mood::Calls { p.warm } else { p.main })?;
        for x in [20., 164.] { c.fill([x, 104., 16., 34.], 7., p.deep)? }
    }
    // What is empty lets a little of the desktop through.
    c.fill_path(&shape, part(blend(p.deep, 0.35, p.light), 0.62))?;
    let top = 198. - (198. - b.top) * level.clamp(0.06, 1.);
    let wave = |shut: &str| format!("M-10 {top} C10 {} 24 {} 45 {top} C66 {} 80 {} 100 {top} C120 {} 134 {} 155 {top} C176 {} 190 {} 210 {top}{shut}", top - 9., top - 9., top + 9., top + 9., top - 9., top - 9., top + 9., top + 9.);
    c.inside(&shape, |c| {
        c.fade_path(&c.path(&wave(" L210 210 L-10 210Z"))?, (b.top, 200.), &[p.light, p.main, p.main, p.deep])?;
        if level < 0.97 { stroke(c, &wave(""), 3., part(WHITE, 0.6))? }
        Ok(())
    })?;
    if who == Friend::Cat { for s in ["M45 58 C43 44 45 36 49 33 C55 35 62 42 67 49Z", "M155 58 C157 44 155 36 151 33 C145 35 138 42 133 49Z"] { c.fill_path(&c.path(s)?, part(BLUSH, 0.8))? } }
    c.stroke_path(&shape, 3., part(WHITE, 0.5))?;
    stroke(c, match who { Friend::Drop => "M52 104 C56 88 66 74 79 63", Friend::Cat => "M38 128 C36 112 40 98 46 90", Friend::Ghost => "M46 92 C46 66 58 46 74 36", Friend::Robot => "M44 98 C44 82 50 72 64 71" }, 7., part(WHITE, 0.75))?;
    if who == Friend::Robot { c.fill([50., 84., 100., 68.], 18., p.ink)? }
    let (y, ink) = (b.mouth, if who == Friend::Robot { p.light } else { p.ink });
    if who != Friend::Robot { for x in [b.at[0] - 23., b.at[1] + 23.] { oval(c, [x, b.eyes + 25.], [9., 5.5], BLUSH)? } }
    if who == Friend::Cat {
        c.fill_path(&c.path(&format!("M94 {} L106 {} L100 {}Z", y - 12., y - 12., y - 5.))?, p.ink)?;
        for s in ["M44 128 L18 122", "M44 137 L18 139", "M156 128 L182 122", "M156 137 L182 139"] { stroke(c, s, 2.5, part(p.ink, 0.55))? }
    }
    match mood {
        Mood::Calls | Mood::Cheers => {
            let open = c.path(&format!("M86 {y} L114 {y} C113 {} 108 {} 100 {} C92 {} 87 {} 86 {y}Z", y + 13., y + 19., y + 19., y + 19., y + 13.))?;
            c.fill_path(&open, if who == Friend::Robot { p.light } else { p.ink })?;
            c.inside(&open, |c| oval(c, [100., y + 18.], [8., 7.], [1., 0.54, 0.48, 1.]))
        }
        Mood::Sleeps => oval(c, [100., y + 5.], [5., 4.], ink),
        Mood::Focuses | Mood::Dry => stroke(c, &format!("M91 {} L109 {}", y + 5., y + 5.), 5., ink),
        _ if who == Friend::Cat => stroke(c, &format!("M86 {y} C88 {} 98 {} 100 {y} C102 {} 112 {} 114 {y}", y + 9., y + 9., y + 9., y + 9.), 4.5, ink),
        _ => stroke(c, &format!("M88 {y} C92 {} 108 {} 112 {y}", y + 10., y + 10.), 5., ink),
    }
}

/// The white of the eyes, or the whole eyes while they are closed.
pub fn eyes(c: &Canvas, who: Friend, p: &Paints, mood: Mood) -> Result<()> {
    let b = build(who);
    let ink = if who == Friend::Robot { p.light } else { p.ink };
    for x in b.at {
        let y = b.eyes;
        match mood {
            Mood::Sleeps => stroke(c, &format!("M{} {} C{} {} {} {} {} {}", x - 13., y + 3., x - 7., y + 11., x + 7., y + 11., x + 13., y + 3.), 5.5, ink)?,
            Mood::Listens | Mood::Cheers => stroke(c, &format!("M{} {} C{} {} {} {} {} {}", x - 13., y + 6., x - 7., y - 8., x + 7., y - 8., x + 13., y + 6.), 6., ink)?,
            _ => oval(c, [x, y], [16., match mood { Mood::Calls => 20.5, Mood::Dry => 12., _ => 18. }], WHITE)?,
        }
    }
    Ok(())
}
/// What moves in them. The lids of tired eyes are here, as they lie over it.
pub fn pupils(c: &Canvas, who: Friend, p: &Paints, mood: Mood, [gx, gy]: [f32; 2]) -> Result<()> {
    if !mood.sees() { return Ok(()) }
    let b = build(who);
    for x in b.at {
        let (x, y, r) = (x + gx * GAZE[0], b.eyes + gy * GAZE[1], if mood == Mood::Calls { 8.5 } else { 9.5 });
        oval(c, [x, y], if mood == Mood::Dry { [r, r * 0.8] } else { [r, r] }, p.ink)?;
        oval(c, [x + 3., y - 3.5], [3., 3.], WHITE)?;
    }
    Ok(())
}
/// The middle between the eyes.
pub fn between(who: Friend) -> [f32; 2] { [100., build(who).eyes] }

/// Where the arm begins, and to which side it is: -1 is left. The cat has its tail on the other side.
pub fn shoulder(who: Friend) -> ([f32; 2], f32) { let [left, right] = build(who).sides; if who == Friend::Cat { ([left + 3., 140.], -1.) } else { ([right - 3., 140.], 1.) } }
/// The arm it waves with when somebody waits.
pub fn arm(c: &Canvas, who: Friend, p: &Paints, mood: Mood) -> Result<()> {
    if mood != Mood::Calls { return Ok(()) }
    let ([from, y], way) = shoulder(who);
    stroke(c, &format!("M{from} {y} C{} {} {} {} {} {}", from + 21. * way, y - 6., from + 31. * way, y - 24., from + 33. * way, y - 44.), 13., p.deep)
}

/// What it has with it. `note` is the minutes that are left or how full the battery is.
pub fn extra(c: &Canvas, who: Friend, p: &Paints, mood: Mood, note: &str) -> Result<()> {
    let b = build(who);
    let [left, right] = b.sides;
    let dark = blend(BLACK, 0.75, p.deep);
    match mood {
        Mood::Watches => Ok(()),
        Mood::Types => {
            c.fill([22., 180., 156., 32.], 8., dark)?;
            c.stroke([23., 181., 154., 30.], 7., 2., part(WHITE, 0.35))?;
            for i in 0..7 { c.fill([32. + i as f32 * 20., 188., 16., 15.], 3.5, if i == 2 || i == 5 { p.light } else { part(WHITE, 0.28) })? }
            Ok(())
        }
        Mood::Listens => {
            let y = b.eyes;
            stroke(c, &format!("M{} {} C{} {} {} {} {} {}", left, y, left - 2., b.head - 26., right + 2., b.head - 26., right, y), 10., dark)?;
            for x in [left - 13., right - 11.] { c.fill([x, y - 16., 24., 44.], 12., p.warm)? }
            for (x, y, px, note) in [(198., 6., 42., "\u{266B}"), (-44., 34., 32., "\u{266A}")] { c.text(note, Font::Text, px, [x, y - 20., 50., 60.], Align::Center, part(WHITE, 0.9))? }
            Ok(())
        }
        Mood::Focuses => {
            c.fill([180., 110., 72., 72.], 36., dark)?;
            c.ring([180., 110., 72., 72.], 7., 1., part(WHITE, 0.22))?;
            c.ring([180., 110., 72., 72.], 7., 0.7, p.warm)?;
            c.text(note, Font::Bold, if note.len() > 2 { 19. } else { 24. }, [180., 110., 72., 71.], Align::Center, WHITE)
        }
        Mood::Calls => {
            c.fill([204., 2., 48., 48.], 24., p.warm)?;
            c.text("!", Font::Title, 34., [204., 1., 48., 47.], Align::Center, p.ink)
        }
        Mood::Dry => c.text(note, Font::Bold, 30., [164., 22., 90., 44.], Align::Center, p.warm),
        Mood::Cheers => {
            for (i, (x, y)) in [(4., 20.), (-22., 72.), (38., -18.), (176., -12.), (212., 40.), (226., 92.), (148., -36.), (84., -40.), (-36., 120.)].into_iter().enumerate() {
                c.at([x, y], |c| c.turned(i as f32 * 37., 1., [6., 6.], |c| c.fill([0., 0., 13., 13.], 3., [p.warm, WHITE, p.light, p.main][i % 4])))?
            }
            Ok(())
        }
        Mood::Sleeps => { for (x, y, px) in [(170., 40., 28.), (194., 12., 38.), (222., -22., 50.)] { c.text("z", Font::Title, px, [x, y - 12., 40., 60.], Align::Center, part(WHITE, 0.9))? } Ok(()) }
    }
}

/// All of it at once, for Settings and for looking at.
pub fn whole(c: &Canvas, who: Friend, p: &Paints, mood: Mood, level: f32, gaze: [f32; 2], note: &str) -> Result<()> {
    oval(c, [100., 203.], [56., 7.], [0., 0., 0., 0.3])?;
    body(c, who, p, mood, level)?;
    eyes(c, who, p, mood)?;
    pupils(c, who, p, mood, gaze)?;
    arm(c, who, p, mood)?;
    extra(c, who, p, mood, note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes::LOOKS;
    use shell_core::companion::MOODS;

    #[test]
    fn a_face_stands_out_in_every_theme() {
        for l in &LOOKS { for s in [&l.light, &l.dark] {
            let c = |c: [u8; 3]| { let [r, g, b] = c.map(|v| v as f32 / 255.); [r, g, b, 1.] };
            let p = Paints::from(c(s.accent), c(s.alert));
            assert!(crate::theme::contrast(p.main, p.ink) > 3.5, "{}: the mouth", l.id);
            assert!(crate::theme::contrast(p.ink, WHITE) > 10., "{}: the pupils", l.id);
        } }
    }
    /// All of them in every mood, and each in the colours of every theme: cargo test -p ui pictures -- --ignored
    #[test]
    #[ignore = "makes pictures to look at"]
    fn pictures_of_companions() {
        let _s = platform::window::start().unwrap().expect("another copy is running");
        let g = platform::gfx::Gfx::new().unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let c3 = |c: [u8; 3]| { let [r, g, b] = c.map(|v| v as f32 / 255.); [r, g, b, 1.] };
        let save = |name: &str, (w, h): (u32, u32), f: &dyn Fn(&Canvas) -> Result<()>| std::fs::write(dir.join(name), platform::picture::jpeg(&g.pixels(w, h, f).unwrap(), (w, h)).unwrap()).unwrap();
        let k = 0.72;
        let [w, h] = size(k);
        save("companion-moods.jpg", ((w * 8.) as u32, (h + 30.) as u32 * 4), &|c| {
            c.fill([0., 0., w * 8., (h + 30.) * 4.], 0., [0.06, 0.11, 0.15, 1.])?;
            for (j, (who, _)) in FRIENDS.iter().enumerate() {
                let l = &LOOKS[[0, 6, 1, 4][j]];
                let p = Paints::from(c3(l.dark.accent), c3(l.dark.alert));
                for (i, m) in MOODS.iter().enumerate() {
                    c.at([i as f32 * w, j as f32 * (h + 30.) + 15.], |c| page(c, k, |c| whole(c, *who, &p, *m, if *m == Mood::Dry { 0.1 } else { 0.79 }, [0.8, -0.5], if *m == Mood::Dry { "10%" } else { "12" })))?;
                }
            }
            Ok(())
        });
        let k = 0.5;
        let [w, h] = size(k);
        for dark in [true, false] {
            save(if dark { "companion-themes-dark.jpg" } else { "companion-themes-light.jpg" }, (w as u32 * 8, (h as u32 + 26) * 8), &|c| {
                for (n, l) in LOOKS.iter().enumerate() {
                    let s = if dark { &l.dark } else { &l.light };
                    let (x, y) = ((n % 2) as f32 * 4. * w, (n / 2) as f32 * (h + 26.));
                    c.fill([x, y, 4. * w, h + 26.], 0., c3(s.solid))?;
                    c.text(l.name, Font::Bold, 14., [x + 12., y + 4., 200., 22.], Align::Left, c3(s.text))?;
                    for (i, (who, _)) in FRIENDS.iter().enumerate() { c.at([x + i as f32 * w, y + 22.], |c| page(c, k, |c| whole(c, *who, &Paints::from(c3(s.accent), c3(s.alert)), Mood::Watches, 0.79, [-0.6, 0.2], "")))? }
                }
                Ok(())
            });
        }
    }
}
