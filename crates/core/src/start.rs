//! What is on the Start panel, where it goes, and which control the arrow keys reach next. At 100% scaling.
use crate::apps::App;
use crate::overview::{Area, Way};
use crate::search::fold;

pub const WIDTH: f32 = 760.;
/// Space at the sides, and between the two columns.
pub const SIDE: f32 = 20.;
const BETWEEN: f32 = 16.;
pub const TITLE: f32 = 32.;
const FIELD: f32 = 44.;
/// Pins stand in rows of this many.
pub const COLUMNS: usize = 5;
pub const CELL: [f32; 2] = [90., 88.];
pub const FILE: f32 = 40.;
pub const FILES: usize = 3;
pub const ROW: f32 = 38.;
const HEAD: f32 = 30.;
const FOOT: f32 = 60.;
const BUTTON: f32 = 40.;
/// Space above the first and below the last row of the app list.
const INSET: f32 = 6.;

/// A file that was opened lately. `at` is in seconds since 1970.
#[derive(Clone, Debug, PartialEq)]
pub struct File { pub path: String, pub name: String, pub at: u64 }

/// Something that can be chosen. The numbers count from the first, also if it is scrolled away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot { Search, Pin(usize), File(usize), App(usize), Person, Phone, Settings, Power }

/// The parts that aren't always there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape { pub search: bool, pub files: bool, pub phone: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub height: f32,
    pub search: Option<Area>,
    /// The titles of the columns.
    pub titles: [Area; 2],
    /// What can be seen of the pins and of the app list.
    pub pins: Area,
    pub apps: Area,
    pub files_title: Option<Area>,
    pub files: Vec<Area>,
    pub line: f32,
    pub person: Area,
    /// From left to right.
    pub buttons: Vec<(Spot, Area)>,
}

impl Plan {
    /// Fits into `room` by showing fewer files first, and then fewer pins, which can be scrolled.
    pub fn new(shape: Shape, room: f32) -> Self {
        let top = if shape.search { SIDE + FIELD + 12. } else { SIDE - 6. };
        let under = |files: usize| if files > 0 { TITLE + 4. + files as f32 * FILE } else { 0. };
        let high = |rows: usize, files: usize| top + TITLE + rows as f32 * CELL[1] + under(files) + 12. + FOOT;
        let tries = if shape.files { vec![(3, FILES), (3, 2), (2, FILES), (2, 2), (2, 1), (2, 0), (1, 0)] } else { vec![(5, 0), (4, 0), (3, 0), (2, 0), (1, 0)] };
        let (rows, files) = *tries.iter().find(|(r, f)| high(*r, *f) <= room).unwrap_or(tries.last().unwrap());
        let height = high(rows, files);
        let left = COLUMNS as f32 * CELL[0];
        let (second, body) = (SIDE + left + BETWEEN, top + TITLE);
        let below = body + rows as f32 * CELL[1];
        let line = height - FOOT;
        let middle = line + (FOOT - BUTTON) / 2.;
        let mut buttons = vec![(Spot::Settings, 0.), (Spot::Power, 0.)];
        if shape.phone { buttons.insert(0, (Spot::Phone, 0.)) }
        let n = buttons.len();
        let buttons = buttons.into_iter().enumerate().map(|(i, b)| (b.0, [WIDTH - SIDE - (n - i) as f32 * (BUTTON + 4.) + 4., middle, BUTTON, BUTTON])).collect();
        Self {
            height, search: shape.search.then_some([SIDE, SIDE, WIDTH - 2. * SIDE, FIELD]), titles: [[SIDE + 8., top, left - 8., TITLE], [second + 8., top, WIDTH - SIDE - second - 8., TITLE]],
            pins: [SIDE, body, left, rows as f32 * CELL[1]], apps: [second, body, WIDTH - SIDE - second, line - 12. - body],
            files_title: (files > 0).then_some([SIDE + 8., below + 4., left - 8., TITLE]),
            files: (0..files).map(|i| [SIDE, below + 4. + TITLE + i as f32 * FILE, left, FILE]).collect(),
            line, person: [SIDE, middle, 300., BUTTON], buttons,
        }
    }
    /// How many rows of pins can be seen at once.
    pub fn rows(&self) -> usize { (self.pins[3] / CELL[1]).round() as usize }
}

/// Where a pin is inside the grid.
pub fn cell(i: usize) -> Area { [(i % COLUMNS) as f32 * CELL[0], (i / COLUMNS) as f32 * CELL[1], CELL[0], CELL[1]] }

