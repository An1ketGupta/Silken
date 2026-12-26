//! Where each window goes in the overview, and which one the arrow keys reach next.
use crate::apps::Handle;

/// Left, top, width and height.
pub type Area = [f32; 4];

/// The space on one monitor.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub area: Area,
    pub gap: f32,
    /// Height of the line with the title, above each picture.
    pub caption: f32,
    /// Between a picture and the edge of its card, at the sides and below.
    pub pad: f32,
    /// The scale of a picture is never more than this, so a single window doesn't fill everything.
    pub largest: f32,
    /// Leaves room for a readable title, however small the window is.
    pub narrowest: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile { /** The card. */ pub whole: Area, /** Its upper part, with the title. */ pub head: Area, pub picture: Area }

/// Shares the space between windows of these sizes, in order, as large as they can be.
///
/// All shrink alike, so a large window still looks larger. Small ones shrink less, or they would be unreadable.
///
/// On a narrow monitor, room for long titles can leave none for the pictures. Then titles get less, if that clearly helps.
pub fn arrange(sizes: &[(f32, f32)], room: &Room) -> Vec<Tile> {
    let roomy = lay_out(sizes, room);
    let tight = lay_out(sizes, &Room { narrowest: room.narrowest * 0.7, ..*room });
    let wide = |t: &[Tile]| t.first().map_or(0., |t| t.picture[2]);
    if wide(&tight) > 1.25 * wide(&roomy) { tight } else { roomy }
}

