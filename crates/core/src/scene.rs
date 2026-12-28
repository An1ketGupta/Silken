//! Wallpapers drawn from a theme's own colours, so that a theme needs no picture files.
//! Positions are on a field of 2400 by 1350, whatever the size of the picture. Colours are red, green and blue from 0 to 255.
use std::f32::consts::{PI, TAU};

/// What a wallpaper shows. The colours are the top and bottom of the sky, the sun, and then the layers from far to near.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Hills, City, Moon, Peaks, Arcs, Pines, Discs, Ribbons, Contours, Eclipse, Scope, Drive, Petals, Dunes, Forest }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picture {
    /// JPEG files for light and dark, large and small.
    Files { whole: [&'static [u8]; 2], small: [&'static [u8]; 2] },
    /// Colours for light and dark, as 0xRRGGBB.
    Drawn { kind: Kind, colours: [&'static [u32]; 2] },
    /// Black, with a ring of light in this colour. The clock of the ambient screen is inside it.
    Night(u32),
}

const W: f32 = 2400.;
const H: f32 = 1350.;
type C = [f32; 3];

fn rgb(c: u32) -> C { [16, 8, 0].map(|n| (c >> n & 255) as f32) }
fn mix(a: C, b: C, part: f32) -> C { let p = part.clamp(0., 1.); [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * p) }
fn times(a: C, k: f32) -> C { a.map(|v| v * k) }
fn far(x: f32, y: f32, (cx, cy): (f32, f32)) -> f32 { ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() }
/// Falls from 1 at zero.
fn fade(d: f32, over: f32) -> f32 { (-d.max(0.) / over).exp() }

/// Numbers that look random and are the same every time.
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 { self.0 = self.0.wrapping_add(0x9E37_79B9); shuffle(self.0) }
    fn from(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.next() }
}
fn shuffle(mut n: u32) -> f32 {
    n = (n ^ n >> 16).wrapping_mul(0x21F0_AAAD);
    n = (n ^ n >> 15).wrapping_mul(0x735A_2D97);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// The picture being drawn: its size in pixels, how much of the field one pixel is, and where the field starts.
struct Page { w: usize, h: usize, k: f32, top: f32 }
/// Heights are kept for this many places in every pixel's width, so steep edges are smooth.
const FINE: usize = 4;
type Line = Vec<f32>;

impl Page {
    /// How much of a pixel something covers whose edge is `d` inside.
    fn cover(&self, d: f32) -> f32 { (d / self.k + 0.5).clamp(0., 1.) }
    /// A line of `half` the width, `d` away.
    fn stroke(&self, d: f32, half: f32) -> f32 { self.cover(half - d.abs()) }
    fn line(&self, f: impl Fn(f32) -> f32) -> Line { (0..self.w * FINE).map(|i| f((i as f32 + 0.5) / FINE as f32 * self.k)).collect() }
    /// How much of this pixel is below a line.
    fn below(&self, l: &Line, i: usize, y: f32) -> f32 { l[i * FINE..][..FINE].iter().map(|t| self.cover(y - t)).sum::<f32>() / FINE as f32 }
    /// Runs `f` for every pixel, with its column and its place on the field.
    fn paint(&self, f: impl Fn(usize, f32, f32) -> C + Sync) -> Vec<u8> {
        let mut px = vec![255u8; self.w * self.h * 4];
        // A small picture isn't worth a thread.
        let threads = if self.w * self.h < 40_000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 6)) };
        // Rows take turns, as the lower half is more work.
        let mut shares: Vec<Vec<(usize, &mut [u8])>> = (0..threads).map(|_| vec![]).collect();
        for (j, row) in px.chunks_mut(self.w * 4).enumerate() { shares[j % threads].push((j, row)) }
        let work = |rows: Vec<(usize, &mut [u8])>| for (j, row) in rows {
            let y = self.top + (j as f32 + 0.5) * self.k;
            for (i, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let c = f(i, (i as f32 + 0.5) * self.k, y);
                // A little noise keeps soft gradients free of stripes.
                let grain = (shuffle((j * self.w + i) as u32) + shuffle((j * self.w + i) as u32 ^ 0x5555_0000) - 1.) * 1.4;
                for n in 0..3 { p[2 - n] = (c[n] + grain + 0.5).clamp(0., 255.) as u8 }
            }
        };
        std::thread::scope(|s| {
            let mine = shares.pop();
            for rows in shares { s.spawn(|| work(rows)); }
            if let Some(rows) = mine { work(rows) }
        });
        px
    }
}