#[derive(Clone, Debug, PartialEq)]
pub enum Line { Letter(String), App(usize) }

/// All apps by name, below their first letters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List { pub apps: Vec<App>, /** The top of each line. */ pub lines: Vec<(f32, Line)>, /** The top of each app. */ tops: Vec<f32>, pub height: f32 }

impl List {
    pub fn new(all: &[App]) -> Self {
        let mut named: Vec<(String, &App)> = all.iter().map(|a| (fold(a.name.trim()), a)).filter(|a| !a.0.is_empty()).collect();
        // Numbers and signs come first, as in Windows.
        named.sort_by(|a, b| (letter(&a.0) != "#", &a.0).cmp(&(letter(&b.0) != "#", &b.0)));
        named.dedup_by(|a, b| a.1.key == b.1.key);
        let mut l = Self::default();
        let mut at = 0.;
        for (name, app) in named {
            let first = letter(&name);
            if l.lines.iter().rev().find_map(|x| if let Line::Letter(s) = &x.1 { Some(s) } else { None }) != Some(&first) { l.lines.push((at, Line::Letter(first))); at += HEAD }
            l.lines.push((at, Line::App(l.apps.len())));
            l.tops.push(at);
            l.apps.push(app.clone());
            at += ROW;
        }
        l.height = if l.apps.is_empty() { 0. } else { at + INSET };
        l
    }
    pub fn top(&self, i: usize) -> f32 { self.tops[i] }
    /// The app at a height, if there is one.
    pub fn at(&self, y: f32) -> Option<usize> { self.tops.iter().position(|t| y >= *t && y < t + ROW) }
    /// The app nearest to a height.
    fn near(&self, y: f32) -> Option<usize> { (0..self.tops.len()).min_by(|a, b| (self.tops[*a] + ROW / 2. - y).abs().total_cmp(&(self.tops[*b] + ROW / 2. - y).abs())) }
    /// The first app that starts with a letter.
    pub fn starts(&self, with: &str) -> Option<usize> { let w = fold(with.trim()); if w.is_empty() { return None } self.apps.iter().position(|a| fold(a.name.trim()).starts_with(&w)) }
}
fn letter(name: &str) -> String { name.chars().next().filter(|c| c.is_alphabetic()).map_or("#".into(), |c| c.to_uppercase().collect()) }

/// How far something of this height can be scrolled at most.
pub fn most(content: f32, seen: f32) -> f32 { (content - seen).max(0.) }
/// The least scrolling that brings a line into view, with a little of what comes before and after.
pub fn reach(scroll: f32, (top, high): (f32, f32), seen: f32, content: f32) -> f32 {
    let room = if high * 2. < seen { high * 0.8 } else { 0. };
    scroll.min(top - room).max(top + high + room - seen).clamp(0., most(content, seen))
}

/// Everything the arrow keys need to know.
pub struct Map<'a> { pub plan: &'a Plan, pub pins: usize, pub files: usize, pub list: &'a List, /** How far pins and apps are scrolled. */ pub scroll: [f32; 2] }

