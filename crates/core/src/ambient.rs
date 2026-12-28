//! When the ambient screen comes, how it looks at this hour, and what sends it away.
use crate::settings::{Ambient, Layout};

/// What to do once the timer for idling is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next { Show, /** Look again after so many milliseconds. */ Wait(u32) }

const MINUTE: u32 = 60_000;

/// `idle` is how long nobody has used the PC, in milliseconds. `busy` says that something else needs the screen, such as
/// a video, a call or a fullscreen app.
pub fn next(idle: u32, minutes: u32, busy: bool) -> Next {
    let after = minutes.saturating_mul(MINUTE);
    // A little later than it is up, so that rounding doesn't make it look twice.
    if idle < after { Next::Wait((after - idle).saturating_add(50)) } else if busy { Next::Wait(MINUTE) } else { Next::Show }
}

/// The layout at this hour. Late in the evening and at night it can be the dark one.
pub fn layout(set: &Ambient, hour: u32) -> Layout { if set.night && !(7..22).contains(&hour) { Layout::Night } else { set.layout } }

/// The time without AM or PM, which would be too much at this size.
pub fn digits(time: &str) -> String { time.split_whitespace().find(|w| w.contains(|c: char| c.is_ascii_digit())).unwrap_or(time).into() }

/// Whether the pointer has really been moved, and the table wasn't only bumped into.
pub fn woke(from: (i32, i32), to: (i32, i32), scale: f32) -> bool { let far = |a: i32, b: i32| (a - b).abs() as f32; far(from.0, to.0).max(far(from.1, to.1)) > 8. * scale }

/// Where everything is drawn at this minute, away from its usual place. It wanders a little, so that nothing burns into the screen.
pub fn wander(minute: u32) -> [f32; 2] {
    let turn = |every: u32| { let n = minute % (2 * every); (if n < every { n } else { 2 * every - n }) as f32 / every as f32 - 0.5 };
    [turn(7) * 16., turn(11) * 12.]
}

/// Why it might never be seen: Windows turns the screens off after `off` seconds, or never.
pub fn too_late(set: &Ambient, off: Option<u32>) -> bool { off.is_some_and(|s| s <= set.after * 60) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_when_the_time_is_up_and_nothing_needs_the_screen() {
        assert_eq!(next(0, 3, false), Next::Wait(180_050));
        assert_eq!(next(179_999, 3, true), Next::Wait(51));
        assert_eq!([next(180_000, 3, false), next(180_000, 3, true)], [Next::Show, Next::Wait(60_000)]);
        assert_eq!(next(0, u32::MAX, false), Next::Wait(u32::MAX));
    }
    #[test]
    fn is_dark_at_night_if_wanted() {
        let of = |night, hour| layout(&Ambient { night, layout: Layout::Board, ..Default::default() }, hour);
        assert_eq!([of(true, 21), of(true, 22), of(true, 0), of(true, 6), of(true, 7), of(false, 23)], [Layout::Board, Layout::Night, Layout::Night, Layout::Night, Layout::Board, Layout::Board]);
    }
    #[test]
    fn a_bump_does_not_send_it_away() { assert_eq!([woke((5, 5), (9, 1), 1.), woke((5, 5), (5, 14), 1.), woke((5, 5), (5, 14), 1.5), woke((-9, 0), (9, 0), 1.)], [false, true, false, true]) }
    #[test]
    fn the_clock_is_only_digits() { assert_eq!(["9:41 AM", "21:41", "\u{C624}\u{C804} 9:41", "9.41", ""].map(digits), ["9:41", "21:41", "9:41", "9.41", ""]) }
    #[test]
    fn wanders_slowly_and_not_far() {
        for m in 0..1440 {
            let ([x, y], [u, v]) = (wander(m), wander(m + 1));
            assert!(x.abs() <= 8. && y.abs() <= 6. && (x - u).abs() < 3. && (y - v).abs() < 3. && (x, y) != (u, v), "{m}");
        }
    }
    #[test]
    fn says_when_the_screen_is_off_before() {
        let set = Ambient { after: 5, ..Default::default() };
        assert_eq!([None, Some(180), Some(300), Some(301)].map(|s| too_late(&set, s)), [false, true, true, false]);
    }
}
