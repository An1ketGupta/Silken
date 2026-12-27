//! What the keys mean that open Windows' own Start and Search.
//!
//! The Windows key by itself is told from a combination such as Win+E without knowing which other key it was. The state of a key is what Windows' `GetAsyncKeyState` says: below zero while the key is down, and with the lowest bit set
//! if it went down since the last look. Every look makes Windows forget that bit.

/// What became of a press of the Windows key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press { Held, Alone, Combined }

/// The first look, when we hear of the press, at the states of all other keys. True if one of them is already down.
/// That key may be up again at the next look, which then knows nothing of it. So this look must count.
/// Only keys that are down do, because the lowest bit can still be from what was typed before.
pub fn joined(others: impl Iterator<Item = i16>) -> bool { others.filter(|s| *s < 0).count() > 0 }

/// Every later look, with whether the Windows key is still down.
pub fn look(others: impl Iterator<Item = i16>, down: bool) -> Press {
    // Counts instead of stopping at the first, so that every key is asked.
    if others.filter(|s| *s != 0).count() > 0 { Press::Combined } else if down { Press::Held } else { Press::Alone }
}

/// Whether Windows' own in front is Start. It gives Search the keyboard for both, and announces Start late if that was
/// open a moment ago. But what closed our Start can only be Search if the Windows key was pressed, as for Win+S.
/// `windows_key` says whether it was since ours opened, or nothing if we can't know.
pub fn is_start(announced: bool, closed_ours: bool, windows_key: Option<bool>) -> bool { announced || closed_ours && windows_key == Some(false) }

/// When our Start or launcher closed because something else came to the front, in milliseconds. The key that opens
/// Windows' own also closes ours, so what comes up right after that must not open ours again.
#[derive(Default)]
pub struct Left { at: Option<u64>, held: bool }
impl Left {
    /// For this long, Windows' own is what closed ours.
    const SURE: u64 = 400;
    /// For this long, it still is if it has been in front without a break. Windows may announce it only now.
    const LATE: u64 = 1500;
    pub fn at(now: u64) -> Self { Self { at: Some(now), held: false } }
    /// Call with whether Windows' own is in front, whenever that may have changed.
    pub fn front(&mut self, now: u64, theirs: bool) { self.held = theirs && (self.held || self.within(now, Self::SURE)) }
    pub fn just(&self, now: u64) -> bool { self.within(now, if self.held { Self::LATE } else { Self::SURE }) }
    fn within(&self, now: u64, ms: u64) -> bool { self.at.is_some_and(|t| now < t + ms) }
}

/// When ours opened in place of Windows' own, in milliseconds. While that closes, Windows sometimes brings the app from
/// before to the front a moment after ours took the keyboard. Nobody asked for that, so ours may take it back, once.
#[derive(Default)]
pub struct Instead(Option<u64>);
impl Instead {
    const SOON: u64 = 300;
    pub fn at(now: u64) -> Self { Self(Some(now)) }
    /// Whether losing the keyboard now is Windows' doing. `app` says that the app from before has it, or nothing yet.
    pub fn retake(&mut self, now: u64, app: bool) -> bool { self.0.take().is_some_and(|t| app && now < t + Self::SOON) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A key as Windows remembers it.
    #[derive(Default)]
    struct Key { down: Cell<bool>, pressed: Cell<bool> }
    impl Key {
        fn press(&self) { self.down.set(true); self.pressed.set(true) }
        fn let_go(&self) { self.down.set(false) }
        fn ask(&self) -> i16 { (if self.down.get() { i16::MIN } else { 0 }) | self.pressed.take() as i16 }
    }
    fn ask(keys: &[Key]) -> impl Iterator<Item = i16> { keys.iter().map(Key::ask) }

    #[test]
    fn by_itself_it_counts_once_it_comes_up() {
        let keys = [Key::default(), Key::default()];
        assert!(!joined(ask(&keys)));
        assert_eq!(look(ask(&keys), true), Press::Held);
        assert_eq!(look(ask(&keys), false), Press::Alone);
    }

    #[test]
    fn what_was_typed_before_does_not_count() {
        let keys = [Key::default(), Key::default()];
        for k in &keys { k.press(); k.let_go() }
        assert!(!joined(ask(&keys)));
        assert_eq!(look(ask(&keys), false), Press::Alone);
    }

    #[test]
    fn a_key_that_was_down_at_the_first_look_only_is_a_combination() {
        let keys = [Key::default(), Key::default()];
        keys[1].press();
        assert!(joined(ask(&keys)));
        // This is what went wrong: both are up again, and the next look alone can't tell.
        keys[1].let_go();
        assert_eq!(look(ask(&keys), false), Press::Alone);
    }

    #[test]
    fn a_short_press_between_two_looks_is_a_combination() {
        let keys = [Key::default(), Key::default()];
        assert!(!joined(ask(&keys)));
        keys[0].press();
        keys[0].let_go();
        assert_eq!(look(ask(&keys), false), Press::Combined);
    }

    #[test]
    fn what_closed_our_start_is_start_unless_the_windows_key_was_pressed() {
        assert!(is_start(true, false, None));
        // Ctrl+Esc, before Windows has announced its own.
        assert!(is_start(false, true, Some(false)));
        // Win+S, and a key that another app has taken.
        assert!(!is_start(false, true, Some(true)));
        assert!(!is_start(false, true, None));
        assert!(!is_start(false, false, Some(false)));
    }

    #[test]
    fn a_late_announcement_is_no_new_request() {
        let mut left = Left::at(10_000);
        for now in [10_010, 10_100, 10_310, 10_450, 11_499] {
            left.front(now, true);
            assert!(left.just(now), "at {now}");
        }
        assert!(!left.just(11_500));
    }

    #[test]
    fn once_theirs_was_gone_it_is_a_new_request() {
        let mut left = Left::at(10_000);
        left.front(10_010, true);
        left.front(10_040, false);
        assert!(left.just(10_399));
        left.front(10_600, true);
        assert!(!left.just(10_600));
    }

    #[test]
    fn a_click_elsewhere_does_not_hold_back_the_next_request() {
        let mut left = Left::at(10_000);
        left.front(10_010, false);
        left.front(10_700, true);
        assert!(!left.just(10_700));
        assert!(!Left::default().just(10));
    }

    #[test]
    fn the_keyboard_is_taken_back_once_and_only_right_after_opening() {
        let mut i = Instead::at(10_000);
        assert!(i.retake(10_042, true));
        assert!(!i.retake(10_050, true));
        assert!(!Instead::at(10_000).retake(10_300, true));
        // Something else came to the front, such as Windows' Search once more.
        assert!(!Instead::at(10_000).retake(10_042, false));
        // Opened with its own shortcut.
        assert!(!Instead::default().retake(10, true));
    }

    #[test]
    fn every_key_is_asked_at_every_look() {
        let keys = [Key::default(), Key::default()];
        for first in [true, false] {
            for k in &keys { k.press() }
            if first { joined(ask(&keys)); } else { look(ask(&keys), true); }
            for k in &keys { k.let_go() }
            assert!(keys.iter().all(|k| !k.pressed.get()));
        }
    }
}