impl Map<'_> {
    fn files(&self) -> usize { self.files.min(self.plan.files.len()) }
    /// Where something is on the panel, even if it is scrolled away.
    pub fn place(&self, s: Spot) -> Option<Area> {
        let p = self.plan;
        match s {
            Spot::Search => p.search,
            Spot::Pin(i) => (i < self.pins).then(|| { let [x, y, w, h] = cell(i); [p.pins[0] + x, p.pins[1] + y - self.scroll[0], w, h] }),
            Spot::File(i) => p.files.get(i).copied().filter(|_| i < self.files),
            Spot::App(i) => self.list.tops.get(i).map(|t| [p.apps[0], p.apps[1] + t - self.scroll[1], p.apps[2], ROW]),
            Spot::Person => Some(p.person),
            _ => p.buttons.iter().find(|b| b.0 == s).map(|b| b.1),
        }
    }
    /// What is at a point.
    pub fn at(&self, x: f32, y: f32) -> Option<Spot> {
        let p = self.plan;
        let on = |a: Area| x >= a[0] && x < a[0] + a[2] && y >= a[1] && y < a[1] + a[3];
        if p.search.is_some_and(on) { return Some(Spot::Search) }
        if on(p.pins) { return (0..self.pins).map(Spot::Pin).find(|s| self.place(*s).is_some_and(on)) }
        if on(p.apps) { return self.list.at(y - p.apps[1] + self.scroll[1]).map(Spot::App) }
        if let Some(i) = p.files.iter().position(|a| on(*a)) { return (i < self.files).then_some(Spot::File(i)) }
        if on(p.person) { return Some(Spot::Person) }
        p.buttons.iter().find(|b| on(b.1)).map(|b| b.0)
    }
    fn first(&self, of: [Option<Spot>; 4]) -> Option<Spot> { of.into_iter().flatten().find(|s| self.place(*s).is_some()) }
    /// Where the keyboard starts.
    pub fn start(&self) -> Option<Spot> { self.first([Some(Spot::Pin(0)), Some(Spot::App(0)), Some(Spot::File(0)), Some(Spot::Person)]) }

    /// Tab goes from group to group.
    pub fn tab(&self, from: Option<Spot>, back: bool) -> Option<Spot> {
        let mut all = vec![Spot::Search, Spot::Pin(0), Spot::File(0), Spot::App(0), Spot::Person];
        all.extend(self.plan.buttons.iter().map(|b| b.0));
        all.retain(|s| self.place(*s).is_some());
        let kind = |s: &Spot| std::mem::discriminant(s);
        let now = from.and_then(|f| all.iter().position(|s| kind(s) == kind(&f)));
        let n = all.len();
        Some(all[match now { None if back => n - 1, None => self.start().and_then(|s| all.iter().position(|a| *a == s)).unwrap_or(0), Some(i) if back => (i + n - 1) % n, Some(i) => (i + 1) % n }])
    }

    pub fn arrow(&self, from: Option<Spot>, way: Way) -> Option<Spot> {
        let Some(from) = from else { return if way == Way::Up { self.first([Some(Spot::Power), None, None, None]) } else { self.start() } };
        let [_, y, _, h] = self.place(from)?;
        let middle = y + h / 2.;
        let (pins, files, apps) = (self.pins, self.files(), self.list.apps.len());
        let search = self.plan.search.map(|_| Spot::Search);
        let last_file = files.checked_sub(1).map(Spot::File);
        let app = || self.list.near(middle - self.plan.apps[1] + self.scroll[1]).map(Spot::App);
        // The rightmost pin or file at this height.
        let beside = || {
            let ends = (0..pins).filter(|i| (i + 1) % COLUMNS == 0 || i + 1 == pins).map(Spot::Pin).chain((0..files).map(Spot::File));
            let far = |s: &Spot| self.place(*s).map_or(f32::MAX, |a| (a[1] + a[3] / 2. - middle).abs());
            let seen = |s: &Spot| !matches!(s, Spot::Pin(_)) || self.place(*s).is_some_and(|a| a[1] >= self.plan.pins[1] - 1. && a[1] + a[3] <= self.plan.pins[1] + self.plan.pins[3] + 1.);
            ends.filter(seen).min_by(|a, b| far(a).total_cmp(&far(b)))
        };
        // The pin in the last row nearest to a column.
        let low = |column: usize| pins.checked_sub(1).map(|l| Spot::Pin((l / COLUMNS * COLUMNS + column).min(l)));
        match (from, way) {
            (Spot::Search, Way::Down) => self.start(),
            (Spot::Pin(i), Way::Left) => (i % COLUMNS > 0).then(|| Spot::Pin(i - 1)),
            (Spot::Pin(i), Way::Right) => if i % COLUMNS + 1 < COLUMNS && i + 1 < pins { Some(Spot::Pin(i + 1)) } else { app() },
            (Spot::Pin(i), Way::Up) => if i >= COLUMNS { Some(Spot::Pin(i - COLUMNS)) } else { search },
            (Spot::Pin(i), Way::Down) => if i + COLUMNS < pins { Some(Spot::Pin(i + COLUMNS)) } else if i / COLUMNS < (pins - 1) / COLUMNS { Some(Spot::Pin(pins - 1)) } else { self.first([Some(Spot::File(0)), Some(Spot::Person), None, None]) },
            (Spot::File(i), Way::Up) => if i > 0 { Some(Spot::File(i - 1)) } else { low(0).or(search) },
            (Spot::File(i), Way::Down) => Some(if i + 1 < files { Spot::File(i + 1) } else { Spot::Person }),
            (Spot::File(_), Way::Right) => app(),
            (Spot::App(i), Way::Up) => if i > 0 { Some(Spot::App(i - 1)) } else { search },
            (Spot::App(i), Way::Down) => Some(if i + 1 < apps { Spot::App(i + 1) } else { Spot::Power }),
            (Spot::App(_), Way::Left) => beside(),
            (Spot::Person, Way::Up) => last_file.or(low(0)).or(app()).or(search),
            (Spot::Person, Way::Right) => self.plan.buttons.first().map(|b| b.0),
            (Spot::Phone | Spot::Settings | Spot::Power, Way::Up) => app().or(low(COLUMNS - 1)).or(search),
            (Spot::Phone | Spot::Settings | Spot::Power, Way::Left | Way::Right) => {
                let i = self.plan.buttons.iter().position(|b| b.0 == from)?;
                if way == Way::Right { self.plan.buttons.get(i + 1).map(|b| b.0) } else { Some(i.checked_sub(1).map_or(Spot::Person, |i| self.plan.buttons[i].0)) }
            }
            _ => None,
        }
    }
    /// The first or last of the group the keyboard is in.
    pub fn end(&self, from: Option<Spot>, last: bool) -> Option<Spot> {
        let to = |n: usize| if last { n.checked_sub(1) } else { (n > 0).then_some(0) };
        match from { Some(Spot::App(_)) => to(self.list.apps.len()).map(Spot::App), Some(Spot::File(_)) => to(self.files()).map(Spot::File), _ => to(self.pins).map(Spot::Pin) }
    }
}

