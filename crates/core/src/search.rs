//! What the launcher finds, and in which order.
use crate::{apps::App, calc, calendar::long_ago, pages::PAGES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Open {
    Copy(String),
    App(App),
    Page(&'static str),
    File { path: String, folder: bool },
    /// A web address that was typed.
    Site(String),
    Web(String),
}

/// What to look for. All but `Apps` and `Inside` are found by the ending of the name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind { #[default] All, Apps, Folders, Documents, Pictures, Videos, Music, Code, /** Words in documents. */ Inside }
impl Kind {
    pub const EVERY: [(Kind, &str); 9] = [
        (Kind::All, "All"), (Kind::Apps, "Apps"), (Kind::Folders, "Folders"), (Kind::Documents, "Documents"), (Kind::Pictures, "Pictures"), (Kind::Videos, "Videos"), (Kind::Music, "Music"), (Kind::Code, "Code"), (Kind::Inside, "Inside files"),
    ];
    pub fn step(self, by: isize) -> Self { let n = Self::EVERY.len() as isize; Self::EVERY[(self as isize + by).rem_euclid(n) as usize].0 }
    /// Whether files with this ending belong to it.
    pub fn has(self, end: &[u8]) -> bool {
        let all: &[&str] = match self {
            Kind::Documents => &["pdf", "doc", "docx", "docm", "odt", "rtf", "txt", "md", "xls", "xlsx", "xlsm", "ods", "csv", "ppt", "pptx", "odp", "epub", "tex", "one", "pages", "key", "numbers"],
            Kind::Pictures => &["jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "bmp", "tif", "tiff", "svg", "ico", "psd", "raw", "dng", "cr2", "nef", "arw", "ai", "xcf"],
            Kind::Videos => &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "mpg", "mpeg", "flv", "3gp", "m2ts"],
            Kind::Music => &["mp3", "flac", "wav", "m4a", "ogg", "opus", "aac", "wma", "aiff", "mid"],
            Kind::Code => &["rs", "py", "js", "ts", "jsx", "tsx", "c", "h", "cpp", "hpp", "cc", "cs", "java", "kt", "go", "rb", "php", "swift", "html", "css", "scss", "json", "toml", "yaml", "yml", "xml", "sql", "sh", "ps1", "bat", "lua", "dart", "vue", "svelte", "ipynb", "r", "zig"],
            _ => return false,
        };
        all.iter().any(|x| x.as_bytes().eq_ignore_ascii_case(end))
    }
}

/// A search for files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look { pub text: String, pub kind: Kind }

#[derive(Clone, Debug, PartialEq)]
pub struct Hit { pub open: Open, pub name: String, pub detail: String }

/// The day a time is in, counted as the file index does.
fn day(at: u64) -> u32 { (at / 86400) as u32 + 25569 }

impl Hit { pub fn id(&self) -> String { self.open.id() } }
impl Open {
    /// Stays the same while the list around it changes.
    pub fn id(&self) -> String {
        match self {
            Open::Copy(_) => "calc".into(),
            Open::App(a) => format!("app:{}", a.key),
            Open::Page(p) => (*p).into(),
            Open::File { path, .. } => format!("file:{}", path.to_lowercase()),
            Open::Site(_) => "site".into(),
            Open::Web(_) => "web".into(),
        }
    }
}

/// A file or folder that was found. `age` is in days since it last changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub path: String, pub name: String, pub folder: bool, pub age: f32, /** In a folder of Windows or of a program, where people rarely look. */ pub far: bool }

/// How often each result was opened. Kept only on this PC.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History { used: BTreeMap<String, Use> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Use {
    score: f32,
    day: u32,
    /// When it was opened last, in seconds since 1970. 0 if an earlier version noted it.
    at: u64,
    /// A file's path as it is written, because the name it is kept under is in lower case.
    #[serde(skip_serializing_if = "String::is_empty")]
    path: String,
}

/// Days after which an old visit counts half.
const HALF: f32 = 30.;
const MOST: usize = 300;

impl History {
    fn now(&self, id: &str, day: u32) -> f32 {
        self.used.get(id).filter(|u| u.score.is_finite()).map_or(0., |u| u.score * 0.5f32.powf(day.saturating_sub(u.day) as f32 / HALF))
    }
    /// Notes that something was opened, at a time in seconds since 1970. Searches and answers aren't kept.
    pub fn note(&mut self, open: &Open, at: u64) {
        let path = match open { Open::App(_) | Open::Page(_) => String::new(), Open::File { path, .. } => path.clone(), Open::Copy(_) | Open::Site(_) | Open::Web(_) => return };
        let (id, day) = (open.id(), day(at));
        let score = self.now(&id, day) + 1.;
        self.used.insert(id, Use { score, day, at, path });
        while self.used.len() > MOST {
            let least = self.used.keys().min_by(|a, b| self.now(a, day).total_cmp(&self.now(b, day))).unwrap().clone();
            self.used.remove(&least);
        }
    }
    /// Forgets one thing, by the id of its [`Hit`].
    pub fn remove(&mut self, id: &str) -> bool { self.used.remove(id).is_some() }
    /// Forgets files that are gone.
    pub fn drop_files(&mut self, gone: &[String]) -> bool { let n = self.used.len(); self.used.retain(|_, u| u.path.is_empty() || !gone.contains(&u.path)); self.used.len() != n }

    /// Follows a file or folder that got another name.
    pub fn moved(&mut self, from: &str, to: &str) -> bool {
        let there: Vec<(String, String)> = self.used.iter().filter(|u| !u.1.path.is_empty()).filter_map(|(id, u)| Some((id.clone(), crate::peek::moved(&u.path, from, to)?))).collect();
        for (id, path) in &there {
            let Some(u) = self.used.remove(id) else { continue };
            self.used.insert(Open::File { path: path.clone(), folder: false }.id(), Use { path: path.clone(), ..u });
        }
        !there.is_empty()
    }

    /// What was opened last, the latest first, with how long ago that was.
    pub fn recent(&self, apps: &[App], now: u64, most: usize) -> Vec<Hit> {
        let mut all: Vec<(&String, &Use)> = self.used.iter().filter(|u| u.1.at > 0).collect();
        all.sort_by_key(|u| std::cmp::Reverse(u.1.at));
        all.into_iter().filter_map(|(id, u)| {
            let (name, open) = if !u.path.is_empty() { (u.path.rsplit('\\').next()?.to_string(), Open::File { path: u.path.clone(), folder: false }) }
                else if let Some(key) = id.strip_prefix("app:") { let a = apps.iter().find(|a| a.key == key)?; (a.name.clone(), Open::App(a.clone())) }
                else { let p = PAGES.iter().find(|p| p.address == id)?; (p.name.to_string(), Open::Page(p.address)) };
            Some(Hit { open, name, detail: long_ago(now as i64 - u.at as i64) })
        }).take(most).collect()
    }
    /// The files among them.
    pub fn files(&self) -> Vec<String> { self.used.values().filter(|u| u.at > 0 && !u.path.is_empty()).map(|u| u.path.clone()).collect() }
    /// Enough to lift a favourite over a slightly better match, but not over an exact name.
    fn bonus(&self, id: &str, day: u32) -> f32 { (12. * self.now(id, day).ln_1p()).min(30.) }
}

/// Text as part of a web address.
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Lower case, with common accents removed, so "cafe" finds "Café".
pub(crate) fn fold(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à'..='å' => 'a', 'ç' => 'c', 'è'..='ë' => 'e', 'ì'..='ï' => 'i', 'ñ' => 'n', 'ò'..='ö' | 'ø' => 'o', 'ù'..='ü' => 'u', 'ý' | 'ÿ' => 'y', _ => c,
    }).collect()
}

