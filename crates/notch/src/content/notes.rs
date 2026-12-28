//! Notes: the list at the left, and the open one at the right.
use super::*;
use shell_core::calendar::long_ago;
use shell_core::note::{Kind, Notes, Pad, Row};
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The rows of the open note that can be seen, for drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet { pub rows: Vec<Drawn>, /** What to say while there is nothing. */ pub hint: &'static str }
/// A row, with its top inside the sheet and its height at 100% scaling.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn { pub kind: Kind, pub line: Line, pub top: f32, pub high: f32, /** It has the keyboard. */ pub typing: bool }

/// How high rows are, which takes a while to find out in a long note.
#[derive(Default)]
pub struct Heights(RefCell<HashMap<u64, f32>>);

/// The room for text in the sheet, and around it.
pub const ROOM: [f32; 2] = [16., 12.];
const LIST: f32 = 184.;
pub const SHEET: [f32; 4] = [PAD + LIST + GAP, HEAD, WIDE - LIST - GAP, TALL];
const HIGH: f32 = TALL - 2. * ROOM[1];
/// Letters, and how far text is moved in for a box or a dot.
pub fn letters(k: Kind) -> (Font, f32, f32) { match k { Kind::Heading => (Font::Title, 18., 0.), Kind::Text => (Font::Text, 13., 0.), Kind::Bullet => (Font::Text, 13., 16.), Kind::Box(_) => (Font::Text, 13., 24.) } }
/// The width of the text of a row.
pub fn wide(k: Kind) -> f32 { SHEET[2] - 2. * ROOM[0] - letters(k).2 }
/// Between two rows.
const LEAD: f32 = 4.;

impl Heights {
    /// How high a row is, at 100% scaling. `s` is the scaling, as letters are placed a little differently at each.
    fn of(&self, g: &Gfx, r: &Row, s: f32) -> f32 {
        let (font, px, _) = letters(r.kind);
        let mut h = DefaultHasher::new();
        (px.to_bits(), wide(r.kind).to_bits(), s.to_bits(), r.line.text()).hash(&mut h);
        let mut all = self.0.borrow_mut();
        if all.len() > 4000 { all.clear() }
        *all.entry(h.finish()).or_insert_with(|| g.para_high(r.line.text(), font, px * s, wide(r.kind) * s) / s + LEAD)
    }
    /// The top of each row, and where the last one ends.
    fn tops(&self, g: &Gfx, p: &Pad, s: f32) -> Vec<f32> { let mut y = 0.; std::iter::once(0.).chain(p.rows().iter().map(|r| { y += self.of(g, r, s); y })).collect() }
    /// How far the note has to be moved up so that its cursor can be seen, if it was moved by `skip` before.
    pub fn follow(&self, g: &Gfx, p: &Pad, s: f32, skip: f32) -> f32 {
        let (top, high) = self.cursor(g, p, s);
        self.within(g, p, s, skip.min(top).max(top + high - HIGH))
    }
    pub fn within(&self, g: &Gfx, p: &Pad, s: f32, skip: f32) -> f32 { skip.min(self.tops(g, p, s).last().copied().unwrap_or(0.) - HIGH).max(0.) }
    /// Where the line with the cursor is in the whole note.
    fn cursor(&self, g: &Gfx, p: &Pad, s: f32) -> (f32, f32) {
        let r = p.row();
        let (font, px, _) = letters(r.kind);
        let [_, y, h] = g.para_at(r.line.text(), font, px * s, wide(r.kind) * s, r.line.cursor());
        (self.tops(g, p, s)[p.at()] + y / s, h / s + LEAD)
    }
    /// The row and the letter at a point of the page.
    pub fn hit(&self, g: &Gfx, p: &Pad, s: f32, skip: f32, x: f32, y: f32) -> (usize, usize) {
        let (tops, y) = (self.tops(g, p, s), y - SHEET[1] - ROOM[1] + skip);
        let n = tops[1..].iter().position(|t| y < *t).unwrap_or(p.rows().len() - 1);
        let r = &p.rows()[n];
        let (font, px, left) = letters(r.kind);
        (n, g.para_hit(r.line.text(), font, px * s, wide(r.kind) * s, [(x - SHEET[0] - ROOM[0] - left) * s, (y - tops[n]).max(0.) * s]))
    }
    /// The same for one line above or below the cursor. None at the end of the note.
    pub fn line_away(&self, g: &Gfx, p: &Pad, s: f32, down: bool) -> Option<(usize, usize)> {
        let r = p.row();
        let (font, px, left) = letters(r.kind);
        let x = g.para_at(r.line.text(), font, px * s, wide(r.kind) * s, r.line.cursor())[0] / s + left;
        let (top, high) = self.cursor(g, p, s);
        let y = if down { top + high + 2. } else { top - LEAD - 2. };
        let end = self.tops(g, p, s).last().copied().unwrap_or(0.);
        (y >= 0. && y < end).then(|| self.hit(g, p, s, 0., x + SHEET[0] + ROOM[0], y + SHEET[1] + ROOM[1]))
    }
    /// Where the cursor is on the page.
    pub fn place(&self, g: &Gfx, p: &Pad, s: f32, skip: f32) -> [f32; 2] {
        let r = p.row();
        let (font, px, left) = letters(r.kind);
        let x = g.para_at(r.line.text(), font, px * s, wide(r.kind) * s, r.line.cursor())[0] / s;
        [SHEET[0] + ROOM[0] + left + x, SHEET[1] + ROOM[1] + self.cursor(g, p, s).0 - skip]
    }
}

pub struct Written<'a> {
    pub notes: &'a Notes,
    pub line: &'a Line,
    /// The field, or the row of the note, that has the keyboard.
    pub typing: Option<Part>,
    pub first: usize,
    /// The number of the open one, how it is now, and how far it is moved up.
    pub open: Option<(u32, &'a Pad, f32)>,
    pub heights: &'a Heights,
    /// Milliseconds since 1970.
    pub now: i64,
    pub scale: f32,
    /// Deleting was pressed once. The second time it happens.
    pub sure: bool,
}
pub const FIT: usize = 5;

impl Written<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        let n = self.notes.len();
        let mut s = super::Sheet::new(g, "Notes", &if n == 0 { String::new() } else { n.to_string() });
        if n == 0 {
            let (title, more) = ("Write something down", "Notes stay on this PC, in a file of their own.");
            s.add(Item::plain([PAD, HEAD, WIDE, TALL], Look::Tile));
            s.add(Item::plain([PAD, HEAD + 56., WIDE, 32.], Look::Icon("\u{E70B}", 24., Ink::Quiet)));
            for (i, y, t, px, ink) in [(2, 96., title, 16., Ink::Strong), (3, 122., more, 12., Ink::Quiet)] { let w = g.text_width(t, Font::Title, px).ceil() + 6.; s.add(Item::new(Part::Said(i), [((OPEN[0] - w) / 2.).round(), HEAD + y, w, 24.], text(t, if i == 2 { Font::Title } else { Font::Text }, px, ink), t)) }
            let w = s.wide("New note") + 12.;
            s.add(Item::new(Part::NewNote, [((OPEN[0] - w) / 2.).round(), HEAD + 158., w, 32.], Look::Chip("New note", true), "New note"));
            return s.page();
        }
        s.chip(Part::NewNote, "New note", true, "");
        let note = self.open.and_then(|(id, ..)| self.notes.get(id));
        if let (Some((_, p, _)), Some(note)) = (self.open, note) {
            if self.sure { s.chip(Part::DropNote, "Delete?", false, "It can't be brought back").label = "Delete note, press again".into() } else { s.sign(Part::DropNote, "\u{E74D}", "Delete note", "Asks once more"); }
            let i = s.sign(Part::PinNote, PIN[note.pinned as usize], "Pin", "Pinned notes come first");
            i.state = State::On(note.pinned);
            if note.pinned { i.look = Look::Icon(PIN[1], 14., Ink::Accent) }
            let k = p.row().kind;
            let i = s.sign(Part::Boxes, "\u{E73A}", "Checklist", "Puts a box in front of the line, or takes it away");
            i.state = State::On(matches!(k, Kind::Box(_)));
            if matches!(k, Kind::Box(_)) { i.look = Look::Icon("\u{E73A}", 14., Ink::Accent) }
            let i = s.sign(Part::Heading, "", "Heading", "Makes the line a heading, or plain text again");
            i.state = State::On(k == Kind::Heading);
            i.look = Look::Letter("H", if k == Kind::Heading { Ink::Accent } else { Ink::Strong });
        }
        s.add(field(Part::Find, [PAD, HEAD, LIST, 28.], "\u{E721}", self.line, "Find a note", self.typing == Some(Part::Find)));
        let all = self.notes.find(self.line.text());
        const TOP: f32 = HEAD + 34.;
        const EACH: f32 = (FOOT - TOP - 4. * 4.) / FIT as f32;
        for (at, i) in rows(self.first, all.len(), FIT, 1).enumerate() {
            let note = all[i];
            let on = self.open.is_some_and(|o| o.0 == note.id);
            let more = match note.ticked() { (_, 0) => long_ago((self.now - note.at) / 1000), (a, b) => format!("{a} of {b} done") };
            s.add(Item { state: State::Chosen(on), ..Item::new(Part::Note(note.id), [PAD, TOP + at as f32 * (EACH + 4.), LIST, EACH], Look::Note { title: note.title(), more: more.clone(), pinned: note.pinned, on }, format!("{}, {more}", note.title())) });
        }
        if all.is_empty() { s.add(Item { state: State::Live, ..Item::new(Part::Said(2), [PAD + 4., TOP + 4., LIST - 8., 22.], text("Nothing found", Font::Text, 12., Ink::Quiet), "Nothing found") }) }

        let Some((_, p, skip)) = self.open.filter(|_| note.is_some()) else {
            s.add(Item::new(Part::Said(9), SHEET, Look::Drop { over: false, icon: "\u{E70B}", title: "Choose a note", more: "Or write a new one." }, "Choose a note"));
            return s.page();
        };
        let tops = self.heights.tops(g, p, self.scale);
        let mut drawn = vec![];
        let mut parts = vec![];
        for (n, r) in p.rows().iter().enumerate() {
            let (top, high) = (tops[n] - skip, tops[n + 1] - tops[n]);
            if top + high <= 0. || top >= HIGH { continue }
            let typing = n == p.at() && self.typing == Some(Part::Row(n as u16));
            drawn.push(Drawn { kind: r.kind, line: r.line.clone(), top, high, typing });
            let (y, end) = (top.max(0.), (top + high).min(HIGH));
            if end - y < 1. { continue }
            let (left, y, high) = (letters(r.kind).2, SHEET[1] + ROOM[1] + y, end - y);
            // The box reaches a little further than it can be seen, but never into the next row.
            if let Kind::Box(on) = r.kind { parts.push(Item { state: State::On(on), ..Item::new(Part::Tick(n as u16), [SHEET[0] + ROOM[0] - 4., y, 26., high.min(22.)], Look::Area, if r.line.is_empty() { "Empty item" } else { r.line.text() }) }) }
            let hint = match r.kind { Kind::Heading => "Heading", Kind::Box(_) => "Checklist item", Kind::Bullet => "List item", Kind::Text => "Text" };
            parts.push(Item { state: State::Text { line: r.line.clone(), hint: String::new() }, ..Item::new(Part::Row(n as u16), [SHEET[0] + ROOM[0] + left, y, SHEET[2] - 2. * ROOM[0] - left, high], Look::Area, hint) });
        }
        s.add(Item::plain(SHEET, Look::Pad(Sheet { rows: drawn, hint: if p.is_empty() { "Write something. # makes a heading, [] a box to tick" } else { "" } })));
        s.v.extend(parts);
        s.page()
    }
}
