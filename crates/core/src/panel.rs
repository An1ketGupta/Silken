//! Arithmetic for sliders.

/// The brightness step a screen has that is closest to the one asked for.
pub fn nearest(levels: &[u8], to: u8) -> u8 { levels.iter().copied().min_by_key(|l| l.abs_diff(to)).unwrap_or(to) }

/// Percentage for a pointer at `x` on a track that starts at `left` and is `width` long.
pub fn value_at(x: f32, left: f32, width: f32) -> u8 { if width <= 0. { return 0 } ((x - left) / width * 100.).round().clamp(0., 100.) as u8 }

pub fn step(now: u8, by: i32) -> u8 { (now as i32).saturating_add(by).clamp(0, 100) as u8 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brightness_uses_a_step_the_screen_has() {
        assert_eq!(nearest(&[], 37), 37);
        assert_eq!(nearest(&[0, 10, 20, 30, 40], 37), 40);
        assert_eq!(nearest(&[0, 10, 20, 30, 40], 100), 40);
    }
    #[test]
    fn pointer_maps_to_the_whole_range() {
        assert_eq!([0., 50., 100., 150., 400.].map(|x| value_at(x, 50., 100.)), [0, 0, 50, 100, 100]);
        assert_eq!(value_at(10., 0., 0.), 0);
    }
    #[test]
    fn steps_stop_at_the_ends() {
        assert_eq!([step(1, -2), step(99, 2), step(50, 2), step(50, i32::MAX)], [0, 100, 52, 100]);
    }
}
