//! The rules of the trial and the licence. Times are seconds since 1970.
use serde::{Deserialize, Serialize};

const DAY: u64 = 86_400;
pub const TRIAL_DAYS: u64 = 7;
/// With this many days left, there is one reminder.
const REMIND: u64 = 2;
/// How often a licence is checked for a refund, when the PC is online.
const CHECK: u64 = 30 * DAY;
/// A refusal must be repeated after this long before it counts, so one mistake at the shop locks nobody out.
const DOUBT: u64 = 3 * DAY;
/// No more than one question to the shop in this time, however often the PC wakes up.
const PAUSE: u64 = 6 * 3600;

/// What is kept on this PC, in `licence.bin`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub started: u64,
    /// Whether the trial has begun. It waits until there is something to buy, so testers of a free version get all of it.
    pub begun: bool,
    pub reminded: bool,
    /// The window about the end of the trial has been seen.
    pub told: bool,
    /// The licence was refunded or withdrawn, which also ends the trial.
    pub withdrawn: bool,
    /// Random, and tells the shop nothing about this PC.
    pub device: String,
    pub key: Option<Key>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    pub key: String,
    /// The shop's name for this activation, needed to undo it.
    pub instance: String,
    /// When the shop last accepted it.
    pub checked: u64,
    /// When the shop first refused it, or 0.
    pub refused: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    /// Nothing is for sale yet, so there is no limit.
    #[default]
    Test,
    /// Days left, counting today.
    Trial(u32),
    Paid,
    TrialOver,
    Withdrawn,
}
impl Stand { pub fn ended(self) -> bool { matches!(self, Self::TrialOver | Self::Withdrawn) } }

/// What the shop said about a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// Activated, and called this by the shop.
    Activated { key: String, instance: String },
    Unknown,
    /// It is in use on another PC.
    InUse,
    /// Refunded or disabled.
    Refused,
    /// It belongs to another product.
    Foreign,
    Valid,
    Deactivated,
    /// No internet, or no sensible answer.
    Unreachable,
}

/// Which question a reply belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask { Activate, Check, Deactivate }

impl Record {
    pub fn new(now: u64, device: String) -> Self { Self { started: now, device, ..Self::default() } }

    /// Begins the trial at the first start of a version that is for sale. Returns whether it did.
    pub fn begin(&mut self, now: u64, sold: bool) -> bool {
        let first = sold && !self.begun;
        if first { (self.started, self.begun) = (now, true) }
        first
    }

    /// A clock that was set back only makes the trial longer.
    fn days_used(&self, now: u64) -> u64 { now.saturating_sub(self.started) / DAY }

    pub fn stand(&self, now: u64, sold: bool) -> Stand {
        if self.key.is_some() { return Stand::Paid }
        if !sold { return Stand::Test }
        if self.withdrawn { return Stand::Withdrawn }
        match TRIAL_DAYS.saturating_sub(self.days_used(now)) { 0 => Stand::TrialOver, n => Stand::Trial(n as u32) }
    }

    /// Whether to remind now. Says yes only once.
    pub fn remind(&mut self, now: u64, sold: bool) -> bool {
        let due = !self.reminded && matches!(self.stand(now, sold), Stand::Trial(n) if n as u64 <= REMIND);
        self.reminded |= due;
        due
    }

    /// Seconds until the next day of the trial begins, if one is running.
    pub fn next(&self, now: u64, sold: bool) -> Option<u64> {
        matches!(self.stand(now, sold), Stand::Trial(_)).then(|| match now.checked_sub(self.started) { Some(t) => DAY - t % DAY, None => DAY })
    }

    /// Whether to ask the shop if the key is still good. `asked` is when it was last asked.
    pub fn due(&self, now: u64, asked: u64) -> bool {
        let Some(k) = &self.key else { return false };
        // A clock that jumped far ahead and back would otherwise stop the checks for good.
        let since = |t: u64| if t > now + DAY { u64::MAX } else { now.saturating_sub(t) };
        since(asked) >= PAUSE && if k.refused > 0 { since(k.refused) >= DOUBT } else { since(k.checked) >= CHECK }
    }