fn sky(p: &[C], y: f32, power: f32) -> C { mix(p[0], p[1], (y / H).clamp(0., 1.).powf(power)) }
/// A sun or moon with light around it.
struct Disc { at: (f32, f32), r: f32, glow: f32, reach: f32 }
impl Disc {
    fn draw(&self, page: &Page, under: C, c: C, x: f32, y: f32) -> C {
        let d = far(x, y, self.at);
        mix(mix(under, c, self.glow * fade(d - self.r, self.r * self.reach / 2.)), c, page.cover(self.r - d))
    }
}

/// A calm line made of a few waves. `base` and `high` are parts of the height.
fn wavy(seed: u32, base: f32, high: f32, waves: usize, least: f32) -> impl Fn(f32) -> f32 {
    let mut r = Dice(seed * 7919);
    let parts: Vec<[f32; 3]> = (0..waves).map(|i| [TAU / W * (least + i as f32 * 0.75 + r.next() * 0.5), r.next() * TAU, high * H / (i as f32 + 1.).powf(1.25)]).collect();
    move |x| base * H - parts.iter().map(|[f, turn, a]| (x * f + turn).sin() * a).sum::<f32>()
}

/// Everything below a line, lighter along its top, with a soft shadow on what is behind it.
struct Layer { line: Line, c: C, light: f32, fall: f32, shade: f32 }
impl Layer {
    fn draw(&self, page: &Page, under: C, i: usize, y: f32) -> C {
        let d = y - self.line[i * FINE + FINE / 2];
        let under = if d < 0. { mix(under, times(under, 0.55), self.shade * 2. * (d / 26.).exp()) } else { under };
        let cover = page.below(&self.line, i, y);
        if cover == 0. { return under }
        let k = fade(d, self.fall);
        let bright = self.light * k * 0.4;
        mix(under, self.c.map(|v| v * (1. - bright) + (255. - (255. - v) * 0.82) * bright + (k - 0.5) * 14.), cover)
    }
}

/// The picture as rows of blue, green, red and an unused byte.
pub fn draw(kind: Kind, colours: &[u32], dark: bool, (w, h): (u32, u32)) -> Vec<u8> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    // The middle of the field, as large as fits the shape.
    let k = (W / w as f32).min(H / h as f32);
    let page = Page { w, h, k, top: (H - h as f32 * k) / 2. };
    let mut p: Vec<C> = colours.iter().map(|c| rgb(*c)).collect();
    // Every scene needs a sky, a sun and something in front.
    while p.len() < 4 { p.push(p.last().copied().unwrap_or([128.; 3])) }
    let (page, p) = (&page, &p[..]);
    match kind {
        Kind::Hills => hills(page, p), Kind::City => city(page, p, dark), Kind::Moon => moon(page, p), Kind::Peaks => peaks(page, p, dark), Kind::Arcs => arcs(page, p, dark),
        Kind::Pines => pines(page, p), Kind::Discs => discs(page, p, dark), Kind::Ribbons => ribbons(page, p, dark), Kind::Contours => contours(page, p), Kind::Eclipse => eclipse(page, p, dark),
        Kind::Scope => scope(page, p, dark), Kind::Drive => drive(page, p, dark), Kind::Petals => petals(page, p, dark), Kind::Dunes => dunes(page, p), Kind::Forest => forest(page, p),
    }
}

pub fn night(light: u32, size: (u32, u32)) -> Vec<u8> { draw(Kind::Eclipse, &[0, 0x050505, light], true, size) }
/// Where that ring is and its radius, on a screen `w` x `h` that the picture fills.
pub fn ring((w, h): (f32, f32)) -> [f32; 3] { let k = (w / W).max(h / H); [w / 2., h / 2. - 0.06 * H * k, 250. * k] }