/// Apps most people look for, in the order they are pinned at first. Windows' names for them, in lower case.
const USUAL: [&str; 20] = [
    "msedge", "chrome", "microsoft.windows.explorer", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "microsoft.windowsstore_8wekyb3d8bbwe!app",
    "microsoft.outlookforwindows_8wekyb3d8bbwe!microsoft.outlookforwindows", "microsoft.office.winword.exe.15", "microsoft.office.excel.exe.15", "microsoft.office.powerpnt.exe.15",
    "microsoft.windows.photos_8wekyb3d8bbwe!app", "microsoft.windowscalculator_8wekyb3d8bbwe!app", "microsoft.windowsnotepad_8wekyb3d8bbwe!app", "microsoft.paint_8wekyb3d8bbwe!app", "microsoft.screensketch_8wekyb3d8bbwe!app",
    "microsoft.windowsalarms_8wekyb3d8bbwe!app", "microsoft.windowscamera_8wekyb3d8bbwe!app", "microsoft.windowsterminal_8wekyb3d8bbwe!app", "microsoft.zunemusic_8wekyb3d8bbwe!microsoft.zunemusic", "microsoft.visualstudiocode", PHONE,
];
/// Windows' app for Android phones and iPhones.
pub const PHONE: &str = "microsoft.yourphone_8wekyb3d8bbwe!app";

