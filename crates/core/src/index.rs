//! The names of all files on a drive, in one flat file that is searched from start to end.
//!
//! A walk over the drive makes a [`Builder`], which writes the file. Reading it is a [`View`]. What changed since then is in
//! [`Changes`]: whole folders that were read again, which take the place of what the file says about them.
use crate::search::{Found, Kind, Look, fold};
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

/// One thing in a folder, as Windows lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Stays the same when it is renamed or moved.
    pub id: u64,
    pub folder: bool,
    /// Whether to look into it. False for links to other places and for folders that only the internet has.
    pub enter: bool,
    pub hidden: bool,
    /// When it changed last, in minutes since 1970.
    pub at: u32,
}

/// Up to where the drive's list of changes was followed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark { pub journal: u64, pub next: i64, /** When the drive was walked, in minutes since 1970. */ pub walked: u32 }

const MAGIC: u64 = u64::from_le_bytes(*b"FILES\0\0\x01");
const HEAD: usize = 64;
const FOLDER: u32 = 1 << 31;
/// Folders of Windows and of programs. What is in them ranks lower.
const FAR: u32 = 1 << 31;
const GONE: u32 = u32::MAX >> 1;
/// Between a name and the same name in lower case without accents. No name can contain it.
const ALIAS: u8 = 1;

/// Folders with thousands of files that nobody looks for by name. They are found, but not what is in them.
const SKIPPED: [&str; 14] = ["node_modules", ".git", "winsxs", "$recycle.bin", "system volume information", "__pycache__", "site-packages", ".pnpm-store", "code cache", "cache_data", "gpucache", "inetcache", "$winreagent", "softwaredistribution"];
/// The same, but only below the folder where programs keep their data. Elsewhere they may be the user's own.
const SKIPPED_IN_DATA: [&str; 6] = ["cache", "caches", "temp", "pnpm", "npm-cache", "crashpad"];
/// A file that programs put into folders that hold nothing of value.
const TAG: &str = "CACHEDIR.TAG";

fn is_far(name: &str, hidden: bool) -> bool {
    hidden || name.starts_with(['.', '$']) || ["windows", "program files", "program files (x86)", "programdata", "appdata"].iter().any(|x| name.eq_ignore_ascii_case(x))
}
/// Whether to leave out what is in a folder. `far` says whether it is in a place of Windows or of programs.
fn skipped(name: &str, far: bool) -> bool {
    let is = |x: &&str| name.eq_ignore_ascii_case(x);
    SKIPPED.iter().any(is) || far && SKIPPED_IN_DATA.iter().any(is)
}
/// Shortcuts would repeat the apps, and the others are only there while something is open.
fn wanted(name: &str) -> bool { let end = |x: &str| name.len() > x.len() && name.as_bytes()[name.len() - x.len()..].eq_ignore_ascii_case(x.as_bytes()); !end(".lnk") && !name.starts_with("~$") && !name.eq_ignore_ascii_case("desktop.ini") }

fn put_name(out: &mut Vec<u8>, name: &str) {
    out.extend(name.bytes());
    if !name.is_ascii() { out.push(ALIAS); out.extend(fold(name).bytes()) }
    out.push(0);
}
/// Without the second spelling.
fn shown(name: &[u8]) -> &[u8] { &name[..name.iter().position(|b| *b == ALIAS).unwrap_or(name.len())] }

/// Collects what a walk finds.
pub struct Builder {
    root: String,
    /// For each folder that is looked into: its id, the folder it is in, and where its name starts.
    ids: Vec<u64>,
    up: Vec<u32>,
    title: Vec<u32>,
    titles: Vec<u8>,
    /// For each file and folder that can be found: where its name starts, its folder, and when it changed.
    start: Vec<u32>,
    of: Vec<u32>,
    at: Vec<u32>,
    names: Vec<u8>,
}

