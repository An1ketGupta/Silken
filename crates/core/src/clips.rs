//! What was copied lately: texts, files and pictures. It is only ever in memory.
use std::sync::Arc;

/// This many stay, besides pinned ones.
pub const LIMIT: usize = 50;
/// Longer texts aren't kept, in bytes. Nobody looks for them by reading.
pub const LONGEST: usize = 200_000;
/// All of them together, without pinned ones.
const TOTAL: usize = 4_000_000;
/// Pictures take far more, so fewer of them stay.
const PICTURES: usize = 12;
/// All pictures together, as files. A single one may not be larger either.
pub const PICTURE_BYTES: usize = 40_000_000;

/// A copied picture: as a PNG file, to copy it again, and small, to look at. The small one is premultiplied BGRA.
#[derive(PartialEq, Eq)]
pub struct Picture { pub size: (u32, u32), pub file: Vec<u8>, pub small: (u32, u32), pub pixels: Vec<u8> }
impl std::fmt::Debug for Picture { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Picture of {} bytes", self.file.len()) } }

/// What was copied, besides a text.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum What { #[default] Text, /** Their paths. */ Files(Vec<String>), Picture(Arc<Picture>) }

/// Something that an app has just copied. None is something that isn't kept, such as a text that is too long.
#[derive(Clone, PartialEq, Eq)]
pub enum Copy { Text(String), Files(Vec<String>), Picture(Arc<Picture>), Other }
/// Never tells what it is, so that it can't get into a log.
impl std::fmt::Debug for Copy { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(match self { Self::Text(_) => "Text", Self::Files(_) => "Files", Self::Picture(_) => "Picture", Self::Other => "Other" }) } }

/// What something copied is, and what can be picked to see only those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Text, Link, Colour, File, Picture }
impl Kind { pub const ALL: [Self; 5] = [Self::Text, Self::Link, Self::Colour, Self::File, Self::Picture]; }

#[derive(Clone, PartialEq, Eq)]
pub struct Clip { /** For files their paths, one on each line, and nothing for a picture. */ pub text: String, pub what: What, pub pinned: bool, /** When it was copied last, in milliseconds since 1970. */ pub at: i64 }
/// Never tells the text, so that it can't get into a log.
impl std::fmt::Debug for Clip { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Clip of {} bytes", self.text.len()) } }

/// The latest first.
#[derive(Clone, Debug, Default)]
pub struct Clips(Vec<Clip>);

impl Clips {
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn get(&self, at: usize) -> Option<&Clip> { self.0.get(at) }

    /// A text was copied. The same one again only comes to the front.
    pub fn add(&mut self, text: String, now: i64) { if !text.trim().is_empty() && text.len() <= LONGEST { self.put(text, What::Text, now) } }
    /// Something was copied. Returns whether it is kept.
    pub fn take(&mut self, c: Copy, now: i64) -> bool {
        match c {
            Copy::Text(t) => { let fine = !t.trim().is_empty() && t.len() <= LONGEST; self.add(t, now); return fine }
            Copy::Files(f) => { if f.is_empty() { return false } self.put(f.join("\n"), What::Files(f), now) }
            Copy::Picture(p) => { if p.file.len() > PICTURE_BYTES { return false } self.put(String::new(), What::Picture(p), now) }
            Copy::Other => return false,
        }
        true
    }
    fn put(&mut self, text: String, what: What, now: i64) {
        let pinned = self.0.iter().position(|c| c.text == text && c.what == what).is_some_and(|i| self.0.remove(i).pinned);
        self.0.insert(0, Clip { text, what, pinned, at: now });
        self.trim();
    }
    fn trim(&mut self) {
        let (mut n, mut bytes, mut pictures, mut large) = (0, 0, 0, 0);
        self.0.retain(|c| c.pinned || {
            n += 1;
            bytes += c.text.len();
            if let What::Picture(p) = &c.what { pictures += 1; large += p.file.len(); if pictures > PICTURES || large > PICTURE_BYTES { return false } }
            n <= LIMIT && bytes <= TOTAL
        });
    }
    /// Pinned ones stay until they are let go.
    pub fn pin(&mut self, at: usize) { if let Some(c) = self.0.get_mut(at) { c.pinned ^= true } self.trim() }
    pub fn remove(&mut self, at: usize) { if at < self.0.len() { self.0.remove(at); } }
    /// Forgets everything but pinned ones.
    pub fn clear(&mut self) { self.0.retain(|c| c.pinned) }
    /// There is something that [`Self::clear`] would forget.
    pub fn can_clear(&self) -> bool { self.0.iter().any(|c| !c.pinned) }

