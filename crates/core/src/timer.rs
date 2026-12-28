//! The focus timer and the stopwatch. `now` is any clock in milliseconds that only goes forward, also while the PC sleeps.

pub const MINUTE: i64 = 60_000;
/// The longest time, in minutes.
pub const MOST: i64 = 180;

/// Counts down a time to work, or one to rest. Each keeps its own length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus { lengths: [i64; 2], rest: bool, left: i64, ends: Option<i64> }
impl Default for Focus { fn default() -> Self { Self { lengths: [25 * MINUTE, 5 * MINUTE], rest: false, left: 25 * MINUTE, ends: None } } }

impl Focus {
    pub fn runs(&self) -> bool { self.ends.is_some() }
    /// It runs or is paused on the way.
    pub fn started(&self) -> bool { self.runs() || self.left != self.whole() }
    pub fn over(&self) -> bool { self.left == 0 && !self.runs() }
    fn whole(&self) -> i64 { self.lengths[self.rest as usize] }
    /// It is a break.
    pub fn rests(&self) -> bool { self.rest }
    pub fn name(&self) -> &'static str { if self.rest { "Break" } else { "Focus" } }
    /// In minutes.
    pub fn length(&self) -> i64 { self.whole() / MINUTE }
    pub fn left(&self, now: i64) -> i64 { self.ends.map_or(self.left, |e| (e - now).max(0)) }
    pub fn part(&self, now: i64) -> f32 { 1. - self.left(now) as f32 / self.whole() as f32 }
    /// Starts or pauses. Once it is over, it starts again.
    pub fn toggle(&mut self, now: i64) {
        if self.runs() { (self.left, self.ends) = (self.left(now), None) } else { if self.left == 0 { self.left = self.whole() } self.ends = Some(now + self.left) }
    }
    pub fn reset(&mut self) { (self.left, self.ends) = (self.whole(), None) }
    /// Only while it isn't on its way.
    pub fn can_set(&self) -> bool { !self.started() || self.over() }
    pub fn set(&mut self, minutes: i64) { if self.can_set() { self.lengths[self.rest as usize] = minutes.clamp(1, MOST) * MINUTE; self.reset() } }
    /// A break or a time to work.
    pub fn choose(&mut self, rest: bool) { if self.can_set() { self.rest = rest; self.reset() } }
    /// Whether the time just ran out. Says so once.
    pub fn ring(&mut self, now: i64) -> bool { let up = self.ends.is_some_and(|e| now >= e); if up { (self.left, self.ends) = (0, None) } up }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stopwatch { kept: i64, since: Option<i64> }

impl Stopwatch {
    pub fn runs(&self) -> bool { self.since.is_some() }
    pub fn started(&self) -> bool { self.runs() || self.kept > 0 }
    pub fn time(&self, now: i64) -> i64 { self.kept + self.since.map_or(0, |s| (now - s).max(0)) }
    pub fn toggle(&mut self, now: i64) { if self.runs() { (self.kept, self.since) = (self.time(now), None) } else { self.since = Some(now) } }
    pub fn reset(&mut self) { *self = Self::default() }
}

/// How closely the times are looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watched { /** Nothing shows them. */ No, /** The closed notch, in minutes. */ Minutes, /** Their page, in seconds. */ Seconds }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Times { pub focus: Focus, pub watch: Stopwatch }

impl Times {
    /// How long to wait until something changes that is shown, or the time is up. Nothing runs without an end or a reader.
    pub fn wait(&self, now: i64, how: Watched) -> Option<u32> {
        // To just after the next full step on the way down.
        let down = |left: i64, step: i64| left - (left - 1).div_euclid(step) * step;
        let focus = self.focus.runs().then(|| {
            let left = self.focus.left(now).max(1);
            match how { Watched::No => left, Watched::Minutes if left > MINUTE => down(left, MINUTE), _ => down(left, 1000) }
        });
        let step = match how { Watched::No => None, Watched::Minutes => Some(MINUTE), Watched::Seconds => Some(1000) };
        // The focus timer comes first on the closed notch.
        let watch = step.filter(|_| self.watch.runs() && (how == Watched::Seconds || !self.focus.started())).map(|s| s - self.watch.time(now).rem_euclid(s));
        focus.into_iter().chain(watch).min().map(|ms| ms.clamp(1, i32::MAX as i64) as u32)
    }
    /// What the closed notch says.
    pub fn short(&self, now: i64) -> Option<Brief> {
        let f = &self.focus;
        if f.started() && !f.over() {
            let left = f.left(now);
            let paused = if f.runs() { "" } else { ", paused" };
            let n = whole(left, MINUTE);
            let of = if f.rests() { " of the break" } else { "" };
            return Some(Brief {
                text: if left > MINUTE { format!("{n} min") } else { down(left) }, said: format!("{} left{of}{paused}", if left > MINUTE { format!("{n} minutes") } else { "less than a minute".into() }),
                runs: f.runs(), name: f.name(),
                // As the text says it, so that nothing moves without it.
                part: Some(1. - if left > MINUTE { n * MINUTE } else { whole(left, 1000) * 1000 } as f32 / f.whole() as f32),
            });
        }
        self.watch.runs().then(|| { let n = self.watch.time(now) / MINUTE; Brief { text: if n == 0 { "< 1 min".into() } else { format!("{n} min") }, said: if n == 0 { "stopwatch running".into() } else { format!("stopwatch at {n} min") }, runs: true, name: "Stopwatch", part: None } })
    }
}
/// A time in a few letters, the same in words, whether it is moving, what it is, and how much of it is over if it has an end.
#[derive(Clone, Debug, PartialEq)]
pub struct Brief { pub text: String, pub said: String, pub runs: bool, pub name: &'static str, pub part: Option<f32> }
fn whole(ms: i64, step: i64) -> i64 { (ms + step - 1).div_euclid(step) }
/// Time that is left. A second that has begun counts, so it ends at 0:00 and not before.
pub fn down(ms: i64) -> String { crate::track::clock(whole(ms, 1000) * 1000) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_pauses_and_rings_once() {
        let mut f = Focus::default();
        f.set(5);
        f.toggle(1000);
        assert_eq!(f.left(61_000), 4 * MINUTE);
        f.toggle(61_000);
        assert!(!f.runs() && f.started() && f.left(999_000) == 4 * MINUTE);
        f.set(50);
        assert_eq!(f.length(), 5, "not on the way");
        f.toggle(100_000);
        assert!(!f.ring(100_000 + 4 * MINUTE - 1));
        // Also if the PC slept through it.
        assert!(f.ring(900_000_000) && !f.ring(900_000_001) && f.over());
        f.toggle(0);
        assert_eq!(f.left(0), 5 * MINUTE);
        f.reset();
        assert!(!f.started());
    }
    #[test]
    fn a_break_keeps_its_own_length() {
        let mut f = Focus::default();
        f.set(40);
        f.choose(true);
        assert_eq!((f.length(), f.rests(), f.name()), (5, true, "Break"));
        f.set(9999);
        assert_eq!(f.length(), MOST);
        f.set(0);
        f.toggle(0);
        f.choose(false);
        assert!(f.rests() && f.length() == 1, "not on the way");
        assert!(f.ring(MINUTE));
        f.choose(false);
        assert!(f.length() == 40 && !f.started());
    }
    #[test]
    fn the_stopwatch_adds_up() {
        let mut w = Stopwatch::default();
        w.toggle(10);
        w.toggle(1510);
        w.toggle(9000);
        assert_eq!(w.time(9500), 2000);
        w.reset();
        assert!(!w.started());
    }
    #[test]
    fn wakes_only_when_something_shown_changes() {
        let mut t = Times::default();
        assert_eq!(t.wait(0, Watched::Seconds), None);
        t.focus.toggle(0);
        assert_eq!([Watched::No, Watched::Minutes, Watched::Seconds].map(|h| t.wait(500, h)), [Some(25 * 60_000 - 500), Some(59_500), Some(500)]);
        // In the last minute the closed notch counts seconds.
        assert_eq!(t.wait(24 * MINUTE + 300, Watched::Minutes), Some(700));
        t.watch.toggle(0);
        assert_eq!(t.wait(24 * MINUTE - 5000, Watched::Minutes), Some(5000));
        t.focus.reset();
        assert_eq!([Watched::No, Watched::Minutes, Watched::Seconds].map(|h| t.wait(61_200, h)), [None, Some(58_800), Some(800)]);
    }
    #[test]
    fn a_waiting_notch_follows_the_clock_to_the_end() {
        let mut t = Times::default();
        t.focus.set(5);
        t.focus.toggle(0);
        let (mut now, mut turns, mut said) = (0, 0, vec![]);
        while !t.focus.ring(now) { said.push(t.short(now).unwrap().text); now += t.wait(now, Watched::Minutes).unwrap() as i64; turns += 1 }
        assert_eq!((now, turns), (5 * MINUTE, 64));
        assert_eq!(said[..6], ["5 min", "4 min", "3 min", "2 min", "1:00", "0:59"]);
        assert_eq!(said.last().unwrap(), "0:01");
        assert_eq!(t.short(now), None);
    }
}