/// Splits "OneNote for Windows10" into one, note, for, windows, 10.
fn words(s: &str) -> Vec<String> {
    let (mut out, mut word, mut last) = (vec![], String::new(), ' ');
    for c in s.chars() {
        let starts = !c.is_alphanumeric() || (c.is_uppercase() && last.is_lowercase()) || (c.is_numeric() != last.is_numeric() && last.is_alphanumeric());
        if starts && !word.is_empty() { out.push(fold(&std::mem::take(&mut word))) }
        if c.is_alphanumeric() { word.push(c) }
        last = c;
    }
    if !word.is_empty() { out.push(fold(&word)) }
    out
}

/// Whether `q` is the start of `word`, allowing one mistake, or two in long words.
/// A mistake is a wrong, missing, extra or swapped letter.
fn nearly_starts(q: &[char], word: &[char]) -> bool {
    let most = match q.len() { 0..=3 => return false, 4..=7 => 1, _ => 2 };
    if word.len() + most < q.len() { return false }
    let word = &word[..word.len().min(q.len() + most)];
    let mut rows = vec![(0..=word.len()).collect::<Vec<usize>>()];
    for i in 1..=q.len() {
        let mut row = vec![i];
        for j in 1..=word.len() {
            let mut d = (rows[i - 1][j - 1] + (q[i - 1] != word[j - 1]) as usize).min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && q[i - 1] == word[j - 2] && q[i - 2] == word[j - 1] { d = d.min(rows[i - 2][j - 2] + 1) }
            row.push(d);
        }
        rows.push(row);
    }
    rows[q.len()].iter().min().is_some_and(|d| *d <= most)
}