    /// Where those are that have every word of `query` in them: pinned ones first, then the latest. `only` is what they have to be.
    pub fn find(&self, query: &str, only: Option<Kind>) -> Vec<usize> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let fits = |c: &Clip| only.is_none_or(|k| c.kind() == k) && (words.is_empty() || { let t = c.text.to_lowercase(); words.iter().all(|w| t.contains(w)) });
        let mut all: Vec<usize> = (0..self.0.len()).filter(|i| fits(&self.0[*i])).collect();
        all.sort_by_key(|i| !self.0[*i].pinned);
        all
    }
}

/// How much of a long text the launcher looks through, in bytes, as it does so with every key.
const NEAR: usize = 10_000;

impl Clips {
    /// The texts with every word of `query` near their start, and for each the first line with one of the words: pinned ones first, then the latest.
    pub fn search(&self, query: &str, most: usize) -> Vec<(&Clip, String)> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() { return vec![] }
        let has = |t: &str| words.iter().all(|w| t.contains(w));
        let mut all: Vec<&Clip> = self.0.iter().filter(|c| c.what == What::Text && has(&c.text[..c.text.floor_char_boundary(NEAR)].to_lowercase())).collect();
        all.sort_by_key(|c| !c.pinned);
        all.into_iter().take(most).map(|c| {
            let near = &c.text[..c.text.floor_char_boundary(NEAR)];
            let line = near.lines().find(|l| { let l = l.to_lowercase(); words.iter().any(|w| l.contains(w)) }).unwrap_or(near);
            (c, preview(line).lines().next().unwrap_or_default().into())
        }).collect()
    }
}

impl Clip {
    pub fn kind(&self) -> Kind {
        match self.what { What::Files(_) => Kind::File, What::Picture(_) => Kind::Picture, What::Text if is_link(&self.text) => Kind::Link, What::Text if colour(&self.text).is_some() => Kind::Colour, What::Text => Kind::Text }
    }
}

/// A web address and nothing else.
pub fn is_link(text: &str) -> bool {
    let t = text.trim();
    if t.len() > 2000 || t.contains(|c: char| c.is_whitespace() || c.is_control()) { return false }
    let low = t[..t.floor_char_boundary(8)].to_lowercase();
    let site = if low.starts_with("https://") { &t[8..] } else if low.starts_with("http://") { &t[7..] } else if low.starts_with("www.") { t } else { return false };
    site.split(['/', '?', '#']).next().is_some_and(|s| s.len() > 2 && !s.starts_with('.') && !s.ends_with('.'))
}
/// The site a link leads to, and what follows it.
pub fn site(link: &str) -> (&str, &str) {
    let t = link.trim();
    let t = t.split_once("://").map_or(t, |p| p.1);
    let (site, more) = t.split_at(t.find(['/', '?', '#']).unwrap_or(t.len()));
    // Whoever is named before an @ isn't the site.
    (site.rsplit('@').next().unwrap_or(site).trim_start_matches("www."), if more == "/" { "" } else { more })
}
/// A colour as it is written for the web, such as #1E90FF or rgb(30, 144, 255).
pub fn colour(text: &str) -> Option<[u8; 3]> {
    let t = text.trim();
    if t.len() > 40 { return None }
    if let Some(h) = t.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
        let at = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
        return match h.len() { 3 | 4 => Some([at(0, 1)? * 17, at(1, 1)? * 17, at(2, 1)? * 17]), 6 | 8 => Some([at(0, 2)?, at(2, 2)?, at(4, 2)?]), _ => None };
    }
    let low = t.to_ascii_lowercase();
    let inside = low.strip_prefix("rgba(").or(low.strip_prefix("rgb("))?.strip_suffix(')')?;
    let n: Vec<&str> = inside.split([',', ' ', '/']).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&n.len()) { return None }
    Some([n[0].parse().ok()?, n[1].parse().ok()?, n[2].parse().ok()?])
}