    /// Takes in what the shop said, and returns what to tell the user, if anything.
    pub fn answer(&mut self, ask: Ask, reply: Reply, now: u64) -> Option<&'static str> {
        match (ask, reply) {
            (Ask::Activate, Reply::Activated { key, instance }) => {
                self.key = Some(Key { key, instance, checked: now, refused: 0 });
                (self.withdrawn, self.told) = (false, false);
                None
            }
            (Ask::Activate, Reply::Unknown) => Some("The shop doesn't know this key. Copy it from your email again, all of it."),
            (Ask::Activate, Reply::InUse) => Some("This key is in use on another PC. Deactivate it there first. If you no longer have that PC, write to support."),
            (Ask::Activate, Reply::Refused) => Some("This key was refunded or turned off, so it can't be used."),
            (Ask::Activate, Reply::Foreign) => Some("This key is for a different product."),
            (Ask::Activate, _) => Some("The shop could not be reached. Check your internet connection and try again."),

            (Ask::Check, Reply::Valid) => { if let Some(k) = &mut self.key { (k.checked, k.refused) = (now, 0) } None }
            (Ask::Check, Reply::Refused | Reply::Unknown | Reply::Foreign) => {
                let k = self.key.as_mut()?;
                if k.refused == 0 || k.refused > now { k.refused = now } else if now - k.refused >= DOUBT { (self.key, self.withdrawn) = (None, true) }
                None
            }
            // Being offline never costs anyone their licence.
            (Ask::Check, _) => None,

            // The shop no longer knows this activation, so there is nothing left to undo.
            (Ask::Deactivate, Reply::Deactivated | Reply::Unknown | Reply::Refused) => { self.key = None; None }
            (Ask::Deactivate, _) => Some("The shop could not be reached, so the licence is still active on this PC. Try again when you are online."),
        }
    }
}

/// What Settings shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub stand: Stand,
    /// Waiting for the shop.
    pub busy: bool,
    pub message: String,
    /// The end of the key, enough to recognise it by.
    pub key: String,
}

/// The last few characters of a key.
pub fn tail(key: &str) -> String {
    let n = key.chars().count();
    if n <= 8 { return key.into() }
    format!("…{}", key.chars().skip(n - 6).collect::<String>())
}

