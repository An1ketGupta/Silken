//! Notices when the app keeps crashing. Every start is noted, and a proper exit removes the note.
use serde::{Deserialize, Serialize};

const CRASHES: usize = 3;
/// In seconds.
const WITHIN: u64 = 5 * 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Runs { /** When each run that hasn't ended properly started, in seconds since 1970. */ pub open: Vec<u64> }

impl Runs {
    /// Notes a start. True if this one should only show Settings.
    pub fn begin(&mut self, now: u64) -> bool {
        // The clock may have been set back.
        self.open.retain(|t| *t <= now && now - t < WITHIN);
        let safe = self.open.len() >= CRASHES;
        self.open.push(now);
        safe
    }
    /// Forgets everything, as this run went well.
    pub fn end(&mut self) { self.open.clear() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_fourth_start_after_three_crashes_is_safe() {
        let mut r = Runs::default();
        assert_eq!([1000, 1010, 1020, 1030].map(|t| r.begin(t)), [false, false, false, true]);
        // Leaving safe mode properly gives a normal start.
        r.end();
        assert!(!r.begin(1040));
    }
    #[test]
    fn crashes_far_apart_or_in_the_future_do_not_count() {
        let mut r = Runs::default();
        assert_eq!([1000, 1200, 1290, 1301].map(|t| r.begin(t)), [false; 4]);
        let mut r = Runs { open: vec![9000, 9001, 9002] };
        assert!(!r.begin(1000));
    }
}