fn hills(page: &Page, p: &[C]) -> Vec<u8> {
    let sun = Disc { at: (W * 0.70, H * 0.33), r: 115., glow: 0.35, reach: 3. };
    let all: Vec<Layer> = p[3..].iter().enumerate().map(|(i, c)| Layer { line: page.line(wavy(5 + i as u32 * 7, 0.56 + i as f32 * 0.105, 0.045, 4, 0.6)), c: *c, light: 0.22, fall: 330., shade: 0.16 }).collect();
    page.paint(|i, x, y| all.iter().fold(sun.draw(page, sky(p, y, 1.3), p[2], x, y), |c, l| l.draw(page, c, i, y)))
}

fn moon(page: &Page, p: &[C]) -> Vec<u8> {
    let full = Disc { at: (W * 0.5, H * 0.40), r: 270., glow: 0.30, reach: 2.2 };
    let mut r = Dice(77);
    let spots: Vec<((f32, f32), f32)> = (0..11).map(|_| { let (a, q) = (r.next() * TAU, r.next().sqrt() * 190.); ((full.at.0 + a.cos() * q, full.at.1 + a.sin() * q), r.from(16., 62.)) }).collect();
    let all: Vec<Layer> = p[3..].iter().enumerate().map(|(i, c)| Layer { line: page.line(wavy(41 + i as u32 * 3, 0.62 + i as f32 * 0.11, 0.055, 5, 0.9)), c: *c, light: 0.22, fall: 330., shade: 0.16 }).collect();
    page.paint(|i, x, y| {
        let mut c = full.draw(page, sky(p, y, 1.1), p[2], x, y);
        if far(x, y, full.at) < full.r { for (at, r) in &spots { c = mix(c, times(c, 0.93), ((r - far(x, y, *at)) / 14.).clamp(0., 1.)) } }
        all.iter().fold(c, |c, l| l.draw(page, c, i, y))
    })
}

fn city(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    let sun = Disc { at: (W * 0.64, H * 0.50), r: 150., glow: 0.4, reach: 3. };
    struct House { from: f32, to: f32, top: f32, mast: bool }
    let mut r = Dice(11);
    let rows: Vec<(Vec<House>, Vec<u16>, C)> = p[3..].iter().enumerate().map(|(i, c)| {
        let (mut x, mut all) = (-20., vec![]);
        while x < W {
            let wide = r.from(60., 170.);
            all.push(House { from: x, to: x + wide, top: H * (0.50 + i as f32 * 0.115) + r.from(-110., 110.) - if r.next() < 0.12 { 130. } else { 0. }, mast: r.next() < 0.2 });
            x += wide + if r.next() < 0.25 { r.from(0., 40.) } else { 0. };
        }
        // The last house that starts before each pixel.
        let at = (0..page.w).map(|n| all.partition_point(|h| h.from <= (n as f32 + 1.) * page.k).saturating_sub(1) as u16).collect();
        (all, at, *c)
    }).collect();
    let (lamp, bright, often) = if dark { ([255., 214., 150.], 0.75, 0.16) } else { ([255., 250., 235.], 0.5, 0.10) };
    let last = rows.len() - 1;
    page.paint(|i, x, y| {
        let mut c = sun.draw(page, sky(p, y, 1.2), p[2], x, y);
        for (n, (houses, at, wall)) in rows.iter().enumerate() {
            let me = at[i] as usize;
            // Where two houses meet, the one before still covers a part of the pixel.
            for (id, h) in houses.iter().enumerate().take(me + 1).skip(me.saturating_sub(1)) {
                let within = page.cover(x - h.from).min(page.cover(h.to - x));
                let mid = (h.from + h.to) / 2.;
                if h.mast { c = mix(c, *wall, page.stroke(x - mid, 2.) * page.cover(y - h.top + 60.)) }
                c = mix(c, *wall, within * page.cover(y - h.top));
                let (u, v) = (x - h.from - 14., y - h.top - 20.);
                if u > 0. && v > 0. && x < h.to - 14. {
                    let (column, floor) = ((u / 22.) as u32, (v / 32.) as u32);
                    if shuffle((n * 100 + id) as u32 * 65_537 + column * 257 + floor) < often {
                        let (u, v) = (u % 22., v % 32.);
                        c = mix(c, lamp, bright * page.cover(4. - (u - 6.).abs()) * page.cover(6. - (v - 8.).abs()));
                    }
                }
            }
            if n < last { c = mix(c, p[1], 0.20 * ((y - H * 0.55) / (H * 0.45)).clamp(0., 1.)) }
        }
        c
    })
}