/// Takes a key as people paste it: with spaces, line breaks or quotes around it. None if it can't be one.
pub fn tidy_key(s: &str) -> Option<String> {
    let k: String = s.trim_matches(|c: char| c.is_whitespace() || "\"'“”.,;".contains(c)).chars().filter(|c| !c.is_whitespace()).collect();
    ((8..=100).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: u64 = 1_800_000_000;
    fn paid() -> Record {
        let mut r = Record::new(T, "d".into());
        assert_eq!(r.answer(Ask::Activate, Reply::Activated { key: "KEY-12345".into(), instance: "lki_1".into() }, T), None);
        r
    }

    #[test]
    fn the_trial_lasts_seven_days_and_reminds_once() {
        let mut r = Record::new(T, String::new());
        assert_eq!(r.stand(T, true), Stand::Trial(7));
        assert!(!r.remind(T + 5 * DAY - 1, true));
        assert_eq!(r.stand(T + 5 * DAY, true), Stand::Trial(2));
        assert!(r.remind(T + 5 * DAY, true) && !r.remind(T + 6 * DAY, true));
        assert_eq!(r.stand(T + 7 * DAY - 1, true), Stand::Trial(1));
        assert_eq!(r.stand(T + 7 * DAY, true), Stand::TrialOver);
        assert!(r.stand(T + 7 * DAY, true).ended() && !Record::new(T, String::new()).remind(T + 7 * DAY, true));
    }
    #[test]
    fn nothing_ends_while_nothing_is_sold() {
        let mut r = Record::new(T, String::new());
        assert_eq!(r.stand(T + 900 * DAY, false), Stand::Test);
        assert!(!r.remind(T + 6 * DAY, false) && r.next(T, false).is_none());
    }
    #[test]
    fn testers_of_a_free_version_still_get_a_whole_trial() {
        let mut r = Record::new(T, String::new());
        assert!(!r.begin(T + DAY, false));
        let sale = T + 200 * DAY;
        assert!(r.begin(sale, true));
        assert_eq!(r.stand(sale, true), Stand::Trial(7));
        // Only once, so starting again doesn't make it longer.
        assert!(!r.begin(sale + 3 * DAY, true));
        assert_eq!((r.stand(sale + 3 * DAY, true), r.stand(sale + 7 * DAY, true)), (Stand::Trial(4), Stand::TrialOver));
    }
    #[test]
    fn wakes_up_for_each_new_day() {
        let r = Record::new(T, String::new());
        assert_eq!((r.next(T, true), r.next(T + DAY - 5, true), r.next(T + 6 * DAY + 10, true), r.next(T + 7 * DAY, true)), (Some(DAY), Some(5), Some(DAY - 10), None));
        assert_eq!((r.next(T - 99, true), r.stand(T - 99, true)), (Some(DAY), Stand::Trial(7)));
    }
    #[test]
    fn a_licence_outlives_the_trial_and_months_offline() {
        let mut r = paid();
        for n in 1..40 { assert_eq!(r.answer(Ask::Check, Reply::Unreachable, T + n * CHECK), None) }
        assert_eq!(r.stand(T + 40 * CHECK, true), Stand::Paid);
    }
    #[test]
    fn asks_about_once_a_month_and_not_on_every_wake() {
        let r = paid();
        assert!(!r.due(T + CHECK - 1, 0) && r.due(T + CHECK, 0));
        assert!(!r.due(T + CHECK + 60, T + CHECK) && r.due(T + CHECK + PAUSE, T + CHECK));
        assert!(!Record::new(T, String::new()).due(T + CHECK, 0));
        // The clock was years ahead when it was last checked.
        let mut far = paid();
        far.key.as_mut().unwrap().checked = T + 9000 * DAY;
        assert!(far.due(T, 0));
    }
    #[test]
    fn a_refund_ends_the_licence_after_a_second_look() {
        let mut r = paid();
        let first = T + CHECK;
        r.answer(Ask::Check, Reply::Refused, first);
        assert_eq!(r.stand(first, true), Stand::Paid);
        assert!(!r.due(first + DAY, first) && r.due(first + DOUBT, first));
        // Asked again too early, it still doesn't count.
        r.answer(Ask::Check, Reply::Refused, first + DAY);
        assert_eq!(r.stand(first, true), Stand::Paid);
        let mut well = r.clone();
        well.answer(Ask::Check, Reply::Valid, first + DOUBT);
        assert_eq!((well.stand(first, true), well.key.as_ref().unwrap().refused), (Stand::Paid, 0));
        r.answer(Ask::Check, Reply::Refused, first + DOUBT);
        assert_eq!(r.stand(first + DOUBT, true), Stand::Withdrawn);
        // Buying again makes everything right.
        r.answer(Ask::Activate, Reply::Activated { key: "NEW-KEY-1".into(), instance: "lki_2".into() }, first + 9 * DAY);
        assert_eq!(r.stand(first + 9 * DAY, true), Stand::Paid);
    }
    #[test]
    fn a_key_that_fails_changes_nothing_and_says_why() {
        for reply in [Reply::Unknown, Reply::InUse, Reply::Refused, Reply::Foreign, Reply::Unreachable] {
            let (mut r, mut p) = (Record::new(T, String::new()), paid());
            assert!(r.answer(Ask::Activate, reply.clone(), T).is_some() && r == Record::new(T, String::new()));
            // Trying another key never costs the one that works.
            p.answer(Ask::Activate, reply, T);
            assert_eq!(p, paid());
        }
    }
    #[test]
    fn deactivating_needs_the_shop_and_returns_to_the_trial() {
        let mut r = paid();
        assert!(r.answer(Ask::Deactivate, Reply::Unreachable, T).is_some() && r.key.is_some());
        assert_eq!(r.answer(Ask::Deactivate, Reply::Deactivated, T), None);
        assert_eq!((r.stand(T + DAY, true), r.stand(T + 8 * DAY, true)), (Stand::Trial(6), Stand::TrialOver));
    }
    #[test]
    fn keys_are_taken_as_people_paste_them() {
        assert_eq!(tidy_key(" \"2b1f8e2d-c41e-4e8f-b2d3\r\n-d9fd61c38f43\" ").as_deref(), Some("2b1f8e2d-c41e-4e8f-b2d3-d9fd61c38f43"));
        for bad in ["", "short", "someone@example.com", "käse-käse-käse", "a/b?c=d&e=f"] { assert_eq!(tidy_key(bad), None, "{bad}") }
        assert_eq!((tail("2b1f8e2d-c41e-d9fd61c38f43").as_str(), tail("abc").as_str()), ("…c38f43", "abc"));
    }
}
