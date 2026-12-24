/// Tells real movement of the pointer from the moves Windows reports when something appears under a pointer at rest.
/// Without this, what happens to be under the pointer would take over from the keyboard.
#[derive(Default)]
pub struct Pointer(Option<(i32, i32)>);

impl Pointer {
    /// Call with every reported move. True if the pointer really moved.
    pub fn moved(&mut self, x: i32, y: i32) -> bool { self.0.replace((x, y)).is_some_and(|was| was != (x, y)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_at_rest_has_not_moved() {
        let mut p = Pointer::default();
        assert!(!p.moved(5, 5) && !p.moved(5, 5));
        assert!(p.moved(5, 6));
        assert!(!p.moved(5, 6));
    }
}
