//! What was copied lately.
use super::*;
use shell_core::calendar::ago;
use shell_core::clips::{Clip, Clips, What, preview, site};
use shell_core::shelf::name;

pub struct Copied<'a> {
    pub clips: &'a Clips,
    /// Which of them fit what is typed and chosen, in the order they are shown.
    pub found: &'a [usize],
    /// The first one that is wanted.
    pub first: usize,
    pub line: &'a Line,
    /// The field has the keyboard.
    pub typing: bool,
    pub only: Option<Kind>,
    /// The user wants copied things to be kept.
    pub on: bool,
    /// Milliseconds since 1970.
    pub now: i64,
}
pub const FIT: usize = 6;
pub const STEP: usize = 3;
const FILTERS: [&str; 6] = ["All", "Text", "Links", "Colors", "Files", "Images"];
/// What a filter lets through.
pub fn filter(n: u8) -> Option<Kind> { (n as usize).checked_sub(1).and_then(|n| Kind::ALL.get(n)).copied() }

/// What it is, in a word or two.
fn says(c: &Clip) -> String {
    match (&c.what, c.kind()) {
        (What::Files(f), _) if f.len() == 1 => "File".into(), (What::Files(f), _) => format!("{} files", f.len()),
        (What::Picture(p), _) => format!("{} × {}", p.size.0, p.size.1),
        (_, Kind::Link) => "Link".into(), (_, Kind::Colour) => "Color".into(), _ => "Text".into(),
    }
}
/// How it begins.
fn shows(c: &Clip) -> String {
    match (&c.what, c.kind()) {
        (What::Files(f), _) => f.iter().take(4).map(|p| name(p)).collect::<Vec<_>>().join("\n"),
        (What::Picture(_), _) => String::new(),
        (_, Kind::Link) => { let (site, more) = site(&c.text); format!("{site}\n{}", more.chars().take(120).collect::<String>()) }
        (_, Kind::Colour) => c.text.trim().to_string(),
        _ => preview(&c.text),
    }
}

impl Copied<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        if !self.on {
            let (title, more) = ("Keep what you copy", "The last texts, links, files and pictures you copied, to find and copy again. They stay in this PC's memory until you exit, and are never saved or sent. What apps mark as private, as most password managers do, is left out.");
            let mut s = Sheet::new(g, "Clipboard", "");
            s.add(Item::plain([PAD, HEAD, WIDE, TALL], Look::Tile));
            s.add(Item::plain([PAD + 24., HEAD + 34., 32., 32.], Look::Icon(CLIPBOARD, 26., Ink::Quiet)));
            s.add(Item::new(Part::Said(2), [PAD + 24., HEAD + 78., WIDE - 48., 28.], text(title, Font::Title, 18., Ink::Strong), title));
            s.add(Item::new(Part::Said(3), [PAD + 24., HEAD + 110., 480., 60.], Look::Lines(more.into()), more));
            s.add(Item { help: "Keeps what you copy from now on", ..Item::new(Part::TurnOn, [PAD + 24., HEAD + 184., 92., 32.], Look::Chip("Turn on", true), "Turn on") });
            return s.page();
        }
        if self.clips.is_empty() {
            let mut s = Sheet::new(g, "Clipboard", "");
            s.add(alone(CLIPBOARD, "Copy something", "The last 50 things show up here, except what apps mark as private."));
            return s.page();
        }
        let n = self.found.len();
        let all = self.line.is_empty() && self.only.is_none();
        let count = if n == 0 { "Nothing found".into() } else if all { format!("{n} of 50") } else { format!("{n} found") };
        let mut s = Sheet::new(g, "Clipboard", &count);
        if !all { s.v[1].state = State::Live }
        // While only some are shown, it wouldn't be clear which ones it means.
        if all { s.chip(Part::Clear, "Clear", false, "Forgets them, except pinned ones").disabled = !self.clips.can_clear() }
        s.put(210., 28., field(Part::Search, [0.; 4], "\u{E721}", self.line, "Find something copied", self.typing));
        let shown = rows(self.first, n, FIT, STEP);
        let mut x = PAD;
        for (i, name) in FILTERS.into_iter().enumerate() {
            let (on, wide) = (self.only == filter(i as u8), s.wide(name));
            s.add(Item { state: State::Chosen(on), ..Item::new(Part::Filter(i as u8), [x, HEAD, wide, 26.], Look::Chip(name, on), name) });
            x += wide + 6.;
        }
        if n > FIT { for (part, icon, x, off, name) in [(Part::Earlier, "\u{E70E}", 62., shown.start == 0, "Newer ones"), (Part::Later, "\u{E70D}", 28., shown.end == n, "Older ones")] { s.add(Item { disabled: off, ..Item::new(part, [RIGHT - x, HEAD - 1., 28., 28.], Look::Icon(icon, 14., Ink::Strong), name) }) } }
        const TOP: f32 = HEAD + 34.;
        const CARD: [f32; 2] = [(WIDE - 2. * GAP) / 3., (FOOT - TOP - GAP) / 2.];
        for (at, i) in shown.enumerate() {
            let Some(c) = self.clips.get(self.found[i]) else { continue };
            let (x, y) = (PAD + (at % STEP) as f32 * (CARD[0] + GAP), TOP + (at / STEP) as f32 * (CARD[1] + GAP));
            let (text, says, ago) = (shows(c), says(c), ago((self.now - c.at) / 1000));
            let label = [&text.replace('\n', " "), &says, &ago].into_iter().filter(|t| !t.is_empty()).map(|t| t.trim()).collect::<Vec<_>>().join(", ");
            let picture = if let What::Picture(p) = &c.what { Some(p.clone()) } else { None };
            s.add(Item { help: "Copies it again", ..Item::new(Part::Clip(i as u16), [x, y, CARD[0], CARD[1]], Look::Clip { kind: c.kind(), text, picture, says, ago, pinned: c.pinned }, label) });
            // The card shows it already.
            s.add(Item { state: State::On(c.pinned), help: "Pinned ones stay when others go", ..Item::new(Part::Pin(i as u16), [x + CARD[0] - 30., y + CARD[1] - 28., 26., 24.], Look::Area, "Pin") });
        }
        s.page()
    }
}
