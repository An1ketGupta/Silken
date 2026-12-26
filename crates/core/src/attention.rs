//! Which windows asked to be looked at and haven't been since.
use crate::apps::{Handle, Window};

#[derive(Debug, Default)]
pub struct Waiting(Vec<Handle>);

impl Waiting {
    /// A window flashes. Windows says so at every blink; returns whether this is the first.
    pub fn ask(&mut self, window: Handle, front: Handle) -> bool {
        // Whoever is in front has the user's attention already.
        let new = window != front && !self.0.contains(&window);
        if new { self.0.push(window) }
        new
    }
    /// Forgets the window that is in front now.
    pub fn seen(&mut self, front: Handle) { self.0.retain(|w| *w != front) }
    /// Forgets windows that are gone.
    pub fn keep(&mut self, open: &[Window]) { self.0.retain(|w| open.iter().any(|o| o.handle == *w)) }
    /// Which of these windows has waited longest.
    pub fn among(&self, windows: &[Handle]) -> Option<Handle> { self.0.iter().copied().find(|w| windows.contains(w)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(handle: Handle) -> Window { Window { handle, title: String::new(), app: Default::default(), minimized: false } }

    #[test]
    fn asks_once_until_seen() {
        let mut w = Waiting::default();
        assert!(w.ask(1, 9) && !w.ask(1, 9) && w.ask(2, 9));
        assert_eq!((w.among(&[2, 1]), w.among(&[3])), (Some(1), None));
        w.seen(1);
        assert_eq!(w.among(&[1, 2]), Some(2));
        assert!(w.ask(1, 9), "it may ask again later");
    }
    #[test]
    fn the_window_in_front_never_waits() {
        let mut w = Waiting::default();
        assert!(!w.ask(9, 9) && w.among(&[9]).is_none());
    }
    #[test]
    fn closed_windows_stop_waiting() {
        let mut w = Waiting::default();
        w.ask(1, 0); w.ask(2, 0);
        w.keep(&[win(2)]);
        assert_eq!((w.among(&[1]), w.among(&[2])), (None, Some(2)));
    }
}