/// What is pinned until the user chooses, three rows at most.
pub fn usual(all: &[App]) -> Vec<App> { USUAL.iter().filter_map(|id| all.iter().find(|a| a.key == *id)).take(3 * COLUMNS).cloned().collect() }

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: Shape = Shape { search: true, files: true, phone: true };
    const WAYS: [Way; 4] = [Way::Left, Way::Right, Way::Up, Way::Down];
    fn apps(names: &[&str]) -> Vec<App> { names.iter().map(|n| App::new(n, Some(n), None)).collect() }
    fn many(n: usize) -> List { List::new(&(0..n).map(|i| App::new(&format!("{}pp {i}", (b'a' + (i % 26) as u8) as char), None, None)).collect::<Vec<_>>()) }

    #[test]
    fn apps_stand_below_their_letters() {
        let l = List::new(&apps(&["Zoom", "calculator", "7-Zip", "Édith", "Camera", "Excel", "  "]));
        let said: Vec<String> = l.lines.iter().map(|x| match &x.1 { Line::Letter(s) => s.clone(), Line::App(i) => l.apps[*i].name.clone() }).collect();
        assert_eq!(said, ["#", "7-Zip", "C", "calculator", "Camera", "E", "Édith", "Excel", "Z", "Zoom"]);
        assert!(l.lines.windows(2).all(|w| w[0].0 < w[1].0) && l.height > l.lines.last().unwrap().0 + ROW);
        for i in 0..l.apps.len() { assert_eq!(l.at(l.top(i) + 1.), Some(i)) }
        assert_eq!(l.at(1.), None, "a letter isn't an app");
        assert_eq!((l.starts("e"), l.starts("exc"), l.starts("q"), l.starts(" ")), (Some(3), Some(4), None, None));
        assert_eq!(List::new(&[]), List::default());
    }
    #[test]
    fn everything_fits_and_nothing_overlaps() {
        for (search, files, phone) in [(true, true, true), (true, false, false), (false, true, false), (false, false, true)] {
            for room in [2000., 640., 560., 480., 400., 320.] {
                let p = Plan::new(Shape { search, files, phone }, room);
                assert!(p.height <= room, "{room}: {}", p.height);
                let mut all: Vec<Area> = p.search.into_iter().chain(p.titles).chain([p.pins, p.apps, p.person]).chain(p.files_title).chain(p.files.iter().copied()).chain(p.buttons.iter().map(|b| b.1)).collect();
                for a in &all { assert!(a[0] >= SIDE - 0.1 && a[0] + a[2] <= WIDTH - SIDE + 0.1 && a[1] >= 0. && a[1] + a[3] <= p.height, "{a:?}") }
                while let Some(a) = all.pop() { for b in &all { assert!(a[0] + a[2] <= b[0] + 0.1 || b[0] + b[2] <= a[0] + 0.1 || a[1] + a[3] <= b[1] + 0.1 || b[1] + b[3] <= a[1] + 0.1, "{a:?} {b:?}") } }
                assert!(p.rows() > 0);
            }
        }
    }
    #[test]
    fn arrows_alone_reach_everything_and_come_back() {
        for (pins, files, n) in [(15, 3, 60), (23, 1, 4), (1, 0, 1), (0, 3, 30), (0, 0, 0), (7, 0, 0)] {
            let (plan, list) = (Plan::new(ALL, 2000.), many(n));
            let m = Map { plan: &plan, pins, files, list: &list, scroll: [0.; 2] };
            let all = 1 + pins + files + n + 4;
            let begin = m.start().unwrap();
            let (mut seen, mut next) = (vec![begin], 0);
            while next < seen.len() {
                for w in WAYS {
                    // The panel scrolls to what has the keyboard.
                    let mut scroll = [0.; 2];
                    if let Spot::App(i) = seen[next] { scroll[1] = reach(0., (list.top(i), ROW), plan.apps[3], list.height) }
                    if let Spot::Pin(i) = seen[next] { scroll[0] = reach(0., (cell(i)[1], CELL[1]), plan.pins[3], pins.div_ceil(COLUMNS) as f32 * CELL[1]) }
                    if let Some(to) = (Map { scroll, ..Map { plan: &plan, pins, files, list: &list, scroll } }).arrow(Some(seen[next]), w) { assert!(m.place(to).is_some(), "{to:?} isn't there"); if !seen.contains(&to) { seen.push(to) } }
                }
                next += 1;
            }
            assert_eq!(seen.len(), all, "{pins} pins, {files} files, {n} apps");
            // Tab goes around, and backwards the same way.
            let (mut at, mut order) = (begin, vec![]);
            loop { order.push(at); at = m.tab(Some(at), false).unwrap(); if at == begin { break } assert!(order.len() < 20) }
            for s in order.iter().rev() { at = m.tab(Some(at), true).unwrap(); assert_eq!(at, *s) }
        }
    }
    #[test]
    fn a_point_finds_what_is_drawn_there() {
        let (plan, list) = (Plan::new(ALL, 2000.), many(60));
        let m = Map { plan: &plan, pins: 18, files: 3, list: &list, scroll: [CELL[1], 100.] };
        for s in [Spot::Search, Spot::Pin(5), Spot::Pin(17), Spot::File(2), Spot::App(4), Spot::Person, Spot::Phone, Spot::Settings, Spot::Power] {
            let a = m.place(s).unwrap();
            assert_eq!(m.at(a[0] + a[2] / 2., a[1] + a[3] / 2.), Some(s));
        }
        // Scrolled away, so what is really there counts.
        let a = m.place(Spot::Pin(0)).unwrap();
        assert_ne!(m.at(a[0] + 20., a[1] + 20.), Some(Spot::Pin(0)));
        assert_eq!(m.at(1., 1.), None);
    }
    #[test]
    fn scrolling_shows_the_whole_line_and_stops_at_the_ends() {
        assert_eq!(reach(0., (100., 38.), 300., 1000.), 0.);
        let down = reach(0., (400., 38.), 300., 1000.);
        assert!((138. ..400.).contains(&down));
        assert_eq!(reach(700., (0., 38.), 300., 1000.), 0.);
        assert_eq!(reach(0., (962., 38.), 300., 1000.), 700.);
        assert_eq!(reach(50., (0., 38.), 300., 200.), 0.);
    }
    #[test]
    fn only_installed_apps_are_pinned_at_first() {
        let all = apps(&["Chrome", "Some tool", "MSEdge", "Microsoft.Paint_8wekyb3d8bbwe!App"]);
        assert_eq!(usual(&all).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["MSEdge", "Chrome", "Microsoft.Paint_8wekyb3d8bbwe!App"]);
        assert!(usual(&[]).is_empty());
    }
}
