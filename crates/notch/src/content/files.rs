//! Files that wait to be dragged somewhere.
use super::*;
use shell_core::shelf::{Shelf, short};
use std::collections::BTreeSet;

/// Packing files into an archive takes a while.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pack { #[default] No, Runs, Failed }
impl Pack { fn says(self) -> Option<&'static str> { match self { Self::No => None, Self::Runs => Some("Packing"), Self::Failed => Some("Couldn't be packed") } } }

pub struct Waiting<'a> {
    pub shelf: &'a Shelf,
    pub thumbs: &'a Thumbs,
    /// The first one that is wanted.
    pub first: usize,
    /// Files are being dragged over the notch.
    pub over: bool,
    /// New screenshots and downloads come by themselves.
    pub comes: bool,
    /// The paths of those that are chosen, while some can be.
    pub picked: Option<&'a BTreeSet<String>>,
    pub pack: Pack,
}
/// This many are shown at once, in rows of five.
pub const FIT: usize = 10;
pub const STEP: usize = 5;

impl Waiting<'_> {
    pub fn page(&self, g: &Gfx) -> Page {
        let n = self.shelf.len();
        if self.over || n == 0 {
            let mut s = Sheet::new(g, "Files", "");
            let (title, more) = if self.over { ("Let go to keep them here", "The files stay where they are on your PC.") } else { ("Drop files here", if self.comes { "Drag them out again wherever you need them. New screenshots and downloads show up by themselves." } else { "They wait here until you drag them somewhere else." }) };
            s.add(Item { state: if self.over { State::Live } else { State::None }, ..Item::new(Part::Said(9), [PAD, HEAD, WIDE, TALL], Look::Drop { over: self.over, icon: "\u{E896}", title, more }, format!("{title}. {more}")) });
            return s.page();
        }
        let shown = rows(self.first, n, FIT, STEP);
        let count = |n: usize| if n == 1 { "1 file".to_string() } else { format!("{n} files") };
        let mut s;
        if let Some(p) = self.picked {
            s = Sheet::new(g, "Files", &if p.is_empty() { "Choose some".into() } else { format!("{} chosen", p.len()) });
            s.v[1].state = State::Live;
            s.chip(Part::Select, "Done", true, "Ends choosing files");
            for (part, name, help) in [(Part::Remove, "Remove", "Takes them off the notch. The files stay where they are on this PC"), (Part::Zip, "Zip", "Packs them into a new archive beside the first one"), (Part::All, "Copy", "Copies them. Drag it to use them somewhere else")] { s.chip(part, name, false, help).disabled = p.is_empty() || part == Part::Zip && self.pack == Pack::Runs }
        } else {
            s = Sheet::new(g, "Files", &self.pack.says().map_or_else(|| count(n), str::to_string));
            s.chip(Part::Clear, "Clear", false, "The files stay where they are on this PC");
            s.chip(Part::Select, "Select", false, "Chooses some to copy, pack or remove");
            if n > 1 { s.chip(Part::All, "Drag or copy all", false, "Copies all files. Drag it to use them all somewhere else").label = "Copy all".into() }
        }
        s.pager(&shown, n, ["Newer files", "Older files"]);
        const TILE: [f32; 2] = [(WIDE - 4. * GAP) / 5., (TALL - GAP) / 2.];
        for (at, i) in shown.enumerate() {
            let e = &self.shelf.all()[i];
            let picked = self.picked.map(|p| p.contains(&e.path));
            let area = [PAD + (at % STEP) as f32 * (TILE[0] + GAP), HEAD + (at / STEP) as f32 * (TILE[1] + GAP), TILE[0], TILE[1]];
            let (state, help) = match picked { Some(on) => (State::On(on), "Chooses it"), None => (State::None, "Opens it. Drag it to use it somewhere else") };
            s.add(Item { help, state, ..Item::new(Part::File(i as u8), area, Look::File { thumb: self.thumbs.get(&e.path).cloned(), name: short(e.name()), picked }, e.name()) });
        }
        s.page()
    }
}