fn lay_out(sizes: &[(f32, f32)], room: &Room) -> Vec<Tile> {
    if sizes.is_empty() { return vec![] }
    let [left, top, wide, high] = room.area;
    let sizes: Vec<_> = sizes.iter().map(|&(w, h)| {
        let (w, h) = (w.max(1.), h.max(1.));
        let k = (0.45 * high / h).max(1.).min((wide - 2. * room.pad).max(1.) / w).min(high / h);
        (w * k, h * k)
    }).collect();
    let cell = |s: &(f32, f32), k: f32| (s.0 * k + 2. * room.pad).max(room.narrowest);
    let rows = |k: f32, limit: f32| {
        let (mut out, mut from, mut used) = (vec![], 0, 0.);
        for (i, s) in sizes.iter().enumerate() {
            let w = cell(s, k);
            if i == from { used = w } else if used + room.gap + w > limit { out.push(from..i); (from, used) = (i, w) } else { used += room.gap + w }
        }
        out.push(from..sizes.len());
        out
    };
    let tallest = |r: &std::ops::Range<usize>, k: f32| sizes[r.clone()].iter().fold(0f32, |m, s| m.max(s.1 * k));
    let total = |rows: &[std::ops::Range<usize>], k: f32| rows.iter().map(|r| tallest(r, k) + room.caption + room.pad).sum::<f32>() + room.gap * (rows.len() - 1) as f32;
    let fits = |k: f32| total(&rows(k, wide), k) <= high;

    // Too many windows for titles this size.
    const SMALLEST: f32 = 0.02;
    if !fits(SMALLEST) && room.caption > 1. { return lay_out(&sizes, &Room { gap: room.gap * 0.7, caption: room.caption * 0.7, pad: room.pad * 0.7, narrowest: room.narrowest * 0.7, ..*room }) }
    let (mut k, mut over) = (SMALLEST, room.largest);
    if fits(over) { k = over } else { for _ in 0..20 { let mid = (k + over) / 2.; if fits(mid) { k = mid } else { over = mid } } }

    // The same number of rows, but about equally long, so the last one isn't left with a single window.
    let full = rows(k, wide);
    let long = |r: &std::ops::Range<usize>| sizes[r.clone()].iter().map(|s| cell(s, k)).sum::<f32>() + room.gap * (r.len() - 1) as f32;
    let (mut even, mut from, mut left_over) = (vec![], 0, sizes.iter().map(|s| cell(s, k)).sum::<f32>());
    for after in (0..full.len()).rev() {
        let (share, mut to, mut used) = (left_over / (after + 1) as f32, from + 1, cell(&sizes[from], k));
        while to < sizes.len() - after && (after == 0 || used + cell(&sizes[to], k) / 2. <= share) { used += cell(&sizes[to], k); to += 1 }
        even.push(from..to);
        (from, left_over) = (to, left_over - used);
    }
    let rows = if even.iter().all(|r| long(r) <= wide) && total(&even, k) <= high { even } else { full };

    let mut out = Vec::with_capacity(sizes.len());
    let mut y = top + (high - total(&rows, k)) / 2.;
    for r in &rows {
        let tall = tallest(r, k);
        let mut x = left + (wide - long(r)) / 2.;
        for s in &sizes[r.clone()] {
            let (w, pw, ph) = (cell(s, k), s.0 * k, s.1 * k);
            // The cards of a row are equally high. A small picture is in the middle of its card.
            out.push(Tile { whole: [x, y, w, room.caption + tall + room.pad], head: [x, y, w, room.caption], picture: [x + (w - pw) / 2., y + room.caption + (tall - ph) / 2., pw, ph] });
            x += w + room.gap;
        }
        y += room.caption + tall + room.pad + room.gap;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way { Left, Right, Up, Down }

/// The window an arrow key goes to. Areas may be on several monitors.
pub fn toward(all: &[Area], from: usize, way: Way) -> Option<usize> {
    // Windows in one row share their bottom edge.
    let point = |a: &Area| (a[0] + a[2] / 2., a[1] + a[3]);
    let here = point(all.get(from)?);
    all.iter().enumerate().filter(|(i, _)| *i != from).filter_map(|(i, a)| {
        let (dx, dy) = (point(a).0 - here.0, point(a).1 - here.1);
        let (ahead, aside) = match way { Way::Left => (-dx, dy.abs()), Way::Right => (dx, dy.abs()), Way::Up => (-dy, dx.abs()), Way::Down => (dy, dx.abs()) };
        // Along a row, stay in it. Between rows, take the next one, then whatever is nearest in it.
        let far = if matches!(way, Way::Left | Way::Right) { ahead + 3. * aside } else { 3. * ahead + aside };
        (ahead > 1.).then_some((i, far))
    }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// Updates the windows shown. Those already there stay where they are, so nothing jumps while the user is choosing.
pub fn keep_order(shown: &[Handle], now: &[Handle]) -> Vec<Handle> {
    shown.iter().filter(|h| now.contains(h)).chain(now.iter().filter(|h| !shown.contains(h))).copied().collect()
}

/// Whether a window is one the user is typing for: each word is somewhere in its title or in the name of its app.
pub fn matches(typed: &str, title: &str, app: &str) -> bool {
    let all = format!("{title}\n{app}").to_lowercase();
    typed.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

/// A window's title without the name of its app at the end, which stands beside it already. Empty if nothing else is left.
pub fn short<'a>(title: &'a str, app: &str) -> &'a str {
    if title == app { return "" }
    if app.is_empty() { return title }
    let cut = title.len().saturating_sub(app.len());
    let Some((rest, end)) = title.split_at_checked(cut) else { return title };
    if !end.eq_ignore_ascii_case(app) { return title }
    [" - ", " \u{2013} ", " \u{2014} ", " | "].iter().find_map(|s| rest.strip_suffix(s)).map_or(title, str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROOM: Room = Room { area: [50., 40., 1820., 960.], gap: 28., caption: 36., pad: 8., largest: 0.6, narrowest: 150. };
    const FULL: (f32, f32) = (1920., 1040.);

    fn check(sizes: &[(f32, f32)], r: &Room) -> Vec<Tile> {
        let t = arrange(sizes, r);
        assert_eq!(t.len(), sizes.len());
        for (i, a) in t.iter().enumerate() {
            let [x, y, w, h] = a.whole;
            assert!(x >= r.area[0] - 0.5 && y >= r.area[1] - 0.5 && x + w <= r.area[0] + r.area[2] + 0.5 && y + h <= r.area[1] + r.area[3] + 0.5, "{} of {} is outside: {:?}", i, t.len(), a.whole);
            assert!(a.picture[2] > 0. && a.picture[3] > 0.);
            let ([px, py, pw, ph], end) = (a.picture, y + a.head[3]);
            assert!(px >= x - 0.5 && px + pw <= x + w + 0.5 && py >= end - 0.5 && py + ph <= y + h + 0.5, "a picture leaves its card: {a:?}");
            let (was, now) = (sizes[i].0 / sizes[i].1, a.picture[2] / a.picture[3]);
            assert!((was / now - 1.).abs() < 0.01, "changed shape");
            for b in &t[i + 1..] {
                let apart = x + w <= b.whole[0] || b.whole[0] + b.whole[2] <= x || y + h <= b.whole[1] || b.whole[1] + b.whole[3] <= y;
                assert!(apart, "overlap: {:?} {:?}", a.whole, b.whole);
            }
        }
        t
    }

    #[test]
    fn any_number_of_windows_fits_without_overlap() {
        for n in 0..=60 { check(&vec![FULL; n], &ROOM); }
        for n in [100, 250] { check(&vec![FULL; n], &ROOM); }
        // A tall monitor, and windows of every shape.
        let mixed: Vec<_> = (0..23).map(|i| [FULL, (400., 900.), (1500., 120.), (300., 200.), (900., 700.)][i % 5]).collect();
        check(&mixed, &ROOM);
        check(&mixed, &Room { area: [0., 0., 1000., 1800.], ..ROOM });
    }
    #[test]
    fn twenty_windows_stay_recognisable() {
        let t = check(&[FULL; 20], &ROOM);
        assert!(t.iter().all(|t| t.picture[2] > 250.), "{:?}", t[0].picture);
    }
    /// Seen on screen: 13 windows on half a monitor had pictures 34 pixels wide.
    #[test]
    fn pictures_stay_useful_on_a_narrow_monitor() {
        let s = 1.75;
        let room = Room { area: [48. * s, 44. * s, 960. - 96. * s, 1080. - 88. * s], gap: 20. * s, caption: 46. * s, pad: 8. * s, largest: 0.6, narrowest: 170. * s };
        for n in 1..=13 {
            let t = check(&vec![(1000., 600.); n], &room);
            assert!(t[0].picture[2] >= 60. * s, "{n} windows: {} pixels wide", t[0].picture[2]);
        }
    }

    #[test]
    fn rows_are_even() {
        for n in 1..=40 {
            let mut rows: Vec<(f32, usize)> = vec![];
            for x in &check(&vec![FULL; n], &ROOM) { match rows.iter_mut().find(|r| (r.0 - x.whole[1]).abs() < 1.) { Some(r) => r.1 += 1, None => rows.push((x.whole[1], 1)) } }
            let (few, many) = (rows.iter().map(|r| r.1).min().unwrap(), rows.iter().map(|r| r.1).max().unwrap());
            assert!(many - few <= 1, "{n} windows: {rows:?}");
        }
    }
    #[test]
    fn a_single_window_leaves_the_desktop_in_view() { assert!(check(&[FULL], &ROOM)[0].picture[2] <= 0.6 * FULL.0 + 1.) }
    #[test]
    fn typing_finds_windows_by_title_and_app() {
        for t in ["", "  ", "rep", "WORD", "word annual", "report word"] { assert!(matches(t, "Annual report", "Word"), "{t}") }
        for t in ["excel", "report excel"] { assert!(!matches(t, "Annual report", "Word"), "{t}") }
    }
    #[test]
    fn titles_lose_only_the_name_of_their_app() {
        for (title, app, left) in [("Report - Word", "Word", "Report"), ("News \u{2014} Mozilla Firefox", "Mozilla Firefox", "News"), ("Settings", "Settings", ""), ("My Word", "Word", "My Word"), ("Report", "Word", "Report"), ("a", "Long name", "a"), ("\u{e9}\u{e9}", "abc", "\u{e9}\u{e9}"), ("Report", "", "Report")] {
            assert_eq!(short(title, app), left, "{title}");
        }
    }
    #[test]
    fn small_windows_shrink_less_but_stay_smaller() {
        let t = check(&[FULL, (400., 300.), FULL, FULL], &ROOM);
        assert!(t[1].picture[3] / 300. > t[0].picture[3] / 1040.);
        assert!(t[1].picture[3] < t[0].picture[3]);
    }
    #[test]
    fn arrows_follow_the_eye() {
        // Three above, two below in between them.
        let all = [[0., 0., 100., 80.], [150., 20., 100., 60.], [300., 0., 100., 80.], [75., 120., 100., 80.], [225., 120., 100., 80.]];
        assert_eq!(toward(&all, 0, Way::Right), Some(1));
        assert_eq!(toward(&all, 1, Way::Right), Some(2));
        assert_eq!(toward(&all, 1, Way::Left), Some(0));
        assert_eq!(toward(&all, 0, Way::Down), Some(3));
        assert_eq!(toward(&all, 2, Way::Down), Some(4));
        assert_eq!(toward(&all, 4, Way::Up).map(|i| i == 1 || i == 2), Some(true));
        assert_eq!((toward(&all, 0, Way::Left), toward(&all, 1, Way::Up), toward(&all, 3, Way::Down)), (None, None, None));
        assert_eq!(toward(&[], 0, Way::Left), None);
    }
    #[test]
    fn arrows_cross_to_the_next_monitor() {
        let all = [[0., 0., 400., 300.], [450., 0., 400., 300.], [0., 400., 400., 300.], [450., 400., 400., 300.], [2000., 30., 400., 300.]];
        assert_eq!(toward(&all, 1, Way::Right), Some(4));
        assert_eq!(toward(&all, 4, Way::Left), Some(1));
        assert_eq!(toward(&all, 1, Way::Down), Some(3), "stays on the same monitor");
    }
    #[test]
    fn windows_stay_in_place_when_others_come_and_go() {
        assert_eq!(keep_order(&[3, 1, 2], &[2, 9, 3]), [3, 2, 9]);
        assert_eq!(keep_order(&[], &[2, 1]), [2, 1]);
    }
}