fn peaks(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    // Northern lights: a clear lower edge that fades upwards.
    let lights: Vec<(Line, C)> = [(0.21, p[2]), (0.31, [136., 192., 208.]), (0.26, [180., 142., 173.])].into_iter().enumerate().map(|(i, (at, c))| (page.line(wavy(70 + i as u32, at, 0.05, 3, 0.5)), c)).collect();
    let mut r = Dice(8);
    // Each row is a few summits with straight slopes. What is known of a place: how high the row is there, and which side of a summit it is on, and how far from the next one.
    let all: Vec<(Layer, [Line; 2])> = p[3..].iter().enumerate().map(|(i, c)| {
        let (n, wide) = (5 + i, W / (4 + i) as f32);
        let tops: Vec<[f32; 4]> = (0..n + 1).map(|k| [(k as f32 - 0.5 + 0.5 * r.next()) * wide, (330. - i as f32 * 55.) * (0.55 + 0.45 * r.next()), 0.62 + 0.25 * r.next(), 0.62 + 0.25 * r.next()]).collect();
        let rough = [r.next() * 9., r.next() * 9., r.next() * 9.];
        let at = move |x: f32| {
            let bumps = 16. * (x / 61. + rough[0]).sin() * (x / 97. + rough[1]).sin() + 7. * ((x / 23. + rough[2]).sin() + (x / 13.7).sin()) * 0.6;
            tops.iter().map(|t| { let d = x - t[0]; (t[1] - d.abs() * if d < 0. { t[2] } else { t[3] } + bumps * (d.abs() / 90.).min(1.), d) }).fold((-9e9, 0., 0.), |a: (f32, f32, f32), b| if b.0 > a.0 { (b.0, b.1, b.0 - a.0) } else { (a.0, a.1, a.2.min(a.0 - b.0)) })
        };
        let line = page.line(|x| H * (0.74 + i as f32 * 0.09) - at(x).0.max(-60.));
        (Layer { line, c: if dark { *c } else { times(*c, 0.92) }, light: 0.18, fall: 260., shade: 0.06 }, [page.line(|x| at(x).1), page.line(|x| at(x).2)])
    }).collect();
    let strong = if dark { 0.42 } else { 0.22 };
    page.paint(|i, x, y| {
        let mut c = sky(p, y, 0.9);
        for (n, (line, ink)) in lights.iter().enumerate() {
            let d = line[i * FINE] - y;
            c = mix(c, *ink, strong * fade(d, 150.) * (1. + d.min(0.) / 40.).max(0.) * (0.6 + 0.4 * (x / 47. + 9. * (x / 390. + n as f32).sin()).sin()));
        }
        for (n, (l, side)) in all.iter().enumerate() {
            c = l.draw(page, c, i, y);
            let [top, from, gap] = [&l.line, &side[0], &side[1]].map(|l| l[i * FINE + 2]);
            let d = y - top;
            if d <= 0. { continue }
            // The side away from the light is darker. Its edge runs down from the summit in a zigzag, and it ends softly in the valley.
            let away = page.cover(from - 16. * (y / 31.).sin() - 9. * (y / 12.).sin()) * (gap / 130.).min(1.);
            c = mix(c, times(c, 0.78), away * (1. - d / 420.).clamp(0., 1.) * 0.8);
            // Snow on the summits of the two rows at the back, down to a ragged edge at about the same height everywhere.
            if n < 2 {
                let edge = H * (0.605 + n as f32 * 0.115) + 17. * (x / 19.).sin() + 11. * (x / 8.3 + 1.).sin();
                c = mix(c, [236., 239., 244.], page.cover((edge - y) / 3.) * if top < edge { 0.62 - 0.34 * away } else { 0. });
            }
        }
        c
    })
}

fn arcs(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    page.paint(|_, x, y| {
        let (back, d) = (sky(p, y, 1.), far(x, y, (W * 0.74, H * 1.02)));
        p[2..].iter().enumerate().fold(back, |c, (i, ink)| {
            let r = 960. - i as f32 * 135.;
            mix(mix(c, times(*ink, if dark { 0.86 } else { 1. }), page.cover(r - d)), back, page.cover(r - 104. - d))
        })
    })
}