/// A search, prepared once and compared with many names.
struct Query { whole: String, words: Vec<String> }

impl Query {
    fn new(q: &str) -> Self { let whole = fold(q.trim()); Self { words: whole.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect(), whole } }

    /// How well a name fits, from 0 to 90, or 130 for the exact name.
    fn score(&self, name: &str) -> Option<f32> {
        let (full, q) = (fold(name), self.whole.as_str());
        if q.is_empty() { return None }
        // Among equal matches, shorter names come first.
        let short = (full.chars().count() as f32 * 0.1).min(5.);
        // Beyond the reach of any favourite.
        if full == q { return Some(130.) }
        if full.starts_with(q) { return Some(90. - short) }
        if self.words.is_empty() { return full.contains(q).then_some(55. - short) }
        let names = words(name);
        // Each typed word must start a different word of the name, in any order.
        let all = |fits: &dyn Fn(&str, &str) -> bool| {
            let mut left: Vec<&String> = names.iter().collect();
            self.words.iter().all(|w| left.iter().position(|n| fits(w, n)).map(|i| left.remove(i)).is_some())
        };
        if all(&|w, n| n.starts_with(w)) { return Some(75. - short) }
        let initials: String = names.iter().filter_map(|w| w.chars().next()).collect();
        if q.chars().count() > 1 && initials.starts_with(q) { return Some(70. - short) }
        if q.chars().count() > 1 && full.contains(q) { return Some(55. - short) }
        // Any part of the name will do, if every word is somewhere in it.
        if self.words.len() > 1 && self.words.iter().all(|w| full.contains(w.as_str())) { return Some(45. - short) }
        let joined: Vec<char> = names.concat().chars().collect();
        let near = |w: &str, n: &str| n.starts_with(w) || nearly_starts(&w.chars().collect::<Vec<_>>(), &n.chars().collect::<Vec<_>>());
        if all(&near) || nearly_starts(&q.chars().filter(|c| c.is_alphanumeric()).collect::<Vec<_>>(), &joined) { return Some(40. - short) }
        None
    }
}

/// Most results of each kind. The calculator and web search add one each.
const APPS: usize = 4;
const SETTINGS: usize = 2;

fn best<T>(all: impl Iterator<Item = (f32, T)>, most: usize) -> Vec<T> {
    let mut v: Vec<_> = all.collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(most).map(|x| x.1).collect()
}

/// Endings of addresses that people type without `www.` or `https://`. None of them is also the ending of a common file.
const ENDS: [&str; 44] = ["com", "org", "net", "io", "dev", "app", "ai", "co", "edu", "gov", "info", "me", "tv", "gg", "xyz", "site", "online", "tech", "cloud", "eu", "uk", "de", "fr", "es", "it", "nl", "be", "ch", "at", "se", "no", "dk", "fi", "pt", "ie", "in", "jp", "kr", "cn", "au", "nz", "ca", "us", "br"];