impl Builder {
    /// `root` is a drive such as `C:`.
    pub fn new(root: &str, id: u64) -> Self { Self { root: root.into(), ids: vec![id], up: vec![0], title: vec![0], titles: vec![0], start: vec![], of: vec![], at: vec![], names: vec![] } }
    pub fn len(&self) -> usize { self.start.len() }
    pub fn is_empty(&self) -> bool { self.start.is_empty() }
    fn file(&mut self, dir: u32, name: &str, folder: bool, at: u32) {
        // Four billion bytes of names is far beyond any drive, but it mustn't break anything.
        if self.names.len() > u32::MAX as usize - 4096 { return }
        self.start.push(self.names.len() as u32);
        self.of.push(dir);
        self.at.push(at.min(FOLDER - 1) | if folder { FOLDER } else { 0 });
        put_name(&mut self.names, name);
    }
    fn folder(&mut self, dir: u32, id: u64, name: &str, far: bool) -> u32 {
        let n = self.ids.len() as u32;
        self.ids.push(id);
        self.up.push(dir | if far { FAR } else { 0 });
        self.title.push(self.titles.len() as u32);
        self.titles.extend(name.bytes());
        self.titles.push(0);
        n
    }
    /// Adds what is in a folder. Returns the folders among them to look into: their number here, and where they are in `all`.
    pub fn add(&mut self, dir: u32, all: &[Entry]) -> Vec<(u32, usize)> {
        let far = self.up.get(dir as usize).is_some_and(|u| u & FAR != 0);
        let junk = all.iter().any(|e| e.name == TAG);
        let mut into = vec![];
        for (i, e) in all.iter().enumerate().filter(|e| wanted(&e.1.name)) {
            self.file(dir, &e.name, e.folder, e.at);
            if e.folder && e.enter && !junk && !skipped(&e.name, far) { into.push((self.folder(dir, e.id, &e.name, far || is_far(&e.name, e.hidden)), i)) }
        }
        into
    }
    pub fn write(&self, mark: Mark, w: &mut impl Write) -> io::Result<()> {
        let mut order: Vec<u32> = (0..self.ids.len() as u32).collect();
        order.sort_unstable_by_key(|i| self.ids[*i as usize]);
        let mut head = Vec::with_capacity(HEAD);
        for v in [MAGIC, mark.journal, mark.next as u64] { head.extend(v.to_le_bytes()) }
        for v in [mark.walked, self.ids.len() as u32, self.titles.len() as u32, self.start.len() as u32, self.names.len() as u32] { head.extend(v.to_le_bytes()) }
        head.extend(self.root.bytes().take(8));
        head.resize(HEAD, 0);
        w.write_all(&head)?;
        for v in &self.ids { w.write_all(&v.to_le_bytes())? }
        for column in [&order, &self.up, &self.title, &self.start, &self.of, &self.at] { for v in column { w.write_all(&v.to_le_bytes())? } }
        w.write_all(&self.titles)?;
        w.write_all(&self.names)
    }
}

/// A column of numbers in the file.
#[derive(Clone, Copy)]
struct Column<'a>(&'a [u8]);
impl Column<'_> {
    fn get(&self, i: u32) -> Option<u32> { let i = i as usize * 4; self.0.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())) }
    fn len(&self) -> u32 { (self.0.len() / 4) as u32 }
}

/// The file, as it lies on the disk. Damage in it can give wrong names, but never more than that.
#[derive(Clone, Copy)]
pub struct View<'a> { pub mark: Mark, root: &'a str, ids: &'a [u8], order: Column<'a>, up: Column<'a>, title: Column<'a>, start: Column<'a>, of: Column<'a>, at: Column<'a>, titles: &'a [u8], names: &'a [u8] }

