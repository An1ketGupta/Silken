//! Work on small pictures, as plain numbers. Colours are premultiplied, in the order blue, green, red, alpha.

/// Blurs one channel of a square picture, three averages in a row being close to a true blur.
pub fn soften(a: &mut Vec<f32>, side: usize, by: f32) {
    let r = (by / 3.).round().max(1.) as usize;
    let mut b = vec![0.; a.len()];
    // Each pass also swaps rows with columns, so an even number of passes brings them back.
    for _ in 0..6 {
        for row in 0..side {
            let line = &a[row * side..][..side];
            let mut sum: f32 = line[..r.min(side)].iter().sum();
            for i in 0..side {
                if i + r < side { sum += line[i + r] }
                if i > r { sum -= line[i - r - 1] }
                b[i * side + row] = sum / (2 * r + 1) as f32;
            }
        }
        std::mem::swap(a, &mut b);
    }
}

/// How far a point is outside a rounded square that starts `m` from the edge of a picture, and how much its nearest edge faces up.
pub fn outside(x: f32, y: f32, side: f32, m: f32, r: f32) -> (f32, f32) {
    let half = side / 2. - m;
    let (px, py) = (x - side / 2., y - side / 2.);
    let (qx, qy) = (px.abs() - half + r, py.abs() - half + r);
    let (ox, oy) = (qx.max(0.), qy.max(0.));
    let long = ox.hypot(oy);
    let up = if long > 0. { oy / long } else if qy > qx { 1. } else { 0. };
    (long + qx.max(qy).min(0.) - r, if py < 0. { up } else { 0. })
}
/// How much of a pixel is covered, by its distance outside a shape.
pub fn cover(d: f32) -> f32 { (0.5 - d).clamp(0., 1.) }

/// Averages the part of a picture that starts at `(x, y)` and is `step` large.
fn average(px: &[u8], side: usize, x: f32, y: f32, step: f32) -> [f32; 4] {
    // Below one pixel this becomes a smooth mix of neighbours.
    let (step, x, y) = if step < 1. { (1., x + step / 2. - 0.5, y + step / 2. - 0.5) } else { (step, x, y) };
    let (mut sum, mut all) = ([0.; 4], 0.);
    let span = |a: f32| a.floor() as i32..=(a + step - 0.001).floor() as i32;
    for j in span(y) {
        let h = ((j + 1) as f32).min(y + step) - (j as f32).max(y);
        for i in span(x) {
            let part = h * (((i + 1) as f32).min(x + step) - (i as f32).max(x));
            all += part;
            if i < 0 || j < 0 || i >= side as i32 || j >= side as i32 { continue }
            let at = (j as usize * side + i as usize) * 4;
            for (s, p) in sum.iter_mut().zip(&px[at..at + 4]) { *s += *p as f32 / 255. * part }
        }
    }
    sum.map(|s| s / all)
}

