//! Days and months for the calendar.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day { pub year: i32, pub month: u32, pub day: u32 }

fn leap(y: i32) -> bool { y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) }
pub fn days_in(year: i32, month: u32) -> u32 { match month { 2 => 28 + leap(year) as u32, 4 | 6 | 9 | 11 => 30, _ => 31 } }

impl Day {
    /// 0 is Monday, as Windows counts.
    pub fn weekday(self) -> u32 {
        let y = if self.month < 3 { self.year - 1 } else { self.year };
        let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][(self.month as usize - 1) % 12];
        ((y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + shift + self.day as i32) - 1).rem_euclid(7) as u32
    }
    /// The first day of the month `by` months away.
    pub fn month_away(self, by: i32) -> Day {
        let n = self.year * 12 + self.month as i32 - 1 + by;
        Day { year: n.div_euclid(12), month: n.rem_euclid(12) as u32 + 1, day: 1 }
    }
    /// The month in whole weeks that start on `first`. None is before or after the month.
    pub fn weeks(self, first: u32) -> Vec<Option<u32>> {
        let before = (Day { day: 1, ..self }.weekday() + 7 - first % 7) % 7;
        let mut v: Vec<_> = (0..before).map(|_| None).chain((1..=days_in(self.year, self.month)).map(Some)).collect();
        while v.len() % 7 != 0 { v.push(None) }
        v
    }
}

/// How long ago something was, in as few letters as fit beside it.
pub fn ago(seconds: i64) -> String {
    match seconds { ..60 => "now".into(), 60..3600 => format!("{} min", seconds / 60), 3600..86_400 => format!("{} h", seconds / 3600), _ => format!("{} d", seconds / 86_400) }
}
/// The same in words.
pub fn long_ago(seconds: i64) -> String {
    let some = |n: i64, what: &str| format!("{n} {what}{} ago", if n == 1 { "" } else { "s" });
    match seconds {
        ..60 => "Just now".into(), 60..3600 => some(seconds / 60, "minute"), 3600..86_400 => some(seconds / 3600, "hour"),
        86_400..172_800 => "Yesterday".into(), 172_800..1_209_600 => some(seconds / 86_400, "day"), 1_209_600..5_184_000 => some(seconds / 604_800, "week"), _ => some(seconds / 2_592_000, "month"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn day(year: i32, month: u32, day: u32) -> Day { Day { year, month, day } }
    #[test]
    fn knows_the_day_of_the_week() {
        for (d, w) in [(day(2026, 12, 26), 5), (day(2024, 2, 29), 3), (day(2000, 1, 1), 5), (day(2027, 1, 1), 4), (day(1970, 1, 1), 3)] { assert_eq!(d.weekday(), w, "{d:?}") }
    }
    #[test]
    fn a_month_is_whole_weeks_from_any_first_day() {
        for first in 0..7 { for m in 1..=12 {
            let (d, w) = (day(2026, m, 1), day(2026, m, 1).weeks(first));
            assert_eq!(w.len() % 7, 0);
            let at = w.iter().position(|c| *c == Some(1)).unwrap();
            assert!(at < 7 && (first as usize + at) % 7 == d.weekday() as usize);
            assert_eq!(w.iter().flatten().count() as u32, days_in(2026, m));
        } }
        assert_eq!((days_in(2100, 2), days_in(2028, 2)), (28, 29));
    }
    #[test]
    fn months_cross_the_year() {
        assert_eq!(day(2026, 12, 26).month_away(1), day(2027, 1, 1));
        assert_eq!(day(2026, 1, 31).month_away(-1), day(2025, 12, 1));
        assert_eq!(day(2026, 5, 3).month_away(-29), day(2023, 12, 1));
    }
    #[test]
    fn times_in_words() {
        let said = [5, 60, 3599, 3600, 90_000, 172_800, 1_209_600, 9_000_000].map(long_ago);
        assert_eq!(said, ["Just now", "1 minute ago", "59 minutes ago", "1 hour ago", "Yesterday", "2 days ago", "2 weeks ago", "3 months ago"]);
    }
    #[test]
    fn times_are_short() { assert_eq!([-5, 59, 60, 3599, 7200, 200_000].map(ago), ["now", "now", "1 min", "59 min", "2 h", "2 d"]) }
}
