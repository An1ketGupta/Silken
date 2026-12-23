//! Tells a real fullscreen app from a merely maximised window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self { Self { left, top, right, bottom } }
    pub fn width(&self) -> i32 { self.right - self.left }
    pub fn height(&self) -> i32 { self.bottom - self.top }
    pub fn contains(&self, x: i32, y: i32) -> bool { x >= self.left && x < self.right && y >= self.top && y < self.bottom }
    pub fn covers(&self, o: &Rect) -> bool { self.left <= o.left && self.top <= o.top && self.right >= o.right && self.bottom >= o.bottom }
}

/// Without a reserved taskbar, a maximised window also covers the whole monitor.
/// It keeps its caption, though, and a fullscreen one doesn't.
pub fn is_fullscreen(window: Rect, monitor: Rect, maximized: bool, caption: bool) -> bool {
    window.covers(&monitor) && !(maximized && caption)
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    #[test]
    fn cases() {
        assert!(is_fullscreen(M, M, false, false), "game or video");
        assert!(!is_fullscreen(Rect::new(-8, -8, 1928, 1088), M, true, true), "maximised with auto-hide taskbar");
        assert!(!is_fullscreen(Rect::new(0, 0, 1920, 1000), M, false, false), "does not reach the bottom");
        assert!(!is_fullscreen(M, Rect::new(1920, 0, 3840, 1080), false, false), "other monitor");
    }
}
