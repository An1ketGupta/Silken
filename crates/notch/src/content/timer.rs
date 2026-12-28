//! The focus timer at the left, and the stopwatch at the right.
use super::*;
use shell_core::timer::{Focus, MOST as LONGEST, Times, down};
use shell_core::track::clock;

pub struct Clocks<'a> { pub times: &'a Times, /** The clock that the times use. */ pub now: i64, /** What the focus timer is for. */ pub task: Option<&'a str> }
/// So far apart are two minutes on the ruler.
pub const MINUTE: f32 = 8.;

/// How long it takes, or how much of it is over.
pub fn length(f: &Focus, now: i64, [x, y, w, h]: [f32; 4]) -> Item {
    if f.can_set() {
        let n = f.length();
        return Item { help: "Drag it, or scroll", state: State::Range { now: n as f64, min: 1., max: LONGEST as f64, step: 1., shown: minutes(n) }, ..Item::new(Part::Ruler, [x, y, w, h], Look::Ruler(n), if f.rests() { "Length of the break" } else { "Length" }) };
    }
    let part = f.part(now);
    Item::new(Part::Said(4), [x, y + h / 2. - 12., w, 38.], Look::Progress { part, of: format!("of {} min", f.length()) }, format!("{}% done", (part * 100.) as i32))
}
fn goes(runs: bool) -> (&'static str, &'static str) { if runs { ("\u{F8AE}", "Pause") } else { ("\u{F5B0}", "Start") } }
/// Starts and pauses the focus timer.
pub fn focus(f: &Focus, area: [f32; 4]) -> Item { let (icon, does) = goes(f.runs()); Item::new(Part::Focus, area, Look::Round(icon), format!("{does} {}", if f.rests() { "break" } else { "focus timer" })) }
pub fn reset(area: [f32; 4]) -> Item { Item::new(Part::FocusReset, area, Look::Icon("\u{E72C}", 16., Ink::Strong), "Reset focus timer") }
pub fn ink(f: &Focus) -> Ink { if f.started() { Ink::Warm } else { Ink::Strong } }

impl Clocks<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        const LEFT: f32 = 356.;
        const X: f32 = PAD + LEFT + GAP;
        const SIDE: f32 = WIDE - LEFT - GAP;
        let (f, w) = (&self.times.focus, &self.times.watch);
        let mut s = Sheet::new(g, "Timer", "Keeps going while the notch is closed");
        s.add(Item::plain([PAD, HEAD, LEFT, TALL], Look::Tile));
        let mut x = PAD + 14.;
        for (part, name, rest) in [(Part::Work, "Focus", false), (Part::Rest, "Break", true)] {
            let (on, wide) = (f.rests() == rest, s.wide(name));
            s.add(Item { state: State::Chosen(on), disabled: !on && !f.can_set(), ..Item::new(part, [x, HEAD + 14., wide, 26.], Look::Chip(name, on), name) });
            x += wide + 6.;
        }
        let about = if f.over() { if f.rests() { "Break's over" } else { "Time's up" } } else if f.rests() { "" } else { self.task.unwrap_or_default() };
        if !about.is_empty() { s.add(Item { state: if f.over() { State::Live } else { State::None }, ..Item::new(Part::Said(2), [x + 8., HEAD + 14., PAD + LEFT - x - 22., 26.], at_right(about, 12., if f.over() { Ink::Warm } else { Ink::Quiet }), about) }) }
        let left = down(f.left(self.now));
        s.add(Item::new(Part::Said(3), [PAD + 18., HEAD + 62., 210., 76.], text(&left, Font::Title, if left.len() > 5 { 48. } else { 60. }, ink(f)), format!("{left} left")));
        s.add(focus(f, [PAD + LEFT - 18. - 52., HEAD + 74., 52., 52.]));
        if f.started() && !f.over() { s.add(reset([PAD + LEFT - 18. - 52. - 48., HEAD + 80., 40., 40.])) }
        s.add(length(f, self.now, [PAD + 10., HEAD + 168., LEFT - 20., 76.]));

        s.add(Item::plain([X, HEAD, SIDE, TALL], Look::Tile));
        s.add(Item::new(Part::Said(5), [X + 18., HEAD + 14., SIDE - 36., 26.], text("Stopwatch", Font::Text, 13., Ink::Quiet), "Stopwatch"));
        let time = clock(w.time(self.now));
        s.add(Item::new(Part::Said(6), [X + 18., HEAD + 72., SIDE - 36., 56.], text(&time, Font::Title, if time.len() > 5 { 34. } else { 42. }, if w.started() { Ink::Warm } else { Ink::Strong }), time.clone()));
        let (icon, does) = goes(w.runs());
        s.add(Item::new(Part::Watch, [X + 18., HEAD + 186., 44., 44.], Look::Round(icon), format!("{does} stopwatch")));
        if w.started() { s.add(Item::new(Part::WatchReset, [X + 72., HEAD + 188., 40., 40.], Look::Icon("\u{E72C}", 16., Ink::Strong), "Reset stopwatch")) }
        s.page()
    }
}