impl<'a> View<'a> {
    pub fn new(b: &'a [u8]) -> Option<Self> {
        let long = |i: usize| b.get(i..i + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        let short = |i: usize| b.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        if long(0)? != MAGIC { return None }
        let mark = Mark { journal: long(8)?, next: long(16)? as i64, walked: short(24)? };
        let (dirs, titles, files, names) = (short(28)? as usize, short(32)? as usize, short(36)? as usize, short(40)? as usize);
        let root = b.get(44..52)?;
        let root = std::str::from_utf8(&root[..root.iter().position(|b| *b == 0).unwrap_or(8)]).ok()?;
        if b.len() != HEAD + dirs * 20 + files * 12 + titles + names || dirs == 0 { return None }
        let mut rest = &b[HEAD..];
        let mut take = |n: usize| { let (a, z) = rest.split_at(n); rest = z; a };
        let ids = take(dirs * 8);
        let (order, up, title) = (Column(take(dirs * 4)), Column(take(dirs * 4)), Column(take(dirs * 4)));
        let (start, of, at) = (Column(take(files * 4)), Column(take(files * 4)), Column(take(files * 4)));
        let titles = take(titles);
        Some(Self { mark, root, ids, order, up, title, start, of, at, titles, names: rest })
    }
    pub fn root(&self) -> &str { self.root }
    pub fn len(&self) -> usize { self.start.len() as usize }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    fn dirs(&self) -> u32 { self.up.len() }
    fn id(&self, dir: u32) -> u64 { let i = dir as usize * 8; self.ids.get(i..i + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap())) }
    fn dir(&self, id: u64) -> Option<u32> {
        let (mut a, mut z) = (0, self.dirs());
        while a < z { let m = a + (z - a) / 2; if self.id(self.order.get(m)?) < id { a = m + 1 } else { z = m } }
        // A folder that was taken out has the id 0.
        self.order.get(a).filter(|d| id != 0 && self.id(*d) == id)
    }
    fn title(&self, dir: u32) -> &'a str {
        let rest = self.title.get(dir).and_then(|i| self.titles.get(i as usize..)).unwrap_or_default();
        std::str::from_utf8(&rest[..rest.iter().position(|b| *b == 0).unwrap_or(0)]).unwrap_or_default()
    }
    /// With the second spelling, if it has one.
    fn name(&self, i: u32) -> &'a [u8] {
        let from = self.start.get(i).map_or(self.names.len(), |s| s as usize);
        let to = self.start.get(i + 1).map_or(self.names.len(), |s| s as usize).saturating_sub(1);
        self.names.get(from..to).unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
struct Item { name: Box<[u8]>, at: u32 }

/// What changed since the file was written.
#[derive(Debug, Default)]
pub struct Changes {
    /// Folders that were read again.
    read: HashMap<u32, Vec<Item>>,
    /// Folders with another name or place than in the file: what they are in, with [`FAR`], and their name.
    moved: HashMap<u32, (u32, Box<str>)>,
    /// Folders that aren't in the file. Their numbers go on after those that are.
    more: Vec<(u64, u32, Box<str>)>,
    new: HashMap<u64, u32>,
    gone: HashSet<u32>,
    /// Those seen since the last [`Changes::settle`].
    seen: HashSet<u32>,
    asked: HashSet<u32>,
    items: usize,
}

impl Changes {
    /// How many files and folders are kept in memory for this.
    pub fn len(&self) -> usize { self.items + self.moved.len() + self.more.len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 && self.gone.is_empty() }