/// The address to open if this is one, such as `github.com/rust-lang`. Only ever one that a browser opens.
pub fn address(q: &str) -> Option<String> {
    let q = q.trim();
    if q.len() > 2000 || q.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c)) { return None }
    let (scheme, rest) = match q.split_once("://") { Some((s, r)) => { if !["http", "https"].iter().any(|x| s.eq_ignore_ascii_case(x)) { return None } (Some(s.to_lowercase()), r) } None => (None, q) };
    let whole = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match whole.split_once(':') { Some((h, p)) => (h, Some(p)), None => (whole, None) };
    if port.is_some_and(|p| p.parse::<u16>().is_err()) { return None }
    let parts: Vec<&str> = host.split('.').collect();
    // An @ would be an email address, or a name before the real address.
    if parts.iter().any(|p| p.is_empty() || p.starts_with('-') || p.ends_with('-') || !p.chars().all(|c| c.is_alphanumeric() || c == '-')) { return None }
    let number = parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok());
    let near = host.eq_ignore_ascii_case("localhost") || number;
    let end = parts.last()?.to_lowercase();
    let known = parts.len() > 1 && (ENDS.contains(&end.as_str()) || parts[0].eq_ignore_ascii_case("www") && parts.len() > 2);
    // 1.2.3.4 alone may be a version, and localhost alone a word.
    if scheme.is_none() && !(known || near && (port.is_some() || rest.len() > whole.len())) || !near && parts.len() < 2 { return None }
    Some(format!("{}://{rest}", scheme.unwrap_or_else(|| if near { "http" } else { "https" }.into())))
}

/// The apps that fit, the best first.
fn apps_for(query: &Query, apps: &[App], history: &History, day: u32, most: usize) -> Vec<Hit> {
    best(apps.iter().filter_map(|a| Some((query.score(&a.name)?, a))).map(|(s, a)| {
        let h = Hit { name: a.name.clone(), detail: "App".into(), open: Open::App(a.clone()) };
        (s + history.bonus(&h.id(), day), h)
    }), most)
}
/// Only apps.
pub fn only_apps(q: &str, apps: &[App], history: &History, day: u32, most: usize) -> Vec<Hit> { apps_for(&Query::new(q), apps, history, day, most) }

fn web(text: &str) -> Hit { Hit { name: format!("Search the web for \u{201C}{text}\u{201D}"), detail: "Default browser".into(), open: Open::Web(text.into()) } }
/// What to offer when nothing of a kind was found.
pub fn nothing(look: &Look) -> Vec<Hit> {
    let text = look.text.trim();
    if text.is_empty() { return vec![] }
    let page = PAGES.iter().find(|p| p.name == "Searching Windows").filter(|_| look.kind == Kind::Inside);
    page.map(|p| Hit { name: "Choose the folders that Windows reads".into(), detail: "Windows settings".into(), open: Open::Page(p.address) }).into_iter().chain([web(text)]).collect()
}

/// Everything that is known at once, before the file index answers.
pub fn instant(q: &str, apps: &[App], history: &History, day: u32) -> Vec<Hit> {
    let text = q.trim();
    if text.is_empty() { return vec![] }
    let query = Query::new(text);
    let mut out = vec![];
    if let Some(a) = calc::answer(text) { out.push(Hit { open: Open::Copy(a.copy), name: format!("= {}", a.shown), detail: "Enter to copy".into() }) }
    if let Some(a) = address(text) { out.push(Hit { name: format!("Open {text}"), detail: "Default browser".into(), open: Open::Site(a) }) }
    out.extend(apps_for(&query, apps, history, day, APPS));
    out.extend(best(PAGES.iter().filter_map(|p| {
        // Extra words count for less than the page's own name, and need three letters.
        let extra = || (query.whole.len() > 2 && query.words.iter().all(|w| p.words.split(' ').chain(p.name.split(' ')).any(|x| fold(x).starts_with(w)))).then_some(35.);
        let s = query.score(p.name).filter(|s| *s > 50. || query.whole.len() > 3).or_else(extra)?;
        Some((s + history.bonus(p.address, day), Hit { name: p.name.into(), detail: "Windows settings".into(), open: Open::Page(p.address) }))
    }), SETTINGS));
    out.push(web(text));
    out
}

