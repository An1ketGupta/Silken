//! Notes: plain texts with headings, lists and boxes to tick, written the way many programs write them.
use crate::edit::{Go, Line};
use serde::{Deserialize, Serialize};

pub const LIMIT: usize = 200;
/// Of one note, in bytes.
pub const LONGEST: usize = 100_000;

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note { pub id: u32, pub text: String, pub pinned: bool, /** When it was changed last, in milliseconds since 1970. */ pub at: i64 }
/// Never tells what is in it, so that it can't get into a log.
impl std::fmt::Debug for Note { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Note {}", self.id) } }

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes { notes: Vec<Note> }

impl Note {
    /// What its first line says, without signs.
    pub fn title(&self) -> String { let t = self.text.lines().map(|l| kind(l).1.trim()).find(|l| !l.is_empty()).unwrap_or("New note"); t.chars().take(80).collect() }
    /// How many of its boxes are ticked, and how many there are.
    pub fn ticked(&self) -> (usize, usize) { self.text.lines().fold((0, 0), |(on, all), l| match kind(l).0 { Kind::Box(true) => (on + 1, all + 1), Kind::Box(false) => (on, all + 1), _ => (on, all) }) }
}

impl Notes {
    /// Leaves out what a damaged file could say.
    pub fn tidy(mut self) -> Self {
        self.notes.truncate(LIMIT);
        self.notes.retain(|n| n.text.len() <= LONGEST);
        for i in 0..self.notes.len() { if self.notes[i].id == 0 || self.notes[..i].iter().any(|n| n.id == self.notes[i].id) { self.notes[i].id = self.free() } }
        self
    }
    fn free(&self) -> u32 { self.notes.iter().map(|n| n.id).max().unwrap_or(0).wrapping_add(1).max(1) }
    pub fn is_empty(&self) -> bool { self.notes.is_empty() }
    pub fn len(&self) -> usize { self.notes.len() }
    pub fn get(&self, id: u32) -> Option<&Note> { self.notes.iter().find(|n| n.id == id) }
    /// Those with every word of `query` in them: pinned ones first, then what was changed last.
    pub fn find(&self, query: &str) -> Vec<&Note> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut v: Vec<&Note> = self.notes.iter().filter(|n| words.is_empty() || { let t = n.text.to_lowercase(); words.iter().all(|w| t.contains(w)) }).collect();
        v.sort_by_key(|n| (!n.pinned, std::cmp::Reverse(n.at)));
        v
    }
    /// A new, empty one. None if there are too many.
    pub fn add(&mut self, now: i64) -> Option<u32> {
        if self.notes.len() >= LIMIT { return None }
        let id = self.free();
        self.notes.push(Note { id, at: now, ..Default::default() });
        Some(id)
    }
    /// Returns whether that changed anything.
    pub fn write(&mut self, id: u32, text: String, now: i64) -> bool {
        let Some(n) = self.notes.iter_mut().find(|n| n.id == id && n.text != text && text.len() <= LONGEST) else { return false };
        (n.text, n.at) = (text, now);
        true
    }
    pub fn pin(&mut self, id: u32) { if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.pinned ^= true } }
    pub fn remove(&mut self, id: u32) { self.notes.retain(|n| n.id != id) }
    /// Forgets those that nobody wrote anything into, except the one that is open.
    pub fn sweep(&mut self, open: Option<u32>) -> bool { let n = self.notes.len(); self.notes.retain(|n| !n.text.trim().is_empty() || Some(n.id) == open); n != self.notes.len() }
}

/// What a line of a note is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind { #[default] Text, Heading, Bullet, /** One to tick, and whether it is. */ Box(bool) }
/// What a line is, and its text without the signs for that.
fn kind(line: &str) -> (Kind, &str) {
    for (sign, k) in [("- [ ] ", Kind::Box(false)), ("- [x] ", Kind::Box(true)), ("- [X] ", Kind::Box(true)), ("# ", Kind::Heading), ("- ", Kind::Bullet)] { if let Some(t) = line.strip_prefix(sign) { return (k, t) } }
    match line { "- [ ]" => (Kind::Box(false), ""), "- [x]" => (Kind::Box(true), ""), "#" => (Kind::Heading, ""), "-" => (Kind::Bullet, ""), _ => (Kind::Text, line) }
}
fn sign(k: Kind) -> &'static str { match k { Kind::Text => "", Kind::Heading => "# ", Kind::Bullet => "- ", Kind::Box(false) => "- [ ] ", Kind::Box(true) => "- [x] " } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row { pub kind: Kind, pub line: Line }

/// A note while it is written. The cursor is in one of its rows, and there is always one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pad { rows: Vec<Row>, at: usize }
impl Default for Pad { fn default() -> Self { Self::new("") } }

