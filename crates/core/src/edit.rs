//! A single line of editable text. Positions are byte offsets that always sit between characters.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line { text: String, cursor: usize, anchor: usize, /** A paragraph of a note. */ long: bool }

const LONGEST: usize = 200;
/// A paragraph may be longer than what is typed into a field.
const PARAGRAPH: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go { Left, Right, WordLeft, WordRight, Start, End }

/// Marks that belong to the character before them, so the cursor never lands inside an accent or emoji.
fn joins(c: char) -> bool { matches!(c as u32, 0x300..=0x36F | 0x200D | 0xFE00..=0xFE0F | 0x1F3FB..=0x1F3FF | 0x20D0..=0x20FF) }

impl Line {
    pub fn new(s: &str) -> Self { let mut l = Self::default(); l.insert(s); l }
    /// A paragraph, with the cursor at its beginning.
    pub fn paragraph(s: &str) -> Self { let mut l = Self { long: true, ..Self::default() }; l.insert(s); l.go(Go::Start, false); l }
    pub fn text(&self) -> &str { &self.text }
    pub fn is_empty(&self) -> bool { self.text.is_empty() }
    pub fn cursor(&self) -> usize { self.cursor }
    pub fn anchor(&self) -> usize { self.anchor }
    pub fn selection(&self) -> (usize, usize) { (self.cursor.min(self.anchor), self.cursor.max(self.anchor)) }
    pub fn selected(&self) -> &str { let (a, b) = self.selection(); &self.text[a..b] }

    fn left_of(&self, mut i: usize) -> usize {
        while let Some(c) = self.text[..i].chars().next_back() {
            i -= c.len_utf8();
            if !joins(c) && !self.text[..i].ends_with('\u{200D}') { break }
        }
        i
    }
    fn right_of(&self, mut i: usize) -> usize {
        let mut first = true;
        while let Some(c) = self.text[i..].chars().next() {
            if !first && !joins(c) && !self.text[..i].ends_with('\u{200D}') { break }
            (i, first) = (i + c.len_utf8(), false);
        }
        i
    }
    fn target(&self, g: Go) -> usize {
        let t = &self.text;
        match g {
            Go::Left => self.left_of(self.cursor),
            Go::Right => self.right_of(self.cursor),
            Go::Start => 0,
            Go::End => t.len(),
            Go::WordLeft => { let s = t[..self.cursor].trim_end(); s.rfind(char::is_whitespace).map_or(0, |i| i + s[i..].chars().next().unwrap().len_utf8()) }
            Go::WordRight => { let s = &t[self.cursor..]; let word = s.find(char::is_whitespace).unwrap_or(s.len()); let gap = s[word..].find(|c: char| !c.is_whitespace()).unwrap_or(s.len() - word); self.cursor + word + gap }
        }
    }
    pub fn go(&mut self, g: Go, select: bool) {
        let (a, b) = self.selection();
        // Without Shift, an arrow first leaves the selection at the matching end.
        self.cursor = if !select && a != b && g == Go::Left { a } else if !select && a != b && g == Go::Right { b } else { self.target(g) };
        if !select { self.anchor = self.cursor }
    }
    pub fn go_to(&mut self, at: usize, select: bool) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) { at -= 1 }
        self.cursor = at;
        if !select { self.anchor = at }
    }
    pub fn select_all(&mut self) { (self.anchor, self.cursor) = (0, self.text.len()) }

    /// Replaces the selection. Line breaks become spaces and other control characters are dropped.
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.selection();
        let room = if self.long { PARAGRAPH } else { LONGEST }.saturating_sub(self.text.chars().count() - self.text[a..b].chars().count());
        let s: String = s.chars().map(|c| if matches!(c, '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).take(room).collect();
        self.text.replace_range(a..b, &s);
        (self.cursor, self.anchor) = (a + s.len(), a + s.len());
    }
    /// Deletes the selection, or else from the cursor to `g`. Returns whether anything changed.
    pub fn delete(&mut self, g: Go) -> bool {
        let (mut a, mut b) = self.selection();
        if a == b { let t = self.target(g); (a, b) = (t.min(self.cursor), t.max(self.cursor)) }
        self.text.replace_range(a..b, "");
        (self.cursor, self.anchor) = (a, a);
        a != b
    }
    pub fn clear(&mut self) { *self = Self { long: self.long, ..Self::default() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_and_deleting() {
        let mut l = Line::new("héllo wörld");
        l.go(Go::WordLeft, false);
        l.insert("big ");
        assert_eq!(l.text(), "héllo big wörld");
        l.go(Go::Start, false);
        l.go(Go::Right, false);
        assert!(l.delete(Go::Right) && l.text() == "hllo big wörld");
        assert!(l.delete(Go::Left) && !l.delete(Go::Left));
        l.go(Go::End, false);
        l.delete(Go::WordLeft);
        assert_eq!(l.text(), "llo big ");
    }
    #[test]
    fn selection_is_replaced() {
        let mut l = Line::new("one two");
        l.go(Go::WordLeft, true);
        assert_eq!(l.selected(), "two");
        l.insert("2");
        assert_eq!((l.text(), l.cursor()), ("one 2", 5));
        l.select_all();
        l.go(Go::Left, false);
        assert_eq!((l.cursor(), l.anchor()), (0, 0));
    }
    #[test]
    fn emoji_and_accents_move_as_one() {
        let mut l = Line::new("a👍🏽e\u{301}👨\u{200D}👩\u{200D}👧");
        for left in ["a👍🏽e\u{301}", "a👍🏽", "a", ""] { l.delete(Go::Left); assert_eq!(l.text(), left) }
        let mut l = Line::new("👨\u{200D}👩z");
        l.go(Go::Start, false);
        l.go(Go::Right, false);
        assert_eq!(&l.text()[l.cursor()..], "z");
    }
    #[test]
    fn stays_one_short_line() {
        let l = Line::new("a\r\nb\u{7}");
        assert_eq!(l.text(), "a b");
        assert_eq!(Line::new(&"é".repeat(500)).text().chars().count(), LONGEST);
        let mut l = Line::new("é");
        l.go_to(1, false);
        assert_eq!(l.cursor(), 0);
    }
}