fn pines(page: &Page, p: &[C]) -> Vec<u8> {
    let sun = Disc { at: (W * 0.32, H * 0.36), r: 120., glow: 0.4, reach: 3. };
    let mut r = Dice(21);
    let all: Vec<(Layer, Line)> = p[3..].iter().enumerate().map(|(i, c)| {
        let ground = wavy(91 + i as u32 * 5, 0.60 + i as f32 * 0.125, 0.04, 4, 0.7);
        let hill = page.line(&ground);
        let mut line = hill.clone();
        let (mut x, step) = (-30., page.k / FINE as f32);
        while x < W + 30. {
            let high = (75. + 38. * i as f32) * r.from(0.65, 1.35);
            let foot = ground(x) + 14.;
            // Four rows of branches, each wider than the one above.
            for q in 0..4 {
                let (q, half) = (q as f32 / 4., high * (0.10 + 0.05 * (q as f32 + 1.)));
                let (tip, end) = (foot - high * (1.12 - q * 0.8), foot - high * (0.70 - q * 0.78));
                let (from, to) = (((x - half) / step).max(0.) as usize, (((x + half) / step).max(0.) as usize).min(line.len()));
                for (n, v) in line.iter_mut().enumerate().take(to).skip(from) { *v = v.min(tip + (end - tip) * ((n as f32 + 0.5) * step - x).abs() / half) }
            }
            x += if r.next() < 0.8 { high * r.from(0.26, 0.76) } else { high * 1.6 };
        }
        (Layer { line, c: *c, light: 0.1, fall: 200., shade: 0. }, hill)
    }).collect();
    let last = all.len() - 1;
    page.paint(|i, x, y| all.iter().enumerate().fold(sun.draw(page, sky(p, y, 1.2), p[2], x, y), |c, (n, (l, hill))| {
        let c = l.draw(page, c, i, y);
        // Mist lies in the valleys between the rows.
        let d = y - hill[i * FINE];
        if n < last && d > 0. { mix(c, p[1], 0.30 * fade(150. - d, 70.)) } else { c }
    }))
}

fn discs(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    const AT: [[f32; 3]; 4] = [[0.62, 0.50, 380.], [0.80, 0.66, 250.], [0.40, 0.72, 300.], [0.24, 0.36, 170.]];
    page.paint(|_, x, y| AT.iter().zip(&p[2..]).fold(sky(p, y, 1.), |c, ([cx, cy, r], ink)| {
        let k = ((y - H * cy + r) / (2. * r)).clamp(0., 1.);
        mix(c, *ink, page.cover(r - far(x, y, (W * cx, H * cy))) * (0.80 - 0.55 * k) * if dark { 0.8 } else { 0.7 })
    }))
}

fn ribbons(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    let all: Vec<(Line, C)> = p[3..].iter().enumerate().map(|(i, c)| (page.line(wavy(123 + i as u32 * 9, 0.34 + i as f32 * 0.13, 0.11, 2, 0.45)), *c)).collect();
    page.paint(|i, x, y| all.iter().enumerate().fold(sky(p, y, 1.), |c, (n, (mid, ink))| {
        let half = 95. + 60. * (x / W * 4. + n as f32 * 1.7).sin();
        let k = (y - mid[i * FINE + 2]) / half;
        mix(c, times(*ink, 1.05 - 0.25 * k), page.cover((1. - k.abs()) * half) * (0.34 + 0.50 * ((k + 1.) / 2.).clamp(0., 1.)) * if dark { 0.85 } else { 0.60 })
    }))
}

/// The lines of a map.
fn contours(page: &Page, p: &[C]) -> Vec<u8> {
    const TOPS: [[f32; 4]; 5] = [[0.72, 0.42, 420., 1.], [0.30, 0.70, 360., 0.85], [0.50, 0.15, 300., -0.5], [0.95, 0.95, 300., 0.5], [0.05, 0.15, 340., 0.5]];
    page.paint(|_, x, y| {
        // The height here, and how steep it is each way.
        let (mut f, mut dx, mut dy) = (0.05 * (x / 210.).sin() * (y / 170.).sin(), 0.05 / 210. * (x / 210.).cos() * (y / 170.).sin(), 0.05 / 170. * (x / 210.).sin() * (y / 170.).cos());
        for [cx, cy, s, a] in TOPS {
            let (u, v) = (x - W * cx, (y - H * cy) * 1.3225);
            let g = a * (-(u * u + v * (y - H * cy)) / (2. * s * s)).exp();
            (f, dx, dy) = (f + g, dx - g * u / (s * s), dy - g * v / (s * s));
        }
        let v = f * 17.;
        let d = (v - v.round()).abs() / ((dx * dx + dy * dy).sqrt() * 17. + 1e-4);
        mix(sky(p, y, 1.), p[3], page.stroke(d, 0.9) * if v.round() as i32 % 4 == 0 { 0.55 } else { 0.28 })
    })
}

