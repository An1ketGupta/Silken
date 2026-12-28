//! What was copied lately. It is only ever in memory.

/// This many stay, besides pinned ones.
pub const LIMIT: usize = 50;
/// Longer texts aren't kept, in bytes. Nobody looks for them by reading.
pub const LONGEST: usize = 200_000;
/// All of them together, without pinned ones.
const TOTAL: usize = 4_000_000;

#[derive(Clone, PartialEq, Eq)]
pub struct Clip { pub text: String, pub pinned: bool, /** When it was copied last, in milliseconds since 1970. */ pub at: i64 }
/// Never tells the text, so that it can't get into a log.
impl std::fmt::Debug for Clip { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Clip of {} bytes", self.text.len()) } }

/// The latest first.
#[derive(Clone, Debug, Default)]
pub struct Clips(Vec<Clip>);

impl Clips {
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn get(&self, at: usize) -> Option<&Clip> { self.0.get(at) }

    /// Something was copied. The same text again only comes to the front.
    pub fn add(&mut self, text: String, now: i64) {
        if text.trim().is_empty() || text.len() > LONGEST { return }
        let pinned = self.0.iter().position(|c| c.text == text).is_some_and(|i| self.0.remove(i).pinned);
        self.0.insert(0, Clip { text, pinned, at: now });
        self.trim();
    }
    fn trim(&mut self) {
        let (mut n, mut bytes) = (0, 0);
        self.0.retain(|c| c.pinned || { n += 1; bytes += c.text.len(); n <= LIMIT && bytes <= TOTAL });
    }
    /// Pinned ones stay until they are let go.
    pub fn pin(&mut self, at: usize) { if let Some(c) = self.0.get_mut(at) { c.pinned ^= true } self.trim() }
    pub fn remove(&mut self, at: usize) { if at < self.0.len() { self.0.remove(at); } }
    /// Forgets everything but pinned ones.
    pub fn clear(&mut self) { self.0.retain(|c| c.pinned) }
    /// There is something that [`Self::clear`] would forget.
    pub fn can_clear(&self) -> bool { self.0.iter().any(|c| !c.pinned) }

    /// Where the texts are that have every word of `query` in them: pinned ones first, then the latest.
    pub fn find(&self, query: &str) -> Vec<usize> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut all: Vec<usize> = (0..self.0.len()).filter(|i| words.is_empty() || { let t = self.0[*i].text.to_lowercase(); words.iter().all(|w| t.contains(w)) }).collect();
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
        let mut all: Vec<&Clip> = self.0.iter().filter(|c| has(&c.text[..c.text.floor_char_boundary(NEAR)].to_lowercase())).collect();
        all.sort_by_key(|c| !c.pinned);
        all.into_iter().take(most).map(|c| {
            let near = &c.text[..c.text.floor_char_boundary(NEAR)];
            let line = near.lines().find(|l| { let l = l.to_lowercase(); words.iter().any(|w| l.contains(w)) }).unwrap_or(near);
            (c, preview(line).lines().next().unwrap_or_default().into())
        }).collect()
    }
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
    fn texts(c: &Clips, query: &str) -> Vec<String> { c.find(query).into_iter().map(|i| c.get(i).unwrap().text.clone()).collect() }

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
        assert_eq!(c.find("").len(), LIMIT + 1);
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
        assert_eq!(c.find("").len(), TOTAL / (LONGEST - 8));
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
    fn never_prints_what_was_copied() { assert!(!format!("{:?}", clips(&["secret"])).contains("secret")) }
}