/// The beginning of a text as it fits on a card: without empty lines and the space before each line.
pub fn preview(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()).take(5) {
        if !out.is_empty() { out.push('\n') }
        out.extend(line.chars().map(|c| if c.is_control() { ' ' } else { c }).take(120));
    }
    out
}

/// What the app that copied something says about it: the names of formats that ask others to leave it alone, and the
/// number in "CanIncludeInClipboardHistory", if it is there.
pub fn is_private(asks_to_skip: bool, can_include: Option<u32>) -> bool { asks_to_skip || can_include == Some(0) }

#[cfg(test)]
mod tests {
    use super::*;
    fn clips(texts: &[&str]) -> Clips { let mut c = Clips::default(); for (i, t) in texts.iter().enumerate() { c.add(t.to_string(), i as i64) } c }
    fn texts(c: &Clips, query: &str) -> Vec<String> { c.find(query, None).into_iter().map(|i| c.get(i).unwrap().text.clone()).collect() }

    #[test]
    fn the_latest_first_and_nothing_twice() {
        let c = clips(&["one", "two", "  \n", "one"]);
        assert_eq!(texts(&c, ""), ["one", "two"]);
        assert_eq!(c.get(0).unwrap().at, 3);
        assert!(clips(&[&"x".repeat(LONGEST + 1)]).is_empty());
    }
    #[test]
    fn pins_come_first_and_survive() {
        let mut c = clips(&["keep", "a", "b"]);
        c.pin(2);
        assert_eq!(texts(&c, ""), ["keep", "b", "a"]);
        for i in 0..LIMIT + 5 { c.add(format!("n{i}"), 9) }
        assert_eq!(c.find("", None).len(), LIMIT + 1);
        c.add("keep".into(), 10);
        assert!(c.get(0).unwrap().pinned, "copying it again keeps the pin");
        assert!(c.can_clear());
        c.clear();
        assert_eq!(texts(&c, ""), ["keep"]);
        assert!(!c.can_clear());
        c.remove(0);
        assert!(c.is_empty());
    }
    #[test]
    fn much_text_pushes_out_old_text() {
        let mut c = Clips::default();
        for i in 0..30 { c.add(format!("{i}{}", "x".repeat(LONGEST - 10)), 0) }
        assert_eq!(c.find("", None).len(), TOTAL / (LONGEST - 8));
    }
    #[test]
    fn finds_all_words_in_any_order() {
        let c = clips(&["Meet at Größe Café", "cafe", "at the café"]);
        assert_eq!(texts(&c, "CAFÉ at"), ["at the café", "Meet at Größe Café"]);
        assert!(texts(&c, "nothing").is_empty());
    }
    #[test]
    fn the_launcher_shows_the_line_that_fits() {
        let mut c = clips(&["first\n   The Größe is 5\nlast", "größe", "other"]);
        c.pin(2);
        let found = |c: &Clips, q: &str, n| c.search(q, n).into_iter().map(|x| x.1).collect::<Vec<_>>();
        assert_eq!(found(&c, "GRÖSSE", 9), Vec::<String>::new());
        assert_eq!(found(&c, "größe", 9), ["The Größe is 5", "größe"]);
        assert_eq!(found(&c, "größe", 1).len(), 1);
        assert_eq!(found(&c, "last größe", 9), ["The Größe is 5"]);
        assert!(found(&c, " ", 9).is_empty());
        assert!(found(&clips(&[&format!("{}é end", "x".repeat(NEAR - 1))]), "end", 9).is_empty(), "only near the start, and never in the middle of a letter");
    }
    #[test]
    fn previews_are_short() {
        assert_eq!(preview("\n   fn main() {\r\n\n\t  run();\n}"), "fn main() {\nrun();\n}");
        assert_eq!(preview(&"é".repeat(500)).chars().count(), 120);
    }
    #[test]
    fn respects_what_apps_ask_for() {
        assert_eq!([(false, None), (false, Some(1)), (false, Some(0)), (true, None), (true, Some(1))].map(|(a, b)| is_private(a, b)), [false, false, true, true, true]);
    }
    #[test]
    fn knows_links_and_colours() {
        for (t, k) in [("https://example.com/a?b=c", Kind::Link), (" www.example.com ", Kind::Link), ("HTTP://a.b", Kind::Link), ("https://", Kind::Text), ("see https://example.com", Kind::Text), ("www.", Kind::Text), ("#1e90FF", Kind::Colour), ("#abc", Kind::Colour), ("#abcde", Kind::Text), ("#größe", Kind::Text), ("rgb(30, 144, 255)", Kind::Colour), ("rgba(1 2 3 / 0.5)", Kind::Colour), ("rgb(1, 2)", Kind::Text), ("rgb(300, 1, 1)", Kind::Text), ("größe", Kind::Text)] { assert_eq!(clips(&[t]).get(0).unwrap().kind(), k, "{t}") }
        assert_eq!([colour("#1e90FF"), colour("#fa0"), colour("rgb(30,144,255)")], [Some([30, 144, 255]), Some([255, 170, 0]), Some([30, 144, 255])]);
        assert_eq!([site("https://www.example.com/a/b?c"), site("http://safe.com@bad.com/"), site("example.com")], [("example.com", "/a/b?c"), ("bad.com", ""), ("example.com", "")]);
    }
    fn picture(n: usize, id: u8) -> Copy { Copy::Picture(Arc::new(Picture { size: (1, 1), file: vec![id; n], small: (1, 1), pixels: vec![0; 4] })) }
    #[test]
    fn keeps_files_and_a_few_pictures() {
        let mut c = clips(&["a text", "#fff"]);
        assert!(c.take(Copy::Files(vec![r"C:\a\Plan.pdf".into(), r"C:\b.txt".into()]), 5) && !c.take(Copy::Files(vec![]), 5) && !c.take(Copy::Other, 5) && !c.take(Copy::Text("  ".into()), 5));
        for i in 0..PICTURES as u8 + 4 { assert!(c.take(picture(10, i), 6)) }
        // The same one again only comes to the front.
        c.take(picture(10, PICTURES as u8), 7);
        assert_eq!(Kind::ALL.map(|k| c.find("", Some(k)).len()), [1, 0, 1, 1, PICTURES]);
        assert_eq!((c.find("plan", None).len(), c.find("plan", Some(Kind::Text)).len()), (1, 0));
        assert!(c.search("plan", 9).is_empty(), "the launcher only offers texts");
        assert!(!c.take(picture(PICTURE_BYTES + 1, 0), 8));
        for i in 0..5 { c.take(picture(PICTURE_BYTES / 3, i), 9); }
        assert_eq!(c.find("", Some(Kind::Picture)).len(), 3);
        assert!(!format!("{:?} {:?}", picture(3, 0), c).contains("Plan"));
    }
    #[test]
    fn never_prints_what_was_copied() { assert!(!format!("{:?}", clips(&["secret"])).contains("secret")) }
}