fn eclipse(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    let (at, r) = ((W * 0.5, H * 0.44), 250.);
    let (rim, middle) = if dark { ([255., 244., 224.], [0.; 3]) } else { (p[2], [255.; 3]) };
    page.paint(|_, x, y| {
        let d = far(x, y, at);
        // The light is strongest at the lower right.
        let side = 0.55 + 0.45 * ((y - at.1).atan2(x - at.0) + 0.8 - PI / 2.).cos();
        let c = mix(sky(p, y, 1.), p[2], if dark { 0.75 } else { 0.5 } * fade(d - r, 75. * side + 25.) * (0.35 + 0.65 * side));
        mix(mix(c, rim, (1. - (d - r - 2.).abs() / (2. + 5. * side)).clamp(0., 1.) * side), middle, page.cover(r - d))
    })
}

/// The screen of an old oscilloscope: a grid and three traces.
fn scope(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    let traces: Vec<(Line, Line, f32)> = [(330., 5., 0., 1.), (215., 5., 1.1, 0.5), (120., 10., 0.4, 0.32)].into_iter().map(|(high, waves, turn, strong)| {
        let f = move |x: f32| H * 0.5 - high * (-((x - W * 0.5) / (W * 0.30)).powi(2)).exp() * ((x / W - 0.5) * TAU * waves + turn).sin();
        (page.line(f), page.line(|x| 1. / (1. + (f(x + 0.5) - f(x - 0.5)).powi(2)).sqrt()), strong)
    }).collect();
    page.paint(|i, x, y| {
        let mut c = mix(sky(p, y, 1.), p[2], if dark { 0.10 } else { 0.06 } * fade(far(x, y, (W * 0.5, H * 0.5)), 450.));
        let [gx, gy] = [x - W / 2., y - H / 2.].map(|v| (v + 75.).rem_euclid(150.) - 75.);
        c = mix(c, p[2], page.stroke(gx.abs().min(gy.abs()), 0.7) * 0.13);
        for (line, slope, strong) in &traces {
            let d = (y - line[i * FINE + 2]).abs() * slope[i * FINE + 2];
            c = mix(c, p[2], (page.stroke(d, 2.1) * 0.95 + fade(d, 16.) * 0.30) * strong);
        }
        // Rows of the screen, unless they would be finer than a pixel.
        if page.k < 1.6 && y.rem_euclid(6.) < 2. { c = times(c, 0.90) }
        times(c, 1. - if dark { 0.45 } else { 0.10 } * (((x / W - 0.5) * 1.5).powi(2) + ((y / H - 0.5) * 1.4).powi(2)))
    })
}