/// The name of the folder that something is in.
fn folder_of(path: &str) -> String { std::path::Path::new(path).parent().map(|p| p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())).unwrap_or_default() }
fn file(f: &Found) -> Hit { Hit { name: f.name.clone(), detail: folder_of(&f.path), open: Open::File { path: f.path.clone(), folder: f.folder } } }
/// Files in the order they were found in, for a list that has only those.
pub fn listed(files: &[Found], most: usize) -> Vec<Hit> { files.iter().take(most).map(file).collect() }

/// Adds up to `most` files. They go below everything but the web search, or below that too
/// if it is `chosen`, so the result the user is on never moves.
pub fn with_files(q: &str, mut hits: Vec<Hit>, files: &[Found], history: &History, day: u32, chosen: Option<&str>, most: usize) -> Vec<Hit> {
    let query = Query::new(q);
    let more = best(files.iter().filter_map(|f| {
        let s = query.score(&f.name)?;
        let h = file(f);
        Some((s + history.bonus(&h.id(), day) + 10. * 0.5f32.powf(f.age.max(0.) / HALF) - if f.far { 50. } else { 0. }, h))
    }), most);
    let web = hits.iter().position(|h| matches!(h.open, Open::Web(_))).unwrap_or(hits.len());
    let at = if chosen == Some("web") { hits.len() } else { web };
    hits.splice(at..at, more);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apps() -> Vec<App> {
        ["Google Chrome", "Visual Studio Code", "Notepad", "Notepad++", "Paint", "OneNote", "Calculator", "Word", "WordPad", "Café Player", "Settings", "Windows Terminal"].iter().map(|n| App::new(n, Some(n), None)).collect()
    }
    fn names(q: &str, h: &History) -> Vec<String> { instant(q, &apps(), h, 40_100).into_iter().filter(|x| matches!(x.open, Open::App(_))).map(|x| x.name).collect() }
    fn first(q: &str) -> String { names(q, &History::default()).first().cloned().unwrap_or_default() }

    /// A time on a day.
    fn on(day: u32) -> u64 { (day as u64 + 40_000 - 25569) * 86400 + 60 }

    #[test]
    fn what_was_opened_last_comes_first() {
        let mut h: History = toml::from_str("[used.\"app:paint\"]\nscore = 3.0\nday = 7").unwrap();
        let file = Open::File { path: "C:\\Work\\Plan.docx".into(), folder: false };
        let app = |n: &str| Open::App(App::new(n, Some(n), None));
        h.note(&app("Word"), 1000);
        h.note(&file, 2000);
        h.note(&Open::Page("ms-settings:display"), 3000);
        h.note(&app("Gone since"), 4000);
        h.note(&app("Word"), 5000);
        for o in [Open::Web("secret".into()), Open::Copy("42".into())] { h.note(&o, 6000) }
        let names = |h: &History| h.recent(&apps(), 5000 + 7200, 9).into_iter().map(|x| (x.name, x.detail)).collect::<Vec<_>>();
        let said = names(&h);
        assert_eq!(said.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Word", "Display", "Plan.docx"], "old notes have no time, and a removed app isn't offered");
        assert_eq!(said[0].1, "2 hours ago");
        assert_eq!(h.recent(&apps(), 9000, 1).len(), 1);
        assert!(!toml::to_string(&h).unwrap().contains("secret"));
        assert_eq!(h.files(), ["C:\\Work\\Plan.docx"]);
        assert!(h.moved("c:\\work", "C:\\Done") && !h.moved("C:\\Work", "C:\\Else") && h.now(&Open::File { path: "C:\\Done\\Plan.docx".into(), folder: false }.id(), 0) > 0.);
        assert!(h.moved("C:\\Done", "C:\\Work"));
        assert!(h.drop_files(&h.files()) && !h.drop_files(&["C:\\Work\\Plan.docx".into()]) && h.remove("app:word"));
        assert_eq!(names(&h).len(), 1);
    }
    #[test]
    fn finds_apps_the_way_people_type() {
        for (q, a) in [
            ("chr", "Google Chrome"), ("CHROME", "Google Chrome"), ("vsc", "Visual Studio Code"), ("code", "Visual Studio Code"), ("studio vis", "Visual Studio Code"), ("note", "Notepad"), ("notepad+", "Notepad++"),
            ("word", "Word"), ("cafe", "Café Player"), ("onenote", "OneNote"), ("one note", "OneNote"), ("t", "Windows Terminal"),
        ] { assert_eq!(first(q), a, "{q}") }
    }
    #[test]
    fn web_addresses_are_safe() { assert_eq!(encode("a b&c=é?"), "a%20b%26c%3D%C3%A9%3F") }
    #[test]
    fn small_typos_are_forgiven() {
        for (q, a) in [("chrmoe", "Google Chrome"), ("chrom3", "Google Chrome"), ("notpad", "Notepad"), ("noteepad", "Notepad"), ("claculator", "Calculator"), ("terminl", "Windows Terminal"), ("visul stduio", "Visual Studio Code")] { assert_eq!(first(q), a, "{q}") }
        for q in ["pqint3d", "xyz", "zzzzzz", "wrod3x"] { assert_eq!(first(q), "", "{q}") }
    }
    #[test]
    fn favourites_rise_but_exact_names_win() {
        let mut h = History::default();
        for _ in 0..5 { h.note(&Open::App(App::new("Notepad++", None, None)), on(100)) }
        assert_eq!(names("note", &h)[0], "Notepad++");
        assert_eq!(names("notepad", &h)[0], "Notepad");
        assert!(h.now("app:notepad++", 40_160) < h.now("app:notepad++", 40_100) / 3.);
    }
    #[test]
    fn history_stays_small_and_survives_saving() {
        let mut h = History::default();
        for i in 0..400 { h.note(&Open::File { path: format!("C:\\a \"b\"\\{i}.txt"), folder: false }, on(i)) }
        assert!(h.used.len() == MOST && h.now("file:c:\\a \"b\"\\399.txt", 40_399) == 1.);
        assert_eq!(toml::from_str::<History>(&toml::to_string(&h).unwrap()).unwrap(), h);
    }
    #[test]
    fn order_and_the_web_as_a_last_resort() {
        let h = History::default();
        let kinds = |q| instant(q, &apps(), &h, 0).iter().map(|x| match x.open { Open::Copy(_) => 'c', Open::App(_) => 'a', Open::Page(_) => 'p', Open::File { .. } => 'f', Open::Site(_) => 's', Open::Web(_) => 'w' }).collect::<String>();
        assert_eq!(kinds("2+2"), "cw");
        assert_eq!(kinds("qqqq"), "w");
        assert_eq!(kinds("  "), "");
        assert_eq!(kinds("blu"), "ppw");
        assert_eq!(kinds("github.com"), "sw");
    }
    #[test]
    fn web_addresses_open_and_file_names_do_not() {
        for (q, a) in [
            ("github.com", "https://github.com"), ("GitHub.com/rust-lang?x=1#y", "https://GitHub.com/rust-lang?x=1#y"), ("www.example.museum", "https://www.example.museum"), ("http://example.md/a", "http://example.md/a"),
            ("localhost:3000", "http://localhost:3000"), ("192.168.1.1/", "http://192.168.1.1/"), ("bbc.co.uk", "https://bbc.co.uk"), ("https://a.b:8443/c", "https://a.b:8443/c"),
        ] { assert_eq!(address(q).as_deref(), Some(a), "{q}") }
        for q in ["readme.md", "main.rs", "setup.py", "archive.zip", "github", "github .com", "me@example.com", "https://me@example.com", "file://c/x", "javascript://a.com", "ms-settings://x.com", "C:\\a.com", "1.2.3.4", "localhost", "a..com", ".com", "3.5", "a.com:x", "https://", ""] { assert_eq!(address(q), None, "{q}") }
    }
    #[test]
    fn kinds_know_their_files() {
        for (k, end) in [(Kind::Documents, "PDF"), (Kind::Pictures, "jpg"), (Kind::Videos, "mp4"), (Kind::Music, "flac"), (Kind::Code, "rs")] {
            assert!(k.has(end.as_bytes()));
            for (other, _) in Kind::EVERY { assert_eq!(other.has(end.as_bytes()), other == k, "{end}") }
        }
        assert!(Kind::EVERY.iter().enumerate().all(|(i, k)| k.0 as usize == i));
        assert_eq!([Kind::All.step(-1), Kind::Inside.step(1), Kind::All.step(1)], [Kind::Inside, Kind::All, Kind::Apps]);
    }
    #[test]
    fn a_kind_without_results_offers_a_way_on() {
        let kinds = |kind, text: &str| nothing(&Look { text: text.into(), kind }).into_iter().map(|h| h.id()).collect::<Vec<_>>();
        assert_eq!(kinds(Kind::Pictures, "x"), ["web"]);
        assert_eq!(kinds(Kind::Inside, "x"), ["ms-settings:cortana-windowssearch", "web"]);
        assert!(kinds(Kind::Pictures, " ").is_empty());
        let f = Found { path: "C:\\a.txt".into(), name: "a.txt".into(), ..Default::default() };
        assert_eq!(listed(&[f.clone(), f], 1)[0].detail, "C:\\");
    }
    #[test]
    fn settings_pages_by_name_and_by_meaning() {
        let page = |q: &str| instant(q, &[], &History::default(), 0)[0].name.clone();
        for (q, p) in [("wifi", "Wi-Fi"), ("wi-fi", "Wi-Fi"), ("brightness", "Display"), ("uninstall", "Installed apps"), ("dark mode", "Colours"), ("blutooth", "Bluetooth and devices"), ("update", "Windows Update")] { assert_eq!(page(q), p, "{q}") }
    }
    #[test]
    fn late_files_never_move_the_chosen_result() {
        let h = History::default();
        let f = |n: &str, age| Found { path: format!("C:\\Work\\{n}"), name: n.into(), folder: false, age, far: false };
        let files = [f("old report.txt", 900.), f("report.docx", 1.), f("unrelated.txt", 0.)];
        let base = instant("report", &apps(), &h, 0);
        let names = |v: Vec<Hit>| v.into_iter().map(|x| x.name).collect::<Vec<_>>();
        assert_eq!(names(with_files("report", base.clone(), &files, &h, 0, None, 4))[..2], ["report.docx", "old report.txt"]);
        // Any part of a name, but what belongs to a program comes last.
        let odd = [Found { far: true, ..f("report.log", 0.) }, f("myreport-final.pdf", 400.)];
        assert_eq!(names(with_files("report", base.clone(), &odd, &h, 0, None, 4))[0], "myreport-final.pdf");
        assert_eq!(names(with_files("eport nal", instant("eport nal", &[], &h, 0), &odd, &h, 0, None, 4))[0], "myreport-final.pdf");
        let web = with_files("report", base, &files, &h, 0, Some("web"), 1);
        assert!(web.len() == 2 && web[0].id() == "web" && web[1].detail == "Work");
    }
    #[test]
    fn fast_with_many_apps() {
        let many: Vec<App> = (0..1000).map(|i| App::new(&format!("Some Application Number {i}"), None, None)).collect();
        let run = || {
            let t = std::time::Instant::now();
            for q in ["a", "aplication", "number 77", "zzzzzzzz"] { instant(q, &many, &History::default(), 0); }
            t.elapsed()
        };
        // The best of a few, because another program can take the processor during any one of them.
        let best = (0..5).map(|_| run()).min().unwrap();
        assert!(best.as_millis() < 400, "{best:?}");
    }
}