    /// The number of a folder that we look into.
    pub fn dir(&self, v: &View, id: u64) -> Option<u32> { self.new.get(&id).copied().or_else(|| v.dir(id)).filter(|d| !self.gone.contains(d)) }
    fn up<'a>(&'a self, v: &View<'a>, dir: u32) -> (u32, &'a str) {
        if let Some((up, name)) = self.moved.get(&dir) { return (*up, name) }
        if let Some((_, up, name)) = dir.checked_sub(v.dirs()).and_then(|i| self.more.get(i as usize)) { return (*up, name) }
        (v.up.get(dir).unwrap_or(0), v.title(dir))
    }
    /// Whether it is still there. Damage could make folders contain each other, so it gives up after a while.
    fn lives(&self, v: &View, mut dir: u32) -> bool {
        for _ in 0..200 {
            if dir == 0 { return true }
            if self.gone.contains(&dir) { return false }
            dir = self.up(v, dir).0 & !FAR;
        }
        false
    }
    /// Where a folder is, or nothing if it is gone. The drive itself ends with a backslash.
    pub fn path(&self, v: &View, mut dir: u32) -> Option<String> {
        let mut parts = vec![];
        while dir != 0 {
            if parts.len() > 200 || self.gone.contains(&dir) { return None }
            let (up, name) = self.up(v, dir);
            parts.push(name);
            dir = up & !FAR;
        }
        parts.push(v.root);
        parts.reverse();
        Some(if parts.len() == 1 { format!("{}\\", v.root) } else { parts.join("\\") })
    }

    /// Notes what is in a folder now. Returns the folders among them that weren't known, to be read as well.
    pub fn set(&mut self, v: &View, dir: u32, all: &[Entry]) -> Vec<u32> {
        let far = self.up(v, dir).0 & FAR != 0;
        let junk = all.iter().any(|e| e.name == TAG);
        let (mut items, mut unknown) = (vec![], vec![]);
        for e in all.iter().filter(|e| wanted(&e.name)) {
            let mut name = vec![];
            put_name(&mut name, &e.name);
            name.pop();
            items.push(Item { name: name.into(), at: e.at.min(FOLDER - 1) | if e.folder { FOLDER } else { 0 } });
            if !e.folder || !e.enter || junk || skipped(&e.name, far) { continue }
            let up = dir | if far || is_far(&e.name, e.hidden) { FAR } else { 0 };
            let d = match self.dir(v, e.id) {
                Some(d) => { if self.up(v, d) != (up, &e.name) { self.moved.insert(d, (up, e.name.as_str().into())); } d }
                None => {
                    let d = v.dirs() + self.more.len() as u32;
                    self.more.push((e.id, up, e.name.as_str().into()));
                    self.new.insert(e.id, d);
                    unknown.push(d);
                    d
                }
            };
            self.seen.insert(d);
        }
        self.asked.insert(dir);
        self.items += items.len();
        if let Some(old) = self.read.insert(dir, items) { self.items -= old.len() }
        unknown
    }
    /// Call after all folders with changes were read. A folder that isn't where it was, nor in another one of them, is gone.
    pub fn settle(&mut self, v: &View) {
        let (seen, asked) = (std::mem::take(&mut self.seen), std::mem::take(&mut self.asked));
        if asked.is_empty() { return }
        for d in 1..v.dirs() + self.more.len() as u32 {
            if asked.contains(&(self.up(v, d).0 & !FAR)) && !seen.contains(&d) { self.gone.insert(d); }
        }
    }

    /// The file and the changes as one, to be written as a new file.
    pub fn merge(&self, v: &View) -> Builder {
        let mut b = Builder::new(v.root, v.id(0));
        let dirs = v.dirs() + self.more.len() as u32;
        for d in 1..dirs {
            let id = d.checked_sub(v.dirs()).map_or_else(|| v.id(d), |i| self.more[i as usize].0);
            // Numbers stay as they are, so what is gone leaves a gap.
            if self.lives(v, d) { let (up, name) = self.up(v, d); b.folder(up & !FAR, id, name, up & FAR != 0); } else { b.folder(GONE, 0, "", false); }
        }
        let live: Vec<bool> = (0..dirs).map(|d| self.lives(v, d)).collect();
        let text = |n: &[u8]| String::from_utf8_lossy(shown(n)).into_owned();
        for i in 0..v.start.len() {
            let (Some(of), Some(at)) = (v.of.get(i), v.at.get(i)) else { continue };
            if live.get(of as usize) == Some(&true) && !self.read.contains_key(&of) { b.file(of, &text(v.name(i)), at & FOLDER != 0, at & !FOLDER) }
        }
        for (of, items) in &self.read { if live.get(*of as usize) == Some(&true) { for i in items { b.file(*of, &text(&i.name), i.at & FOLDER != 0, i.at & !FOLDER) } } }
        b
    }

    /// The best `most` files and folders for a search, with their rank. `now` is in minutes since 1970.
    pub fn search(&self, v: &View, look: &Look, now: u32, most: usize) -> Vec<(i32, Found)> {
        let q = Words::new(&look.text);
        let all = v.start.len();
        // Large lists are shared among a few threads.
        let parts = if all > 100_000 { 4 } else { 1 };
        let mut best = Best::new(most * 2);
        std::thread::scope(|s| {
            let each = all.div_ceil(parts);
            let jobs: Vec<_> = (0..parts).map(|p| { let q = &q; s.spawn(move || { let mut best = Best::new(most * 2); self.scan(v, q, look.kind, now, p * each, ((p + 1) * each).min(all), &mut best); best }) }).collect();
            for j in jobs { if let Ok(b) = j.join() { for x in b.0 { best.offer(x.0, || Some(x.1)) } } }
        });
        for (of, items) in &self.read {
            for i in items {
                let Some(rank) = q.rank(&i.name).filter(|_| fits(look.kind, shown(&i.name), i.at)) else { continue };
                best.offer(rank + self.place(v, *of) + fresh(i.at, now), || self.lives(v, *of).then(|| (*of, i.name.to_vec(), i.at)));
            }
        }
        let mut found = best.0;
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.1.cmp(&b.1.1)));
        found.into_iter().filter_map(|(rank, (of, name, at))| {
            let (dir, name) = (self.path(v, of)?, String::from_utf8_lossy(shown(&name)).into_owned());
            Some((rank, Found { path: if dir.ends_with('\\') { format!("{dir}{name}") } else { format!("{dir}\\{name}") }, name, folder: at & FOLDER != 0, age: now.saturating_sub(at & !FOLDER) as f32 / 1440., far: self.up(v, of).0 & FAR != 0 }))
        }).take(most).collect()
    }
    fn place(&self, v: &View, of: u32) -> i32 { if self.up(v, of).0 & FAR != 0 { -500 } else { 0 } }
    #[allow(clippy::too_many_arguments)]
    fn scan(&self, v: &View, q: &Words, kind: Kind, now: u32, from: u32, to: u32, best: &mut Best) {
        let mut take = |i: u32, name: &[u8]| {
            let (Some(of), Some(at)) = (v.of.get(i), v.at.get(i)) else { return };
            if !fits(kind, shown(name), at) { return }
            let Some(rank) = q.rank(name) else { return };
            best.offer(rank + self.place(v, of) + fresh(at, now), || (!self.read.contains_key(&of) && self.lives(v, of)).then(|| (of, name.to_vec(), at)));
        };
        let Some(needle) = q.longest() else { for i in from..to { take(i, v.name(i)) } return };
        let end = v.start.get(to).map_or(v.names.len(), |s| s as usize).min(v.names.len());
        let (mut at, mut i) = (v.start.get(from).map_or(end, |s| s as usize), from);
        while let Some(hit) = v.names.get(at..end).and_then(|h| find(h, needle)).map(|h| h + at) {
            // Hits only move forward, so the name they are in is never far.
            let mut step = 1;
            while i + step < to && v.start.get(i + step).is_some_and(|s| s as usize <= hit) { i += step; step *= 2 }
            while step > 0 { if i + step < to && v.start.get(i + step).is_some_and(|s| s as usize <= hit) { i += step } else { step /= 2 } }
            take(i, v.name(i));
            // On with the next name.
            at = v.start.get(i + 1).map_or(end, |s| s as usize).max(hit + 1);
            i += 1;
        }
    }
}