fn drive(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    let (edge, r, at) = (H * 0.62, 290., (W * 0.5, H * 0.42));
    let grid = p[4.min(p.len() - 1)];
    let mut dice = Dice(2);
    let mut stars: Vec<[f32; 3]> = if dark { (0..150).map(|_| [dice.next() * W, dice.next().powf(1.6) * edge * 0.7, dice.from(0.8, 1.7)]).collect() } else { vec![] };
    stars.sort_by(|a, b| a[1].total_cmp(&b[1]));
    let ground = mix(p[0], [0.; 3], if dark { 0.45 } else { 0.08 });
    let ground = [0, 1, 2].map(|i| ground[i] + p[1][i] * if dark { 0.12 } else { 0.08 });
    page.paint(|_, x, y| {
        let mut c = mix(p[0], p[1], y / edge);
        let from = stars.partition_point(|s| s[1] < y - 4.);
        for s in stars[from..].iter().take_while(|s| s[1] < y + 4.) { c = mix(c, [235.; 3], page.cover(s[2] - far(x, y, (s[0], s[1])))) }
        let d = far(x, y, at);
        let down = y - at.1;
        // The lower half is cut into stripes that get thinner.
        let gap = if down > 0. { page.cover((down % 46.) - 6. - down * 0.085) } else { 1. };
        c = mix(c, p[3], 0.35 * fade(d - r, 170.));
        c = mix(c, mix(p[2], p[3], (down + r) / (2. * r)), page.cover(r - d) * gap);
        if y >= edge {
            c = ground;
            let z = (y - edge).max(0.5);
            let (gx, gz) = ((x - W / 2.) / z * 2.2, 624. / z);
            let [vx, vz] = [(gx - gx.round()).abs() * z / 2.2, (gz - gz.round()).abs() * z * z / 624.];
            let light: f32 = [vx, vz].map(|v| page.stroke(v, 1.4) * 0.9 + fade(v, 9.) * 0.25).iter().sum();
            c = mix(c, grid, light * (z / 60.).min(1.) * if dark { 0.8 } else { 0.9 });
        }
        mix(c, grid, fade((y - edge).abs(), 5.) * 0.8)
    })
}

fn petals(page: &Page, p: &[C], dark: bool) -> Vec<u8> {
    struct Petal { at: (f32, f32), turn: (f32, f32), size: f32, soft: f32, strong: f32, c: C }
    let mut r = Dice(18);
    let mut all = vec![];
    for (soft, n, size, strong) in [(34., 5, 210., 0.42), (11., 8, 105., 0.6), (0., 13, 56., 0.85)] {
        for c in &p[3..] { for _ in 0..n {
            let (at, turn, size) = ((r.next() * W, r.next() * H), r.next() * TAU, size * r.from(0.6, 1.3));
            // The middle stays calm.
            if size < 130. && (W * 0.27..W * 0.68).contains(&at.0) && r.next() < 0.55 { continue }
            all.push(Petal { at, turn: turn.sin_cos(), size, soft, strong: strong * if dark { 0.65 } else { 0.8 }, c: *c });
        } }
    }
    page.paint(|_, x, y| all.iter().fold(sky(p, y, 1.), |c, l| {
        let (dx, dy) = (x - l.at.0, y - l.at.1);
        let room = l.size + l.soft * 2.;
        if dx.abs() > room || dy.abs() > room { return c }
        let (u, v) = (dx * l.turn.1 + dy * l.turn.0, (dy * l.turn.1 - dx * l.turn.0) / 0.62);
        // Pointed where it was attached, with a small notch at the other end.
        let q = v.atan2(u).abs();
        let edge = l.size * (0.5 + 0.5 * (q / 2.).cos().max(0.).powf(0.7)) * (1. - 0.22 * (-(q / 0.16).powi(2)).exp());
        let d = (edge - (u * u + v * v).sqrt()) * 0.8;
        let cover = if l.soft > 0. { let t = (d / l.soft / 2. + 0.5).clamp(0., 1.); t * t * (3. - 2. * t) } else { page.cover(d) };
        mix(c, l.c, cover * l.strong)
    }))
}

fn dunes(page: &Page, p: &[C]) -> Vec<u8> {
    let sun = Disc { at: (W * 0.30, H * 0.34), r: 105., glow: 0.4, reach: 4. };
    let all: Vec<(Layer, Line)> = p[3..].iter().enumerate().map(|(i, c)| {
        let base = 0.60 + i as f32 * 0.115;
        let (slope, side) = (if i % 2 == 1 { 1. } else { -1. }, wavy(171 + i as u32 * 4, base, 0.02, 2, 0.5));
        // Each has a ridge, with a side in the light and one in the shade.
        let shade = page.line(|x| side(x) + (x / W * 360. - 30.) * slope + if i % 2 == 1 { 0. } else { 300. });
        (Layer { line: page.line(wavy(151 + i as u32 * 4, base, 0.07, 2, 0.45)), c: *c, light: 0.5, fall: 260., shade: 0.10 }, shade)
    }).collect();
    page.paint(|i, x, y| all.iter().fold(sun.draw(page, sky(p, y, 1.2), p[2], x, y), |c, (l, side)| {
        let c = l.draw(page, c, i, y);
        let top = l.line[i * FINE + 2];
        if y > top { mix(c, times(c, 0.84), (y - top.max(side[i * FINE])) / 60.) } else { c }
    }))
}

