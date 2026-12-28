//! Which window an agent works in, from the programs that run and the windows they show.
use std::collections::HashMap;

/// A running program: the one that started it, and its file in small letters.
pub struct Program { pub parent: u32, pub exe: String }
pub type Programs = HashMap<u32, Program>;
/// A window that is shown. They are listed from the front to the back.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown { pub program: u32, pub window: isize, pub title: String }
/// The user has just sent something, so the window in front is most likely where.
#[derive(Clone, Copy)]
pub struct Typed(pub Option<isize>);

/// The programs that started this one, the nearest first, up to Explorer. `began` says when a program was started. Windows
/// gives the numbers of programs that have ended to new ones, so what is younger than its child isn't its parent.
pub fn above(all: &Programs, from: u32, began: impl Fn(u32) -> Option<u64>) -> Vec<u32> {
    let (mut at, mut found) = (from, vec![]);
    while let Some(p) = all.get(&at).map(|p| p.parent) {
        if p == from || found.contains(&p) || found.len() == 16 || !all.get(&p).is_some_and(|x| x.exe != "explorer.exe") { break }
        if let (Some(parent), Some(child)) = (began(p), began(at)) && parent > child { break }
        found.push(p);
        at = p;
    }
    found
}

/// The folders of a path, the innermost first, without the drive. The user may have opened one further out.
pub fn folders(path: &str) -> Vec<String> { path.split(['/', '\\']).filter(|f| !f.is_empty() && !f.ends_with(':')).rev().take(4).map(str::to_string).collect() }

/// Whether a title says that this folder is open, as in "main.rs - garden - Visual Studio Code". A mere mention isn't enough.
fn names(title: &str, folder: &str) -> bool {
    let t = format!(" - {} - ", title.replace([' ', '\u{a0}'], " ").replace(['—', '–'], "-").to_lowercase());
    let f = folder.to_lowercase();
    [format!(" - {f} - "), format!(" - {f} ("), format!(" - {f} ["), format!("\\{f} - "), format!("/{f} - ")].iter().any(|p| t.contains(p.as_str()))
}
fn open_in<'a>(of: &[&'a Shown], folders: &[String]) -> Option<&'a Shown> { folders.iter().find_map(|f| of.iter().find(|s| names(&s.title, f)).copied()) }
fn typed_in<'a>(of: &[&'a Shown], typed: Typed) -> Option<&'a Shown> { of.iter().find(|s| Some(s.window) == typed.0).copied() }

/// The window of the nearest of these programs that has any, and whether that is certain. An editor shows all its windows
/// from one program.
pub fn own(above: &[u32], shown: &[Shown], folders: &[String], typed: Typed) -> Option<(isize, bool)> {
    let of = above.iter().map(|p| shown.iter().filter(|s| s.program == *p).collect::<Vec<_>>()).find(|v| !v.is_empty())?;
    if let [one] = of[..] { return Some((one.window, true)) }
    Some(typed_in(&of, typed).map(|s| (s.window, true)).or(open_in(&of, folders).map(|s| (s.window, false))).unwrap_or((of[0].window, false)))
}