/// How much a pixel counts at this distance (Catmull-Rom). It goes below zero on the way, which keeps edges sharp.
fn sharp(d: f32) -> f32 {
    let d = d.abs();
    if d < 1. { (1.5 * d - 2.5) * d * d + 1. } else if d < 2. { ((2.5 - 0.5 * d) * d - 4.) * d + 2. } else { 0. }
}
/// Which of `from` pixels in a row make up each of `to` new ones, and how much of each, for the part that starts at `start` and is `long`.
fn shares(from: u32, start: f32, long: f32, to: u32) -> Vec<(usize, Vec<f32>)> {
    let step = long / to as f32;
    let wide = step.max(1.);
    (0..to).map(|i| {
        let mid = start + (i as f32 + 0.5) * step - 0.5;
        // Past the edge, the last pixel goes on.
        let at = |n: f32| n.clamp(0., from as f32 - 1.) as usize;
        let (first, last) = ((mid - 2. * wide).ceil(), (mid + 2. * wide).floor());
        let mut all = vec![0.; at(last) - at(first) + 1];
        for n in first as i32..=last as i32 { all[at(n as f32) - at(first)] += sharp((n as f32 - mid) / wide) }
        let sum: f32 = all.iter().sum();
        all.iter_mut().for_each(|v| *v /= sum);
        (at(first), all)
    }).collect()
}
/// The part `[left, top, width, height]` of a picture of `w` x `h` pixels, in another size and as sharp as it can be.
pub fn resize(px: &[u8], (w, h): (u32, u32), [x, y, pw, ph]: [f32; 4], (nw, nh): (u32, u32)) -> Vec<u8> {
    let (across, down) = (shares(w, x, pw, nw), shares(h, y, ph, nh));
    let px = px.as_chunks::<4>().0;
    let mix = |sum: [f32; 4], p: [f32; 4], by: f32| [0, 1, 2, 3].map(|k| sum[k] + p[k] * by);
    let mut rows = Vec::with_capacity((nw * h) as usize);
    for row in px.chunks_exact(w as usize) {
        for (from, all) in &across { rows.push(row[*from..].iter().zip(all).fold([0.; 4], |sum, (p, by)| mix(sum, p.map(f32::from), *by))) }
    }
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for (from, all) in &down {
        for i in 0..nw as usize {
            let [b, g, r, a] = all.iter().enumerate().fold([0.; 4], |sum, (n, by)| mix(sum, rows[(from + n) * nw as usize + i], *by));
            // Colours are never stronger than their alpha.
            let a = a.round().clamp(0., 255.);
            out.extend([b, g, r, a].map(|v| v.round().clamp(0., a) as u8));
        }
    }
    out
}
/// The largest part in the middle of a picture that has the shape of `to`.
pub fn middle((w, h): (u32, u32), to: (f32, f32)) -> [f32; 4] {
    let (w, h) = (w as f32, h as f32);
    let k = (w / to.0).min(h / to.1);
    let (pw, ph) = (to.0 * k, to.1 * k);
    [(w - pw) / 2., (h - ph) / 2., pw, ph]
}

/// What goes around an app's own icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress { /** The same tile behind every icon: red, green, blue at its top and bottom. */ pub tile: Option<[[u8; 3]; 2]>, pub shadow: f32 }

/// The picture is this much larger than the icon, which leaves room for its shadow.
pub const ROOM: f32 = 1.16;
/// Corner of the tile, as a share of its size.
const CORNER: f32 = 0.25;

/// The part that isn't empty: left, top, width and height, and how much of that is filled.
fn content(px: &[u8], side: usize) -> Option<([usize; 4], f32)> {
    let seen = |x: usize, y: usize| px[(y * side + x) * 4 + 3] > 24;
    let rows: Vec<usize> = (0..side).filter(|y| (0..side).any(|x| seen(x, *y))).collect();
    let cols: Vec<usize> = (0..side).filter(|x| (0..side).any(|y| seen(*x, y))).collect();
    let ([t, .., b], [l, .., r]) = (&rows[..], &cols[..]) else { return None };
    let (w, h) = (r - l + 1, b - t + 1);
    let full: u32 = (*t..=*b).flat_map(|y| (*l..=*r).map(move |x| (x, y))).map(|(x, y)| px[(y * side + x) * 4 + 3] as u32).sum();
    Some(([*l, *t, w, h], full as f32 / 255. / (w * h) as f32))
}

/// Makes a picture of any shape smaller. Every new pixel is the mean of those it covers.
pub fn shrink(px: &[u8], (w, h): (u32, u32), (nw, nh): (u32, u32)) -> Vec<u8> {
    let span = |i: u32, from: u32, to: u32| { let a = i * from / to; a..((i + 1) * from).div_ceil(to).clamp(a + 1, from.max(a + 1)) };
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for v in span(y, h, nh) { for u in span(x, w, nw) {
                let at = ((v * w + u) * 4) as usize;
                for (s, p) in sum.iter_mut().zip(&px[at..at + 4]) { *s += *p as u32 }
                n += 1;
            } }
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    out
}

