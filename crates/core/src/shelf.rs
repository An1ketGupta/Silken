//! Files that wait in the notch until they are needed somewhere else. Only their paths are kept, and only while the app runs.

/// More would be hard to find anything in.
pub const LIMIT: usize = 30;
/// New screenshots and downloads come by themselves, so only the latest of each stay.
pub const SHOTS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry { pub path: String, /** What came by itself. None is from the user. */ pub came: Option<Came> }
/// What shows up without being asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came { Shot, Download }
impl Entry { pub fn name(&self) -> &str { name(&self.path) } }

/// The last part of a path, or all of it for a drive.
pub fn name(path: &str) -> &str { path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().filter(|n| !n.is_empty()).unwrap_or(path) }

/// A long name without its middle. Its end tells more: the kind of file, and the time of a screenshot.
pub fn short(name: &str) -> String {
    const ENDS: [usize; 2] = [5, 8];
    let all: Vec<char> = name.chars().collect();
    if all.len() <= ENDS[0] + ENDS[1] + 1 { return name.into() }
    let part = |c: &[char]| c.iter().collect::<String>();
    format!("{}…{}", part(&all[..ENDS[0]]).trim_end(), part(&all[all.len() - ENDS[1]..]).trim_start())
}

/// The latest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelf(Vec<Entry>);

impl Shelf {
    pub fn all(&self) -> &[Entry] { &self.0 }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn paths(&self) -> Vec<String> { self.0.iter().map(|e| e.path.clone()).collect() }
    fn drop_path(&mut self, path: &str) { self.0.retain(|e| !same(&e.path, path)) }

    /// Files from the user, in their order. One that is there already comes to the front.
    pub fn add(&mut self, paths: &[String]) {
        for p in paths.iter().rev() {
            self.drop_path(p);
            self.0.insert(0, Entry { path: p.clone(), came: None });
        }
        self.trim();
    }
    /// A new screenshot or download. One that the user put here stays theirs. Returns whether it wasn't there yet.
    pub fn come(&mut self, path: &str, how: Came) -> bool {
        if self.0.iter().any(|e| same(&e.path, path)) { return false }
        self.0.insert(0, Entry { path: path.into(), came: Some(how) });
        self.trim();
        true
    }
    pub fn remove(&mut self, path: &str) { self.drop_path(path) }
    pub fn clear(&mut self) { self.0.clear() }

    fn trim(&mut self) {
        for how in [Came::Shot, Came::Download] {
            let mut n = 0;
            self.0.retain(|e| { let its = e.came == Some(how); n += its as usize; !its || n <= SHOTS });
        }
        // What came by itself goes before what the user chose.
        while self.0.len() > LIMIT { let at = self.0.iter().rposition(|e| e.came.is_some()).unwrap_or(self.0.len() - 1); self.0.remove(at); }
    }
}
/// Windows doesn't tell large letters from small ones in paths.
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }

/// Which of `all` things are shown when `fit` of them fit, beginning near `first`.
pub fn window(first: usize, all: usize, fit: usize) -> std::ops::Range<usize> { let first = first.min(all.saturating_sub(fit)); first..(first + fit).min(all) }

/// Whether a file in the folder for screenshots is a picture. Programs also write temporary files there.
pub fn is_picture(name: &str) -> bool { name.rsplit_once('.').is_some_and(|(n, e)| !n.is_empty() && !n.starts_with('~') && ["png", "jpg", "jpeg", "jxr", "bmp", "gif", "webp"].contains(&e.to_lowercase().as_str())) }

/// Whether a file in the folder for downloads is one, or only a part of one that is still on its way. Browsers mark those by their ending.
pub fn is_download(name: &str) -> bool {
    let end = name.rsplit_once('.').map_or(String::new(), |n| n.1.to_lowercase());
    !name.starts_with(['.', '~']) && !["crdownload", "part", "partial", "download", "opdownload", "tmp", "temp", "ini", "lnk"].contains(&end.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paths(n: std::ops::Range<usize>) -> Vec<String> { n.map(|i| format!(r"C:\a\{i}.txt")).collect() }

    #[test]
    fn the_latest_come_first_and_nothing_is_there_twice() {
        let mut s = Shelf::default();
        s.add(&paths(0..3));
        s.add(&[r"C:\A\2.TXT".into(), r"D:\b.png".into()]);
        assert_eq!(s.all().iter().map(Entry::name).collect::<Vec<_>>(), ["2.TXT", "b.png", "0.txt", "1.txt"]);
        s.remove(r"c:\a\0.txt");
        assert_eq!(s.len(), 3);
        s.clear();
        assert!(s.is_empty());
    }
    #[test]
    fn screenshots_never_push_out_what_the_user_chose() {
        let mut s = Shelf::default();
        s.come(r"C:\s\mine.png", Came::Shot);
        s.add(&[r"C:\s\mine.png".into()]);
        for i in 0..SHOTS + 3 { s.come(&format!(r"C:\s\{i}.png"), Came::Shot); }
        assert_eq!(s.len(), SHOTS + 1);
        // They have their own places.
        s.come(r"C:\d\a.zip", Came::Download);
        assert_eq!(s.len(), SHOTS + 2);
        s.remove(r"C:\d\a.zip");
        assert_eq!(s.all().last().unwrap().name(), "mine.png");
        // It is there already, and stays the user's.
        assert!(!s.come(r"C:\s\mine.png", Came::Shot));
        assert!(s.all().last().unwrap().came.is_none());
        s.add(&paths(0..LIMIT - 1));
        assert!(s.len() == LIMIT && s.all().iter().all(|e| e.came.is_none()));
        s.add(&paths(100..102));
        assert!(s.len() == LIMIT && s.all()[0].name() == "100.txt");
        assert!(!s.all().iter().any(|e| e.name() == "mine.png"), "the oldest one goes");
    }
    #[test]
    fn names_of_all_kinds_of_paths() {
        assert_eq!([r"C:\a\b.txt", r"C:\a\folder\", r"\\pc\share\x", r"C:\"].map(name), ["b.txt", "folder", "x", "C:"]);
    }
    #[test]
    fn long_names_keep_both_ends() {
        assert_eq!(["notes.txt", "Screenshot 2026-12-26 101500.png", "Résumé für später.pdf"].map(short), ["notes.txt", "Scree…1500.png", "Résum…äter.pdf"]);
    }
    #[test]
    fn the_window_never_runs_past_the_end() {
        assert_eq!([window(0, 3, 5), window(9, 7, 5), window(1, 7, 5), window(0, 0, 5)], [0..3, 2..7, 1..6, 0..0]);
    }
    #[test]
    fn downloads_count_when_they_have_their_name() {
        assert_eq!(["Report.pdf", "setup", "Unconfirmed 1.crdownload", "a.zip.PART", "desktop.ini", ".hidden", "~$x.docx"].map(is_download), [true, true, false, false, false, false, false]);
    }
    #[test]
    fn only_finished_pictures_count() {
        assert_eq!(["Screenshot 2026-12-26.png", "a.JPG", "~a.png", ".png", "a.tmp", "png"].map(is_picture), [true, true, false, false, false, false]);
    }
}