/// The same for an agent that works in the background and is only shown by others: `lines` are those that may show it, each
/// with what started it. None if several could and nothing tells which, as the wrong window is worse than none.
pub fn others(lines: &[Vec<u32>], shown: &[Shown], folders: &[String], typed: Typed) -> Option<(isize, bool)> {
    let nearest: Vec<u32> = lines.iter().filter_map(|l| l.iter().find(|p| shown.iter().any(|s| s.program == **p))).copied().collect();
    let of: Vec<&Shown> = shown.iter().filter(|s| nearest.contains(&s.program)).collect();
    if let Some(s) = typed_in(&of, typed) { return Some((s.window, true)) }
    open_in(&of, folders).or(if let [one] = of[..] { Some(one) } else { None }).map(|s| (s.window, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs(all: &[(u32, u32, &str)]) -> Programs { all.iter().map(|(id, parent, exe)| (*id, Program { parent: *parent, exe: exe.to_string() })).collect() }
    fn show(program: u32, window: isize, title: &str) -> Shown { Shown { program, window, title: title.into() } }
    /// An editor (10) with two windows from one program, a terminal (20), and Codex in the background (90), whose parent has ended.
    fn desk() -> (Programs, Vec<Shown>) {
        (programs(&[(1, 0, "explorer.exe"), (10, 1, "code.exe"), (11, 10, "code.exe"), (12, 11, "codex.exe"), (20, 1, "windowsterminal.exe"), (21, 20, "pwsh.exe"), (22, 21, "codex.exe"), (90, 7, "codex.exe"), (91, 90, "powershell.exe"), (92, 91, "shell-layer.exe")]),
         vec![show(10, 100, "main.rs - garden - Visual Studio Code"), show(10, 101, "Welcome - website - Visual Studio Code"), show(20, 200, "Codex")])
    }
    fn dirs(s: &str) -> Vec<String> { folders(s) }
    const NO: Typed = Typed(None);

    #[test]
    fn follows_who_started_it() {
        let (mut all, _) = desk();
        assert_eq!(above(&all, 12, |_| None), [11, 10]);
        assert_eq!(above(&all, 92, |_| None), [91, 90], "nobody is left above it");
        // Another program got the number of the one that has ended.
        all.insert(7, Program { parent: 1, exe: "chrome.exe".into() });
        assert_eq!(above(&all, 92, |p| Some(if p == 7 { 500 } else { p as u64 })), [91, 90]);
        assert_eq!(above(&programs(&[(5, 6, "a.exe"), (6, 5, "b.exe")]), 5, |_| None), [6], "a circle ends");
    }
    #[test]
    fn finds_the_right_window_of_an_editor() {
        let (_, shown) = desk();
        // It took the one in front before.
        assert_eq!(own(&[11, 10], &shown, &dirs(r"C:\work\website"), NO), Some((101, false)));
        assert_eq!(own(&[11, 10], &shown, &dirs(r"C:\work\garden\src\deep"), NO), Some((100, false)), "a folder inside the open one");
        assert_eq!(own(&[11, 10], &shown, &dirs(r"C:\work\garden"), Typed(Some(101))), Some((101, true)), "where the user typed");
        assert_eq!(own(&[11, 10], &shown, &dirs(r"C:\work\other"), NO), Some((100, false)), "no better idea");
        assert_eq!(own(&[21, 20], &shown, &[], NO), Some((200, true)));
        assert_eq!(own(&[91, 90], &shown, &dirs(r"C:\work\garden"), NO), None);
    }
    #[test]
    fn finds_who_shows_one_that_works_in_the_background() {
        let (all, shown) = desk();
        let lines: Vec<_> = [12, 22].iter().map(|p| above(&all, *p, |_| None)).collect();
        assert_eq!(others(&lines, &shown, &dirs(r"C:\work\website"), NO), Some((101, false)));
        assert_eq!(others(&lines, &shown, &dirs(r"C:\work\website"), Typed(Some(200))), Some((200, true)), "in the terminal");
        assert_eq!(others(&lines, &shown, &dirs(r"C:\work\website"), Typed(Some(999))), Some((101, false)), "something else is in front");
        assert_eq!(others(&lines, &shown, &dirs(r"C:\work\other"), NO), None, "it could be any of them");
        assert_eq!(others(&lines[1..], &shown, &dirs(r"C:\work\other"), NO), Some((200, false)), "the only one");
        assert_eq!(others(&[], &shown, &dirs(r"C:\work\website"), NO), None);
    }
    #[test]
    fn a_title_has_to_say_that_the_folder_is_open() {
        for t in ["garden - Visual Studio Code", "a.rs - Garden - Cursor", "● a.rs - garden (Workspace) - Visual Studio Code", "a.rs - garden [WSL: Ubuntu] - Visual Studio Code", "garden – a.rs", r"C:\work\garden", "me@pc: ~/work/garden"] { assert!(names(t, "garden"), "{t}") }
        for t in ["garden.md - website - Visual Studio Code", "my garden plans - Notepad", "gardening - Visual Studio Code", "", "Visual Studio Code"] { assert!(!names(t, "garden"), "{t}") }
        assert!(names("x - my - app - Visual Studio Code", "my - app"));
    }
    #[test]
    fn folders_go_from_the_inside_out() {
        assert_eq!(folders(r"C:\My Folder\garden\"), ["garden", "My Folder"]);
        assert_eq!(folders("/a/b/c/d/e"), ["e", "d", "c", "b"]);
        assert!(folders("").is_empty() && folders(r"C:\").is_empty());
    }
}