/// Gives an icon the same visual size as the others, a soft shadow and, if wanted, the shared tile.
/// `from` and `to` are the widths of the square pictures.
pub fn dress(px: &[u8], from: usize, to: usize, how: &Dress) -> Vec<u8> {
    let Some(([l, t, w, h], full)) = content(px, from) else { return vec![0; to * to * 4] };
    let (wide, long) = (to as f32, w.max(h) as f32);
    let edge = (wide - wide / ROOM) / 2.;
    let size = wide - 2. * edge;
    // An icon that is a filled square already is a tile. It gets the size and corners of ours.
    let square = full > 0.9 && (w as f32 / h as f32 - 1.).abs() < 0.08;
    // A square looks larger than a circle or a thin shape of the same width.
    let airy = (1. - full).clamp(0., 0.4);
    let share = match (how.tile.is_some(), square) { (true, true) => 1.02, (true, false) => 0.62 + airy * 0.3, (false, true) => 0.92, (false, false) => 0.92 + airy * 0.35 }.min(1.02);
    // Old icons are small. Enlarging them a lot would only show that.
    let zoom = (size * share / long).min(if how.tile.is_some() && !square { 1.2 } else { 1.6 });
    let (cx, cy) = (l as f32 + w as f32 / 2., t as f32 + h as f32 / 2.);
    let radius = size * CORNER;
    let mut out = vec![[0f32; 4]; to * to];
    for (i, o) in out.iter_mut().enumerate() {
        let (x, y) = ((i % to) as f32, (i / to) as f32);
        let mut c = average(px, from, cx + (x - wide / 2.) / zoom, cy + (y - wide / 2.) / zoom, 1. / zoom);
        if let Some([top, bottom]) = how.tile {
            let inside = cover(outside(x + 0.5, y + 0.5, wide, edge, radius).0);
            if square { c = c.map(|v| v * inside) } else {
                let down = ((y - edge) / size).clamp(0., 1.);
                let paper = [2, 1, 0].map(|k| (top[k] as f32 + (bottom[k] as f32 - top[k] as f32) * down) / 255.);
                let under = inside * (1. - c[3]);
                c = [c[0] + paper[0] * under, c[1] + paper[1] * under, c[2] + paper[2] * under, c[3] + under];
            }
        }
        *o = c;
    }
    if how.shadow > 0. {
        let down = (size * 0.035).round() as usize;
        let mut dark: Vec<f32> = (0..to * to).map(|i| if i / to < down { 0. } else { out[i - down * to][3] }).collect();
        soften(&mut dark, to, size * 0.055);
        for (o, d) in out.iter_mut().zip(dark) { o[3] += (1. - o[3]) * d * how.shadow }
    }
    out.into_iter().flatten().map(|v| (v.clamp(0., 1.) * 255.).round() as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A picture with one colour wherever `on` says so.
    fn picture(side: usize, on: impl Fn(f32, f32) -> bool) -> Vec<u8> {
        (0..side * side).flat_map(|i| if on((i % side) as f32 + 0.5, (i / side) as f32 + 0.5) { [10, 100, 200, 255] } else { [0; 4] }).collect()
    }
    fn width(px: &[u8], side: usize) -> f32 {
        let row = |y: usize| (0..side).filter(|x| px[(y * side + x) * 4 + 3] > 200).count();
        (0..side).map(row).max().unwrap() as f32 / (side as f32 / ROOM)
    }
    const BARE: Dress = Dress { tile: None, shadow: 0. };
    const TILE: Dress = Dress { tile: Some([[255; 3], [240; 3]]), shadow: 0.3 };

    #[test]
    fn icons_with_different_margins_end_up_equally_large() {
        let small = dress(&picture(128, |x, y| (x - 64.).abs() < 40. && (y - 64.).abs() < 40.), 128, 90, &BARE);
        let large = dress(&picture(128, |x, y| (x - 64.).abs() < 62. && (y - 64.).abs() < 62.), 128, 90, &BARE);
        let round = dress(&picture(128, |x, y| (x - 64.).hypot(y - 64.) < 50.), 128, 90, &BARE);
        let (a, b, c) = (width(&small, 90), width(&large, 90), width(&round, 90));
        assert!((a - b).abs() < 0.03, "{a} {b}");
        assert!(c > a && c <= 1.02, "a circle should be slightly larger: {c} {a}");
    }
    #[test]
    fn every_icon_gets_the_same_tile() {
        for p in [picture(128, |x, y| (x - 64.).hypot(y - 64.) < 50.), picture(128, |x, y| (x - 50.).abs() < 10. && (y - 64.).abs() < 40.), picture(128, |x, y| (x - 64.).abs() < 62. && (y - 64.).abs() < 62.)] {
            let d = dress(&p, 128, 90, &TILE);
            assert!((width(&d, 90) - 1.).abs() < 0.04, "{}", width(&d, 90));
            assert!(d[3] < 10 && d[(89 * 90 + 45) * 4 + 3] < 40, "the corner and the lower edge are nearly empty");
            assert!(d.as_chunks::<4>().0.iter().all(|c| c[..3].iter().all(|v| *v <= c[3])), "colours must not be stronger than their alpha");
        }
    }
    #[test]
    fn an_icon_in_a_corner_is_centred_and_a_small_one_is_not_blown_up() {
        let d = dress(&picture(256, |x, y| x < 32. && y < 32.), 256, 90, &BARE);
        let ([l, t, w, h], _) = content(&d, 90).unwrap();
        assert!((l as i32 * 2 + w as i32 - 90).abs() <= 2 && (t as i32 * 2 + h as i32 - 90).abs() <= 2, "{l} {t} {w} {h}");
        assert!(w <= 53, "{w}");
    }
    #[test]
    fn nothing_stays_nothing() { assert!(dress(&[0; 64 * 64 * 4], 64, 48, &TILE).iter().all(|v| *v == 0)) }
    #[test]
    fn resizing_keeps_colours() {
        let d = dress(&picture(100, |_, _| true), 100, 58, &BARE);
        let mid = (29 * 58 + 29) * 4;
        assert_eq!(&d[mid..mid + 4], [10, 100, 200, 255]);
    }
    #[test]
    fn another_size_keeps_colours_and_edges() {
        let flat = picture(83, |_, _| true);
        for to in [(40, 40), (83, 83), (185, 90)] { assert!(resize(&flat, (83, 83), [0., 0., 83., 83.], to).as_chunks::<4>().0.iter().all(|p| *p == [10, 100, 200, 255]), "{to:?}") }
        // An edge between black and white stays within two pixels when it gets twice as large, and nothing overflows.
        let px: Vec<u8> = (0..16 * 8).flat_map(|i| if i % 16 < 8 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        let large = resize(&px, (16, 8), [0., 0., 16., 8.], (32, 16));
        assert_eq!(large.len(), 32 * 16 * 4);
        let row: Vec<u8> = large[..32 * 4].iter().step_by(4).copied().collect();
        assert!(row[..15].iter().all(|v| *v < 8) && row[17..].iter().all(|v| *v > 247), "{row:?}");
        let round = resize(&picture(64, |x, y| (x - 32.).hypot(y - 32.) < 20.), (64, 64), [0., 0., 64., 64.], (90, 90));
        assert!(round.as_chunks::<4>().0.iter().all(|c| c[..3].iter().all(|v| *v <= c[3])), "colours must not be stronger than their alpha");
    }
    #[test]
    fn the_middle_has_the_shape_that_is_asked_for() {
        assert_eq!(middle((150, 83), (40., 40.)), [33.5, 0., 83., 83.]);
        assert_eq!(middle((100, 200), (50., 25.)), [0., 75., 100., 50.]);
        // Only the right half of a picture is asked for.
        let px: Vec<u8> = (0..4 * 2).flat_map(|i| if i % 4 < 2 { [0, 0, 0, 255] } else { [200, 200, 200, 255] }).collect();
        assert!(resize(&px, (4, 2), [3., 0., 1., 2.], (1, 1))[0] > 190);
    }
    #[test]
    fn shrinking_keeps_the_mean_and_any_shape() {
        let px: Vec<u8> = (0..4 * 2).flat_map(|i| [if i % 4 < 2 { 0 } else { 200 }, 10, 20, 255]).collect();
        assert_eq!(shrink(&px, (4, 2), (2, 1)), [0, 10, 20, 255, 200, 10, 20, 255]);
        assert_eq!(shrink(&px, (4, 2), (3, 2)).len(), 24);
        assert_eq!(shrink(&px, (4, 2), (1, 1)), [100, 10, 20, 255]);
    }
}
