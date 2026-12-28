//! When the notch at the top of the screen opens and closes, and when it says something by itself.
use crate::agents::Agent;

/// Resting on the notch this long opens it. Passing over it on the way to a window's title bar doesn't.
pub const OPEN_AFTER: u32 = 140;
/// The same where the user sent the notch away and only the edge of the screen feels the pointer, which also goes there for other things.
pub const OPEN_HIDDEN: u32 = 500;
/// The same where it has nothing to show but the user's name, which would be gone before it is read.
pub const OPEN_NAMED: u32 = 1200;
/// Resting at the edge this long brings the hidden notch out with the name. The bar takes as long.
pub const COME_AFTER: u32 = 180;
/// A paused track stays in sight this long.
pub const LINGER: u32 = 10_000;
/// It stays this long after the pointer has left, so missing its edge isn't punished.
pub const CLOSE_AFTER: u32 = 320;
/// How long news stays.
pub const NEWS: u32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By { Pointer, Keys }

/// Decides whether the notch is open. Whoever calls it runs one timer: each answer says how long to wait before
/// calling [`Mind::due`], or None to stop waiting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mind {
    open: Option<By>, inside: bool,
    /// Something is being dragged, so the pointer may be anywhere.
    held: bool,
    /// The user sent it away while something plays. The pointer at the edge of the screen brings it back, and so does anything that opens it.
    away: bool,
    /// The pointer alone may open it.
    hover: bool,
}

impl Mind {
    pub fn is_open(&self) -> bool { self.open.is_some() }
    pub fn is_away(&self) -> bool { self.away }
    pub fn inside(&self) -> bool { self.inside }
    /// It has the keyboard, and gives it back when it closes.
    pub fn has_keys(&self) -> bool { self.open == Some(By::Keys) }
    /// The pointer came in. `hover` is the user's choice that this is enough to open it.
    pub fn enter(&mut self, hover: bool) -> Option<u32> { (self.inside, self.hover) = (true, hover); ((hover || self.away) && self.open.is_none()).then_some(OPEN_AFTER) }
    pub fn leave(&mut self) -> Option<u32> { self.inside = false; self.wait() }
    pub fn hold(&mut self, on: bool) -> Option<u32> { self.held = on; self.wait() }
    fn wait(&self) -> Option<u32> { (self.open == Some(By::Pointer) && !self.inside && !self.held).then_some(CLOSE_AFTER) }
    /// The time is up.
    pub fn due(&mut self) {
        match self.open {
            None if self.inside => { if self.hover { self.open = Some(By::Pointer) } self.away = false }
            Some(By::Pointer) if !self.inside && !self.held => self.open = None,
            _ => {}
        }
    }
    pub fn press(&mut self) { self.away = false; if self.open.is_none() { self.open = Some(By::Pointer) } }
    /// The shortcut opens it for the keyboard, and closes it again.
    pub fn toggle(&mut self) { self.away = false; self.open = if self.open == Some(By::Keys) { None } else { Some(By::Keys) } }
    pub fn close(&mut self) { (self.open, self.held) = (None, false) }
    /// Closes, and stays out of sight. The pointer has to come again, as the notch is gone from under it.
    pub fn hide(&mut self) { *self = Self { away: true, ..Self::default() } }
    pub fn back(&mut self) { self.away = false }
    /// Closed, and no pointer near. Sent away, it stays away.
    pub fn forget(&mut self) { *self = Self { away: self.away, ..Self::default() } }
}

