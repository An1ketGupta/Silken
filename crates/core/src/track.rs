//! Where a track is.

/// What a player said about its position, in milliseconds. `seen` is when it was true, counted from 1970.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time { pub at: i64, pub length: i64, pub seen: i64, /** Speed in thousandths. */ pub rate: i64 }

impl Time {
    /// The position now. Players report it only from time to time.
    pub fn now(&self, playing: bool, now: i64) -> i64 {
        // A clock that was put back must not make the track run backwards.
        let since = if playing { (now - self.seen).clamp(0, 86_400_000) * self.rate / 1000 } else { 0 };
        (self.at + since).clamp(0, self.length.max(0))
    }
    pub fn part(&self, playing: bool, now: i64) -> f32 { if self.length <= 0 { 0. } else { self.now(playing, now) as f32 / self.length as f32 } }
}

/// As players write it: 1:16, or 1:02:03.
pub fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_on_only_while_playing_and_never_past_the_end() {
        let t = Time { at: 60_000, length: 200_000, seen: 1_000_000, rate: 1000 };
        assert_eq!([t.now(true, 1_016_000), t.now(false, 1_016_000), t.now(true, 9_000_000), t.now(true, 0)], [76_000, 60_000, 200_000, 60_000]);
        assert_eq!(Time { rate: 1500, ..t }.now(true, 1_010_000), 75_000);
        assert_eq!((t.part(false, 0), Time::default().part(true, 5)), (0.3, 0.));
    }
    #[test]
    fn times_are_written_like_in_players() { assert_eq!([0, 76_999, 3_723_000, -5].map(clock), ["0:00", "1:16", "1:02:03", "0:00"]) }
}