/// Points for having changed lately.
fn fresh(at: u32, now: u32) -> i32 { match now.saturating_sub(at & !FOLDER) / 1440 { 0..=1 => 120, 2..=7 => 90, 8..=30 => 60, 31..=180 => 30, _ => 0 } }
fn fits(kind: Kind, name: &[u8], at: u32) -> bool {
    match kind { Kind::All => true, Kind::Folders => at & FOLDER != 0, k => at & FOLDER == 0 && name.iter().rposition(|b| *b == b'.').is_some_and(|i| i > 0 && k.has(&name[i + 1..])) }
}

type Hit = (u32, Vec<u8>, u32);
/// The best few so far.
struct Best(Vec<(i32, Hit)>, usize, i32);
impl Best {
    fn new(most: usize) -> Self { Self(Vec::with_capacity(most * 2), most, i32::MIN) }
    /// `what` may still say no, and is only asked if the rank is good enough.
    fn offer(&mut self, rank: i32, what: impl FnOnce() -> Option<Hit>) {
        if rank <= self.2 { return }
        let Some(w) = what() else { return };
        self.0.push((rank, w));
        if self.0.len() < self.1 * 2 { return }
        self.0.sort_by_key(|x| std::cmp::Reverse(x.0));
        self.0.truncate(self.1);
        self.2 = self.0[self.1 - 1].0;
    }
}