/// Something the notch says for a moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News { Charging(u8), Low(u8), /** Headphones took over the sound. */ Headphones(String), /** A new screenshot, which can be dragged away at once. */ Shot, /** A new file in the folder for downloads, which can be dragged away, too. */ Download, /** The focus timer of so many minutes ran out, or a break if so. */ Time(i64, bool), /** The user picked a text, and it is on the clipboard now. */ Copied, /** Files were packed into an archive, or couldn't be. */ Packed(bool), /** An agent asks for something in this project. */ Waits(Agent, String), /** It is done after a long turn. */ Finished(Agent, String), /** This app flashes, as it wants to be looked at. */ Attention(String) }
impl News {
    /// How long it stays.
    pub fn time(&self) -> u32 { match self { News::Shot | News::Download => NEWS + 2000, News::Time(..) | News::Waits(..) => 10_000, News::Attention(_) => 8000, News::Finished(..) => NEWS + 2000, News::Copied => 1500, _ => NEWS } }
    /// The user asked for it, so it isn't one of those that can be turned off.
    pub fn asked_for(&self) -> bool { matches!(self, News::Time(..) | News::Copied | News::Packed(_) | News::Waits(..) | News::Finished(..)) }
}

/// What to call someone whose full name or account this is: the first name, which a comma puts last. Many type their account in small letters.
pub fn first_name(person: &str) -> String {
    let first = person.split_once(',').map(|p| p.1).filter(|p| !p.trim().is_empty()).unwrap_or(person);
    let mut c = first.split_whitespace().next().unwrap_or_default().trim_matches(',').chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The battery is worth a word at these.
const LOW: [u8; 3] = [20, 10, 5];

/// What changed about the battery that the user wants to know. Percent, and whether it is plugged in.
pub fn power(was: (u8, bool), now: (u8, bool)) -> Option<News> {
    if now.1 { return (!was.1).then_some(News::Charging(now.0)) }
    // Pulling the plug below a mark counts as reaching it.
    let from = if was.1 { 100 } else { was.0 };
    LOW.iter().any(|l| from > *l && now.0 <= *l).then_some(News::Low(now.0))
}

/// The most room for the closed notch on an edge that is `wide` long, where the bar leaves it what is between `from` and `to`.
/// In the middle of the screen it stays exactly there, so the nearer neighbour decides. Anywhere else (`at`) it can make way.
pub fn room(at: Option<f32>, wide: f32, [from, to]: [f32; 2]) -> f32 { match at { None => 2. * (wide / 2. - from).min(to - wide / 2.), Some(_) => to - from }.max(0.) }

/// Where the middle of the notch goes, which reaches `half` to both sides. `at` is where the user put it, as a part of the
/// edge. It never goes further than its room.
pub fn place(at: Option<f32>, wide: f32, [from, to]: [f32; 2], half: f32) -> f32 {
    let Some(at) = at else { return wide / 2. };
    let (least, most) = (from + half, to - half);
    if least > most { (from + to) / 2. } else { (at * wide).clamp(least, most) }
}
/// What to remember when the user moves its middle to `x`. As `near` as this to the middle of the screen counts as there.
pub fn put(x: f32, wide: f32, near: f32) -> Option<f32> { ((x - wide / 2.).abs() > near && wide > 0.).then(|| (x / wide).clamp(0., 1.)) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resting_opens_and_passing_does_not() {
        let mut m = Mind::default();
        assert_eq!(m.enter(true), Some(OPEN_AFTER));
        assert_eq!(m.leave(), None);
        m.due();
        assert!(!m.is_open());
        m.enter(true);
        m.due();
        assert!(m.is_open() && !m.has_keys());
        assert_eq!(m.leave(), Some(CLOSE_AFTER));
        // Back in time, so it stays.
        assert_eq!(m.enter(true), None);
        m.due();
        assert!(m.is_open());
        m.leave();
        m.due();
        assert!(!m.is_open());
    }
    #[test]
    fn without_hover_it_takes_a_click() {
        let mut m = Mind::default();
        assert_eq!(m.enter(false), None);
        assert!(!m.is_open());
        m.press();
        assert!(m.is_open());
        assert_eq!(m.leave(), Some(CLOSE_AFTER));
    }
    #[test]
    fn the_pointer_does_not_close_what_the_keyboard_opened() {
        let mut m = Mind::default();
        m.toggle();
        assert!(m.has_keys());
        assert_eq!((m.enter(true), m.leave()), (None, None));
        m.due();
        assert!(m.is_open());
        m.toggle();
        assert!(!m.is_open());
        // Opened by the pointer, the shortcut hands it to the keyboard first.
        m.press();
        m.toggle();
        assert!(m.has_keys());
    }
    #[test]
    fn sent_away_it_comes_back_for_the_pointer() {
        let mut m = Mind::default();
        m.enter(true);
        m.due();
        m.hide();
        assert!(m.is_away() && !m.is_open() && !m.inside());
        // Neither passing along the edge nor an app in full screen brings it back.
        assert_eq!((m.enter(true), m.leave()), (Some(OPEN_AFTER), None));
        m.due();
        m.forget();
        assert!(m.is_away());
        m.enter(true);
        m.due();
        assert!(m.is_open() && !m.is_away());
        // Then it is as before.
        m.leave();
        m.due();
        assert!(!m.is_open() && !m.is_away());
    }
    #[test]
    fn without_hover_it_comes_back_closed() {
        let mut m = Mind::default();
        m.press();
        m.hide();
        assert_eq!(m.enter(false), Some(OPEN_AFTER));
        m.due();
        assert!(!m.is_open() && !m.is_away());
        for f in [Mind::press, Mind::toggle] { m.hide(); f(&mut m); assert!(m.is_open() && !m.is_away()) }
    }
    #[test]
    fn dragging_a_slider_outside_keeps_it_open() {
        let mut m = Mind::default();
        m.enter(true);
        m.press();
        assert_eq!(m.hold(true), None);
        assert_eq!(m.leave(), None);
        m.due();
        assert!(m.is_open());
        assert_eq!(m.hold(false), Some(CLOSE_AFTER));
        m.due();
        assert!(!m.is_open());
    }
    #[test]
    fn the_battery_speaks_once_at_each_mark() {
        assert_eq!(power((64, false), (64, true)), Some(News::Charging(64)));
        assert_eq!(power((64, true), (65, true)), None);
        assert_eq!(power((64, true), (64, false)), None);
        assert_eq!([(21, 20), (20, 19), (12, 9), (6, 5), (5, 4)].map(|(a, b)| power((a, false), (b, false))), [Some(News::Low(20)), None, Some(News::Low(9)), Some(News::Low(5)), None]);
        assert_eq!(power((15, true), (15, false)), Some(News::Low(15)));
    }
    #[test]
    fn it_calls_people_by_their_first_name() {
        for (all, first) in [("ada lovelace", "Ada"), ("Lovelace, Ada", "Ada"), ("Ada", "Ada"), ("Ada,", "Ada"), ("élise", "Élise"), ("王小明", "王小明"), ("  ", ""), ("", ""), (",", "")] { assert_eq!(first_name(all), first, "{all}") }
    }
    #[test]
    fn the_nearer_neighbour_limits_the_width_in_the_middle() {
        assert_eq!(room(None, 1000., [210., 890.]), 580.);
        assert_eq!(room(None, 1000., [110., 640.]), 280.);
        assert_eq!(room(None, 1000., [610., 890.]), 0.);
        assert_eq!([0., 0.5, 1.].map(|at| room(Some(at), 1000., [110., 640.])), [530.; 3], "elsewhere it makes way");
    }
    #[test]
    fn it_can_be_moved_as_far_as_the_bar_leaves_room() {
        let free = [200., 700.];
        assert_eq!(place(None, 1000., free, 50.), 500.);
        assert_eq!([0., 0.3, 0.6, 1.].map(|at| place(Some(at), 1000., free, 50.)), [250., 300., 600., 650.]);
        assert_eq!(place(Some(0.), 1000., free, 300.), 450., "wider than its room");
        // Without a bar, or open, it has the whole edge.
        assert_eq!([0., 1.].map(|at| place(Some(at), 1000., [0., 1000.], 300.)), [300., 700.]);
    }
    #[test]
    fn near_the_middle_it_goes_back_there() {
        assert_eq!([488., 500., 512.].map(|x| put(x, 1000., 12.)), [None; 3]);
        assert_eq!([-40., 250., 513., 1200.].map(|x| put(x, 1000., 12.)), [Some(0.), Some(0.25), Some(0.513), Some(1.)]);
        assert_eq!(put(5., 0., 12.), None);
    }
}