fn forest(page: &Page, p: &[C]) -> Vec<u8> {
    let sun = Disc { at: (W * 0.60, H * 0.30), r: 95., glow: 0.4, reach: 4. };
    let mut r = Dice(31);
    let all: Vec<(Layer, Line)> = p[3..].iter().enumerate().map(|(i, c)| {
        let n = i as f32;
        let ground = wavy(201 + i as u32 * 5, 0.52 + n * 0.135, 0.05, 4, 0.6);
        let crowns = [(21. + 9. * n, 13. + 7. * n), (13. + 5. * n, 8. + 4. * n), (47. + 13. * n, 10. + 6. * n)].map(|(w, a)| (w, a, r.next() * 6.));
        let line = page.line(|x| ground(x) - crowns.iter().map(|(w, a, turn)| (x / w + turn).sin().abs() * a).sum::<f32>());
        (Layer { line, c: *c, light: 0.25, fall: 150., shade: 0.05 }, page.line(ground))
    }).collect();
    let last = all.len() - 1;
    page.paint(|i, x, y| all.iter().enumerate().fold(sun.draw(page, sky(p, y, 1.1), p[2], x, y), |c, (n, (l, ground))| {
        let c = l.draw(page, c, i, y);
        if n < last { mix(c, p[1], 0.55 * ((y - ground[i * FINE]) / 230.).clamp(0., 1.)) } else { c }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Kind; 15] = [Kind::Hills, Kind::City, Kind::Moon, Kind::Peaks, Kind::Arcs, Kind::Pines, Kind::Discs, Kind::Ribbons, Kind::Contours, Kind::Eclipse, Kind::Scope, Kind::Drive, Kind::Petals, Kind::Dunes, Kind::Forest];
    const SOME: [u32; 7] = [0x203050, 0x806070, 0xFFEEDD, 0x7090B0, 0x506080, 0x304060, 0x182030];

    #[test]
    fn every_scene_fills_any_size_and_is_the_same_each_time() {
        for kind in ALL {
            for size in [(96, 54), (300, 200), (54, 96), (1, 1), (0, 0)] {
                let px = draw(kind, &SOME, true, size);
                assert_eq!(px.len(), (size.0.max(1) * size.1.max(1) * 4) as usize, "{kind:?}");
                assert!(px.chunks(4).all(|p| p[3] == 255));
                assert!(px == draw(kind, &SOME, true, size), "{kind:?} changes");
            }
            // Something is on it.
            let px = draw(kind, &SOME, false, (96, 54));
            let (least, most) = px.chunks(4).map(|p| p[1]).fold((255, 0), |(a, b), v| (a.min(v), b.max(v)));
            assert!(most - least > 20, "{kind:?} is empty");
        }
    }
    #[test]
    fn the_ring_is_where_it_says() {
        let (w, h) = (480, 270);
        let px = night(0xFF8800, (w, h));
        let [x, y, r] = ring((w as f32, h as f32));
        let at = |x: f32, y: f32| px[(y as usize * w as usize + x as usize) * 4 + 2];
        assert!(at(x, y) < 6 && at(x + r - 4., y) < 6 && at(x + r + 1., y) > 60 && at(x, y + r + 1.) > 60 && at(4., 4.) < 12);
    }
    #[test]
    fn too_few_colours_are_no_problem() { for kind in ALL { for n in 0..SOME.len() { draw(kind, &SOME[..n], true, (40, 24)); } } }
    #[test]
    fn a_small_picture_looks_like_the_large_one() {
        for kind in ALL {
            let (small, large) = (draw(kind, &SOME, true, (48, 27)), draw(kind, &SOME, true, (480, 270)));
            // The large one, averaged to the size of the small one.
            let apart: f32 = (0..48 * 27).map(|n| {
                let (x, y) = (n % 48 * 10, n / 48 * 10);
                let mean = (0..100).map(|m| large[((y + m / 10) * 480 + x + m % 10) * 4 + 1] as f32).sum::<f32>() / 100.;
                (mean - small[n * 4 + 1] as f32).abs()
            }).sum::<f32>() / (48. * 27.);
            assert!(apart < 9., "{kind:?}: {apart}");
        }
    }
}