/// What was typed, in lower case and without accents.
struct Words { whole: Vec<u8>, words: Vec<Vec<u8>> }
impl Words {
    fn new(s: &str) -> Self {
        let whole = fold(s.trim());
        let mut words: Vec<Vec<u8>> = whole.split_whitespace().map(|w| w.as_bytes().to_vec()).collect();
        words.sort_by_key(|w| std::cmp::Reverse(w.len()));
        Self { whole: whole.into_bytes(), words }
    }
    fn longest(&self) -> Option<&[u8]> { self.words.first().map(Vec::as_slice) }
    /// A quick measure of how well a name fits. The few best are compared more carefully later. Every word must be in it.
    fn rank(&self, name: &[u8]) -> Option<i32> {
        let Some(first) = self.longest() else { return Some(0) };
        let hit = find(name, first)?;
        if self.words[1..].iter().any(|w| find(name, w).is_none()) { return None }
        // The second spelling counts like the first.
        let split = name.iter().position(|b| *b == ALIAS);
        let (name, hit) = match split { Some(s) if hit > s => (&name[s + 1..], hit - s - 1), Some(s) => (&name[..s], hit), None => (name, hit) };
        let starts = name.len() >= self.whole.len() && name[..self.whole.len()].eq_ignore_ascii_case(&self.whole);
        let ends = || name.len() == self.whole.len() || name[self.whole.len()..].iter().filter(|b| **b == b'.').count() == 1 && name[self.whole.len()] == b'.';
        let word = || hit == 0 || !name[hit - 1].is_ascii_alphanumeric() || name[hit].is_ascii_uppercase() && name[hit - 1].is_ascii_lowercase();
        let base = if starts && ends() { 1000 } else if starts { 600 } else if word() { 400 } else { 200 };
        Some(base - (name.len() as i32).min(80))
    }
}

