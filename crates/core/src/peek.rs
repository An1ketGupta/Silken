//! What a preview shows of a file, and which names a file can be given.
pub use crate::shelf::name;

/// A file or folder, as a preview shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek { pub path: String, pub folder: bool, pub size: u64, /** When it was changed, in seconds since 1970. */ pub at: u64, pub inside: Inside }

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Inside {
    /// Nobody has looked yet.
    #[default] Waiting,
    Gone,
    /// Only in the cloud. Looking inside would download it.
    Cloud,
    /// On another computer, which may take long to answer.
    Far,
    Text(Vec<String>),
    /// The first few names, folders before files, and how many there are.
    Names(Vec<(String, bool)>, usize),
    /// What is in it, `w` x `h` premultiplied BGRA pixels.
    Picture((u32, u32), Vec<u8>),
    /// The same, but only its icon.
    Icon((u32, u32), Vec<u8>),
}

/// The folder something is in, or nothing for a drive.
pub fn parent(path: &str) -> Option<&str> { path.trim_end_matches('\\').rsplit_once('\\').map(|x| x.0).filter(|p| !p.is_empty()) }
fn ending(name: &str) -> Option<&str> { name.rsplit_once('.').filter(|x| !x.0.is_empty() && !x.1.is_empty()).map(|x| x.1) }
/// Whether `path` is `inner`, or a folder that has it somewhere inside.
pub fn holds(path: &str, inner: &str) -> bool { under(path, inner).is_some() }
/// What follows `path` in `inner`.
fn under<'a>(path: &str, inner: &'a str) -> Option<&'a str> {
    let path = path.trim_end_matches('\\');
    let rest = inner.get(path.len()..).filter(|r| r.is_empty() || r.starts_with('\\'))?;
    (inner[..path.len()].to_lowercase() == path.to_lowercase()).then_some(rest)
}
/// Where something is after `from` became `to`, if that moved it.
pub fn moved(path: &str, from: &str, to: &str) -> Option<String> { under(from, path).map(|rest| format!("{to}{rest}")) }

/// A size as Explorer writes it.
pub fn size(bytes: u64) -> String {
    let (mut n, mut unit) = (bytes as f64, 0);
    while n >= 999.5 && unit < 4 { n /= 1024.; unit += 1 }
    match unit { 0 => format!("{bytes} byte{}", if bytes == 1 { "" } else { "s" }), _ if n < 9.95 => format!("{n:.1} {}", ["", "KB", "MB", "GB", "TB"][unit]), _ => format!("{n:.0} {}", ["", "KB", "MB", "GB", "TB"][unit]) }
}
impl Peek {
    pub fn new(path: &str) -> Self { Self { path: path.into(), ..Default::default() } }
    pub fn name(&self) -> &str { name(&self.path) }
    /// What it is and how large, in one line.
    pub fn about(&self) -> String {
        match &self.inside {
            Inside::Waiting => String::new(),
            Inside::Gone => "It is no longer there".into(),
            Inside::Far => "On another computer".into(),
            Inside::Names(_, n) => match n { 0 => "Empty folder".into(), 1 => "Folder with 1 item".into(), n => format!("Folder with {n} items") },
            _ if self.folder => "Folder".into(),
            _ => format!("{}, {}", ending(self.name()).filter(|e| e.len() < 9).map_or("File".into(), str::to_uppercase), size(self.size)),
        }
    }
}

/// Endings of files that people can read as they are, besides those of code.
const PLAIN: [&str; 14] = ["txt", "md", "csv", "tsv", "log", "ini", "cfg", "conf", "srt", "vtt", "tex", "diff", "patch", "reg"];
pub fn plain(path: &str) -> bool {
    ending(name(path)).is_some_and(|e| PLAIN.iter().any(|x| x.eq_ignore_ascii_case(e)) || crate::search::Kind::Code.has(e.as_bytes()))
}
/// Lines and letters of a text that a preview has room for.
const LINES: usize = 40;
const LETTERS: usize = 120;
/// The first lines of a text file, from its first bytes. Nothing if it isn't text.
pub fn text(b: &[u8]) -> Option<Vec<String>> {
    let wide = |b: &[u8], join: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| join(*c)).collect::<Vec<_>>());
    let s = match b {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ if b.contains(&0) => return None,
        _ => match std::str::from_utf8(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)) {
            Ok(s) => s.into(),
            // The last letter may be cut in half.
            Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..b.len().min(e.valid_up_to() + if b.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 })]).trim_start_matches('\u{FEFF}').into(),
            // From before Unicode. This is right for most of western Europe.
            Err(_) => b.iter().map(|b| *b as char).collect(),
        },
    };
    let mut out: Vec<String> = s.lines().take(LINES).map(|l| l.replace('\t', "    ").chars().filter(|c| !c.is_control()).take(LETTERS).collect()).collect();
    while out.last().is_some_and(|l: &String| l.trim().is_empty()) { out.pop(); }
    Some(out)
}

/// Why a file stayed as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused { Exists, InUse, Denied, Gone, /** One of the user's or Windows' own main folders. */ Needed, /** It would have been deleted for good. */ NoBin, Stopped, Other }
impl Refused {
    pub fn why(self) -> &'static str {
        match self {
            Refused::Exists => "Something with this name is already in the folder",
            Refused::InUse => "An app is using it. Close it there first",
            Refused::Denied => "Windows didn't allow it. It may be open in an app, or not yours to change",
            Refused::Gone => "It is no longer there",
            Refused::Needed => "Windows and your apps need this folder where it is",
            Refused::NoBin => "This drive has no Recycle Bin, so nothing was deleted",
            Refused::Stopped => "Nothing was deleted",
            Refused::Other => "That didn't work. Try it in Explorer",
        }
    }
}