impl Pad {
    pub fn new(text: &str) -> Self {
        let mut rows: Vec<Row> = text.lines().map(|l| { let (kind, t) = kind(l); Row { kind, line: Line::paragraph(t) } }).collect();
        if rows.is_empty() { rows.push(Row { kind: Kind::Text, line: Line::paragraph("") }) }
        Self { rows, at: 0 }
    }
    pub fn text(&self) -> String { self.rows.iter().map(|r| format!("{}{}", sign(r.kind), r.line.text())).collect::<Vec<_>>().join("\n") }
    pub fn rows(&self) -> &[Row] { &self.rows }
    pub fn at(&self) -> usize { self.at }
    pub fn row(&self) -> &Row { &self.rows[self.at] }
    pub fn line(&mut self) -> &mut Line { &mut self.rows[self.at].line }
    pub fn is_empty(&self) -> bool { self.rows.len() == 1 && self.rows[0].line.is_empty() }
    /// Puts the cursor into a row.
    pub fn go(&mut self, row: usize, byte: usize, select: bool) {
        let row = row.min(self.rows.len() - 1);
        // A selection stays within one row.
        let select = select && row == self.at;
        if row != self.at { let end = self.line().cursor(); self.line().go_to(end, false) }
        self.at = row;
        self.line().go_to(byte, select);
    }
    /// To the end of all of it.
    pub fn end(&mut self) { self.go(self.rows.len() - 1, usize::MAX, false) }
    /// One letter or word on from the end of a row leads to the next one. Returns false if the row itself should move the cursor.
    pub fn cross(&mut self, right: bool) -> bool {
        let l = &self.rows[self.at].line;
        if l.selection().0 != l.selection().1 { return false }
        if right && l.cursor() == l.text().len() && self.at + 1 < self.rows.len() { self.go(self.at + 1, 0, false); true }
        else if !right && l.cursor() == 0 && self.at > 0 { self.go(self.at - 1, usize::MAX, false); true } else { false }
    }
    /// Text from the keyboard or the clipboard, which may have more than one line.
    pub fn insert(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n");
        for (i, part) in s.split('\n').enumerate() {
            // Lines that come from elsewhere bring their own signs.
            if i > 0 { self.enter(); let (k, t) = kind(part); if k != Kind::Text { self.rows[self.at].kind = k } self.line().insert(t); continue }
            self.line().insert(part);
        }
        self.shape();
    }
    /// A sign and a space at the beginning of a row turn it into what they stand for.
    fn shape(&mut self) {
        let r = &mut self.rows[self.at];
        if !matches!(r.kind, Kind::Text | Kind::Bullet) { return }
        let (from, to) = match (r.kind, r.line.text()) {
            (Kind::Text, t) if t.starts_with("# ") => (2, Kind::Heading), (Kind::Text, t) if t.starts_with("- ") || t.starts_with("* ") => (2, Kind::Bullet),
            (_, t) if t.starts_with("[] ") => (3, Kind::Box(false)), (_, t) if t.starts_with("[ ] ") => (4, Kind::Box(false)), (_, t) if t.starts_with("[x] ") => (4, Kind::Box(true)),
            _ => return,
        };
        if r.line.cursor() < from { return }
        let cursor = r.line.cursor();
        r.kind = to;
        r.line.go_to(0, false);
        r.line.go_to(from, true);
        r.line.insert("");
        r.line.go_to(cursor - from, false);
    }
    /// Begins a new row. In a list it goes on, and an empty item ends it.
    pub fn enter(&mut self) {
        let r = &mut self.rows[self.at];
        if r.line.is_empty() && matches!(r.kind, Kind::Bullet | Kind::Box(_)) { r.kind = Kind::Text; return }
        r.line.insert("");
        let at = r.line.cursor();
        let rest = r.line.text()[at..].to_string();
        r.line.go_to(usize::MAX, true);
        r.line.insert("");
        let kind = match r.kind { Kind::Box(_) => Kind::Box(false), Kind::Bullet => Kind::Bullet, _ => Kind::Text };
        self.rows.insert(self.at + 1, Row { kind, line: Line::paragraph(&rest) });
        self.at += 1;
    }
    /// Deletes backwards. At the beginning of a row, first what it is goes, and then the row joins the one before.
    pub fn back(&mut self, word: bool) -> bool {
        let r = &mut self.rows[self.at];
        if r.line.selection() != (0, 0) { return r.line.delete(if word { Go::WordLeft } else { Go::Left }) }
        if r.kind != Kind::Text { r.kind = Kind::Text; return true }
        if self.at == 0 { return false }
        let gone = self.rows.remove(self.at);
        self.at -= 1;
        self.join(gone.line.text());
        true
    }
    pub fn delete(&mut self, word: bool) -> bool {
        let l = &self.rows[self.at].line;
        if l.selection() != (l.text().len(), l.text().len()) { return self.line().delete(if word { Go::WordRight } else { Go::Right }) }
        if self.at + 1 == self.rows.len() { return false }
        let gone = self.rows.remove(self.at + 1);
        self.join(gone.line.text());
        true
    }
    /// Puts a text after the row, with the cursor between them.
    fn join(&mut self, more: &str) {
        let l = &mut self.rows[self.at].line;
        l.go_to(usize::MAX, false);
        let at = l.cursor();
        l.insert(more);
        l.go_to(at, false);
    }
    pub fn tick(&mut self, row: usize) { if let Some(Row { kind: Kind::Box(on), .. }) = self.rows.get_mut(row) { *on ^= true } }
    /// Turns the row with the cursor into a heading or a box, or back.
    pub fn turn(&mut self, to: Kind) {
        let k = &mut self.rows[self.at].kind;
        *k = if std::mem::discriminant(k) == std::mem::discriminant(&to) { Kind::Text } else { to };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = "# Trip\nPack:\n- [ ] tent\n- [x] map\n- rope\n\nend";

    #[test]
    fn a_note_stays_as_it_was() {
        let p = Pad::new(LIST);
        assert_eq!(p.text(), LIST);
        assert_eq!(p.rows().iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::Heading, Kind::Text, Kind::Box(false), Kind::Box(true), Kind::Bullet, Kind::Text, Kind::Text]);
        assert_eq!(Pad::new("- [ ] ").text(), "- [ ] ");
        let n = Note { text: format!("\n{LIST}"), ..Default::default() };
        assert!(n.title() == "Trip" && n.ticked() == (1, 2) && Note::default().title() == "New note");
    }
    #[test]
    fn typing_makes_headings_and_lists() {
        let mut p = Pad::default();
        for c in "# Trip".chars() { p.insert(&c.to_string()) }
        p.enter();
        for c in "[] tent".chars() { p.insert(&c.to_string()) }
        p.enter();
        p.insert("map");
        p.enter();
        // An empty item ends the list.
        p.enter();
        p.insert("end");
        assert_eq!(p.text(), "# Trip\n- [ ] tent\n- [ ] map\nend");
        p.tick(1);
        p.tick(0);
        assert_eq!(p.rows()[1].kind, Kind::Box(true));
        let mut p = Pad::default();
        p.insert("- ");
        p.insert("[ ] a");
        assert_eq!(p.text(), "- [ ] a");
    }
    #[test]
    fn rows_split_and_join() {
        let mut p = Pad::new("one two\n- three");
        p.go(0, 4, false);
        p.enter();
        assert_eq!(p.text(), "one \ntwo\n- three");
        assert!(p.back(false) && p.text() == "one two\n- three" && p.row().line.cursor() == 4);
        p.go(1, 0, false);
        assert!(p.back(false) && p.text() == "one two\nthree", "first it is no item any more");
        assert!(p.back(false) && p.text() == "one twothree");
        p.go(0, 0, false);
        assert!(!p.back(false));
        p.insert("a\nb\r\n# c");
        assert_eq!(p.text(), "a\nb\n# cone twothree");
        p.go(0, 9, false);
        assert!(p.delete(false) && p.text() == "ab\n# cone twothree");
        p.end();
        assert!(!p.delete(false) && !p.cross(true));
        p.go(0, 2, false);
        assert!(p.cross(true) && p.at() == 1 && p.cross(false) && p.row().line.cursor() == 2);
        p.turn(Kind::Box(false));
        p.turn(Kind::Heading);
        assert_eq!(p.row().kind, Kind::Heading);
        p.turn(Kind::Heading);
        assert_eq!(p.row().kind, Kind::Text);
    }
    #[test]
    fn pinned_ones_come_first_and_empty_ones_go() {
        let mut n = Notes::default();
        let ids: Vec<u32> = (0..4).map(|i| n.add(i).unwrap()).collect();
        for (i, t) in ["Größe L", "map", "tent größe"].iter().enumerate() { assert!(n.write(ids[i], t.to_string(), i as i64 + 10)) }
        assert!(!n.write(ids[0], "Größe L".into(), 99) && !n.write(ids[0], "x".repeat(LONGEST + 1), 99));
        n.pin(ids[0]);
        let titles = |n: &Notes, q| n.find(q).into_iter().map(|n| n.title()).collect::<Vec<_>>();
        assert_eq!(titles(&n, "größe"), ["Größe L", "tent größe"]);
        assert!(!n.sweep(Some(ids[3])) && n.sweep(None) && n.len() == 3);
        let back: Notes = toml::from_str(&toml::to_string(&n).unwrap()).unwrap();
        assert_eq!(back.tidy(), n);
        assert!(!format!("{n:?}{:?}", Note::default()).contains("map"));
    }
}