/// Where a text in lower case starts in another, whatever the case there.
fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    let (first, last, gap) = (*n.first()? | 32, *n.last()? | 32, n.len() - 1);
    let ends = h.len().checked_sub(gap)?;
    let same = |i: usize| h[i..i + n.len()].eq_ignore_ascii_case(n);
    const STEP: usize = 32;
    let mut i = 0;
    // Simple enough for the compiler to compare 32 places at once.
    while i + STEP <= ends {
        let (a, z): (&[u8; STEP], &[u8; STEP]) = (h[i..i + STEP].try_into().unwrap(), h[i + gap..i + gap + STEP].try_into().unwrap());
        let mut any = 0u8;
        for k in 0..STEP { any |= ((a[k] | 32 == first) & (z[k] | 32 == last)) as u8 }
        if any != 0 { for k in 0..STEP { if a[k] | 32 == first && z[k] | 32 == last && same(i + k) { return Some(i + k) } } }
        i += STEP;
    }
    (i..ends).find(|i| same(*i))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str) -> Entry { Entry { name: name.into(), ..Default::default() } }
    fn dir(name: &str, id: u64) -> Entry { Entry { name: name.into(), id, folder: true, enter: true, ..Default::default() } }
    fn bytes(b: &Builder) -> Vec<u8> { let mut v = vec![]; b.write(Mark { journal: 7, next: 9, walked: 5 }, &mut v).unwrap(); v }
    fn look(text: &str, kind: Kind) -> Look { Look { text: text.into(), kind } }
    fn paths(c: &Changes, v: &View, text: &str) -> Vec<String> { let mut p: Vec<String> = c.search(v, &look(text, Kind::All), 100, 40).into_iter().map(|f| f.1.path).collect(); p.sort(); p }

    /// C:\Work\Plan 2024.docx, C:\Work\Old\Café.txt, C:\Windows\plan.dll and more.
    fn sample() -> Vec<u8> {
        let mut b = Builder::new("C:", 5);
        let top = b.add(0, &[dir("Work", 10), dir("Windows", 11), dir("node_modules", 12), file("pagefile.sys")]);
        assert_eq!(top.iter().map(|t| t.1).collect::<Vec<_>>(), [0, 1], "node_modules is found, but not looked into");
        let work = b.add(top[0].0, &[file("Plan 2024.docx"), dir("Old", 13), file("App.lnk"), file("~$Plan.docx"), file("photo.JPG")]);
        b.add(work[0].0, &[file("Café.txt"), file("Überplan.pdf")]);
        assert!(b.add(top[1].0, &[file("plan.dll"), dir("Temp", 14)]).is_empty(), "Temp is skipped in there");
        bytes(&b)
    }

    #[test]
    fn finds_any_part_of_a_name() {
        let b = sample();
        let (v, c) = (View::new(&b).unwrap(), Changes::default());
        assert_eq!((v.mark, v.root()), (Mark { journal: 7, next: 9, walked: 5 }, "C:"));
        assert_eq!(paths(&c, &v, "lan"), ["C:\\Windows\\plan.dll", "C:\\Work\\Old\\Überplan.pdf", "C:\\Work\\Plan 2024.docx"]);
        assert_eq!(paths(&c, &v, "2024 PLAN"), ["C:\\Work\\Plan 2024.docx"]);
        assert_eq!(paths(&c, &v, "cafe"), ["C:\\Work\\Old\\Café.txt"]);
        assert_eq!(paths(&c, &v, "CAFÉ"), ["C:\\Work\\Old\\Café.txt"]);
        assert_eq!(paths(&c, &v, "über"), ["C:\\Work\\Old\\Überplan.pdf"]);
        assert_eq!(paths(&c, &v, "node_mod"), ["C:\\node_modules"]);
        for q in [".lnk", "~$", "zzz", "plan 2025"] { assert!(paths(&c, &v, q).is_empty(), "{q}") }
        // The user's own files come before those of Windows, even if the name fits a little less.
        assert_eq!(c.search(&v, &look("plan", Kind::All), 100, 40)[0].1.name, "Plan 2024.docx");
    }
    #[test]
    fn filters_by_kind() {
        let b = sample();
        let (v, c) = (View::new(&b).unwrap(), Changes::default());
        let names = |t: &str, k| { let mut n: Vec<_> = c.search(&v, &look(t, k), 100, 40).into_iter().map(|f| f.1.name).collect(); n.sort(); n };
        assert_eq!(names("", Kind::Pictures), ["photo.JPG"]);
        assert_eq!(names("o", Kind::Folders), ["Old", "Windows", "Work", "node_modules"]);
        assert_eq!(names("plan", Kind::Documents), ["Plan 2024.docx", "Überplan.pdf"]);
        assert!(names("plan", Kind::Videos).is_empty());
    }
    #[test]
    fn follows_what_changes() {
        let b = sample();
        let v = View::new(&b).unwrap();
        let mut c = Changes::default();
        let id = |c: &Changes, id| c.dir(&v, id).unwrap();
        // A file is renamed, and a folder with something in it is new.
        let new = c.set(&v, id(&c, 10), &[file("Budget.xlsx"), dir("Old", 13), dir("New", 20)]);
        assert_eq!(new.len(), 1);
        assert!(c.set(&v, new[0], &[file("fresh.txt")]).is_empty());
        c.settle(&v);
        assert!(paths(&c, &v, "2024").is_empty());
        assert_eq!([paths(&c, &v, "budget"), paths(&c, &v, "fresh"), paths(&c, &v, "cafe")].concat(), ["C:\\Work\\Budget.xlsx", "C:\\Work\\New\\fresh.txt", "C:\\Work\\Old\\Café.txt"]);
        // A folder moves elsewhere with what is in it, whichever of the two is read first.
        assert!(c.set(&v, id(&c, 10), &[file("Budget.xlsx"), dir("New", 20)]).is_empty());
        assert!(c.set(&v, id(&c, 20), &[file("fresh.txt"), dir("Older", 13)]).is_empty());
        c.settle(&v);
        assert_eq!(paths(&c, &v, "cafe"), ["C:\\Work\\New\\Older\\Café.txt"]);
        // It is deleted, with all that is in it.
        c.set(&v, id(&c, 10), &[file("Budget.xlsx")]);
        c.settle(&v);
        assert!(paths(&c, &v, "cafe").is_empty() && paths(&c, &v, "fresh").is_empty() && c.dir(&v, 20).is_none());
        // It comes back from the bin, so it has to be read again.
        assert_eq!(c.set(&v, id(&c, 10), &[file("Budget.xlsx"), dir("New", 20)]).len(), 1);
        // Written as one, all of it is still true, and folders keep their numbers.
        c.settle(&v);
        let merged = bytes(&c.merge(&v));
        let (m, none) = (View::new(&merged).unwrap(), Changes::default());
        for q in ["budget", "cafe", "plan", "new", "work", "photo"] { assert_eq!(paths(&c, &v, q), paths(&none, &m, q), "{q}") }
        assert_eq!(none.dir(&m, 10), c.dir(&v, 10));
        assert_eq!((none.dir(&m, 13), none.dir(&m, 0)), (None, None));
    }
    #[test]
    fn a_damaged_file_does_no_harm() {
        let b = sample();
        assert!(View::new(&[]).is_none() && View::new(&b[..b.len() - 1]).is_none());
        for i in 64..b.len() {
            let mut b = b.clone();
            b[i] ^= 0xff;
            if let Some(v) = View::new(&b) { for q in ["plan", "o", ""] { Changes::default().search(&v, &look(q, Kind::All), 100, 40); } }
        }
    }
    #[test]
    fn finding_agrees_with_the_simple_way() {
        let h = "aXbxAbc-The Quick Brown fox jumps over the LAZY dog and Runs far away_quick@BROWN`end".as_bytes();
        let low = h.to_ascii_lowercase();
        for from in 0..low.len() { for to in from + 1..=low.len().min(from + 40) { let n = &low[from..to]; assert_eq!(find(h, n), low.windows(n.len()).position(|w| w == n)) } }
        assert!(find(b"ab", b"abc").is_none() && find(b"", b"a").is_none() && find(b"@", b"`").is_none());
    }
    /// Time for a drive with a million files: cargo test --profile fast -p shell-core million -- --ignored --nocapture
    #[test]
    #[ignore = "measures"]
    fn million() {
        let mut b = Builder::new("C:", 5);
        let dirs = b.add(0, &(0..5000).map(|i| dir(&format!("Folder {i}"), i + 10)).collect::<Vec<_>>());
        for (d, _) in &dirs { b.add(*d, &(0..200).map(|i| file(&format!("Quarterly report {} for client {i}.docx", d * 200 + i))).collect::<Vec<_>>()); }
        let b = bytes(&b);
        println!("{} MB", b.len() >> 20);
        let v = View::new(&b).unwrap();
        for q in ["re", "report", "client 77", "zebra", "999999"] { let t = std::time::Instant::now(); let n = Changes::default().search(&v, &look(q, Kind::All), 100, 40).len(); println!("{q}: {n} in {:?}", t.elapsed()) }
    }
}