/// How much of a name to select for typing a new one: all but the ending.
pub fn stem(name: &str, folder: bool) -> usize { if folder { name.len() } else { ending(name).map_or(name.len(), |e| name.len() - e.len() - 1) } }
/// The name to use for what was typed, or why Windows wouldn't take it.
pub fn new_name(typed: &str) -> Result<&str, &'static str> {
    let n = typed.trim();
    if n.is_empty() { return Err("Type a name first") }
    if n.contains(|c: char| "\\/:*?\"<>|".contains(c) || c.is_control()) { return Err("A name can't have any of these: \\ / : * ? \" < > |") }
    if n.ends_with('.') { return Err("A name can't end with a dot") }
    if n.encode_utf16().count() > 255 { return Err("This name is too long") }
    let first = n.split('.').next().unwrap_or(n).trim_end().to_uppercase();
    let numbered = |s: &str| first.strip_prefix(s).is_some_and(|d| d.chars().count() == 1 && d.chars().all(|c| "123456789\u{B9}\u{B2}\u{B3}".contains(c)));
    if ["CON", "PRN", "AUX", "NUL"].contains(&first.as_str()) || numbered("COM") || numbered("LPT") { return Err("Windows keeps this name for itself") }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_what_a_file_is() {
        assert_eq!([0, 1, 999, 1000, 1024, 2_500_000, 15 << 20, 1023 << 20, 3 << 40].map(size), ["0 bytes", "1 byte", "999 bytes", "1.0 KB", "1.0 KB", "2.4 MB", "15 MB", "1.0 GB", "3.0 TB"]);
        let p = |path: &str, inside| Peek { path: path.into(), size: 2048, inside, ..Default::default() }.about();
        assert_eq!(p(r"C:\a\Plan.pdf", Inside::Text(vec![])), "PDF, 2.0 KB");
        assert_eq!(p(r"C:\a\LICENSE", Inside::Cloud), "File, 2.0 KB");
        assert_eq!(p(r"C:\a\.gitignore", Inside::Text(vec![])), "File, 2.0 KB");
        assert_eq!([0, 1, 7].map(|n| p(r"C:\a", Inside::Names(vec![], n))), ["Empty folder", "Folder with 1 item", "Folder with 7 items"]);
    }
    #[test]
    fn knows_what_is_inside_what() {
        assert!(holds(r"C:\Users\Me", r"c:\users\me\Documents") && holds(r"C:\Users\Me\", r"C:\Users\Me") && holds(r"C:\", r"C:\Users"));
        assert!(!holds(r"C:\Users\Me", r"C:\Users\Melanie") && !holds(r"C:\Users\Me", r"C:\Users") && !holds(r"C:\Büro", r"C:\B"));
        assert_eq!((name(r"C:\a\b.txt"), parent(r"C:\a\b.txt"), parent(r"C:\")), ("b.txt", Some(r"C:\a"), None));
        assert_eq!(moved(r"C:\Old\in\x.txt", r"C:\old", r"C:\New").as_deref(), Some(r"C:\New\in\x.txt"));
        assert_eq!(moved(r"C:\Older\x.txt", r"C:\Old", r"C:\New"), None);
    }
    #[test]
    fn reads_the_start_of_a_text() {
        let t = |b: &[u8]| text(b).map(|l| l.join("|"));
        assert_eq!(t(b"one\r\n\ttwo\x07\n\n\n").as_deref(), Some("one|    two"));
        assert_eq!(t("\u{FEFF}Größe".as_bytes()).as_deref(), Some("Größe"));
        assert_eq!(t(&"Größe".as_bytes()[..3]).as_deref(), Some("Gr"), "cut in the middle of a letter");
        assert_eq!(t(&[b"\xEF\xBB\xBF", &"Größe".as_bytes()[..3]].concat()).as_deref(), Some("Gr"));
        assert_eq!(t(b"Gr\xF6\xDFe").as_deref(), Some("Größe"));
        assert_eq!(t(&[0xFF, 0xFE, b'H', 0, b'i', 0]).as_deref(), Some("Hi"));
        assert_eq!(t(b"MZ\0\0"), None);
        assert_eq!(text("x\n".repeat(500).as_bytes()).unwrap().len(), LINES);
        assert_eq!(text(&[b'y'; 9000]).unwrap()[0].len(), LETTERS);
        assert!(plain(r"C:\a\Notes.TXT") && plain("main.rs") && !plain("photo.jpg") && !plain(r"C:\some.txt\file"));
    }
    #[test]
    fn takes_only_names_that_windows_takes() {
        assert_eq!(new_name("  My plan.docx "), Ok("My plan.docx"));
        for n in ["Console.txt", "COM10", "company", ".env", "Größe 2", "a.b.c"] { assert_eq!(new_name(n), Ok(n)) }
        for n in ["", "   ", "a/b", r"..\x", "a:b", "what?", "end.", "..", "con", "NUL.txt", "com1.log", "aux .txt", "lpt9"] { assert!(new_name(n).is_err(), "{n}") }
        assert!(new_name(&"x".repeat(256)).is_err() && new_name(&"x".repeat(255)).is_ok());
        assert_eq!([stem("Plan.final.docx", false), stem("Plan.docx", true), stem(".env", false), stem("README", false)], [10, 9, 4, 6]);
    }
}
