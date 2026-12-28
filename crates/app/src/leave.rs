//! Puts everything back before the program is removed, whether it was closed well or not. The uninstaller starts this.
use crate::{CRASHED, LAST_CRASH, Taskbar, WALL_COLOUR, helpers, testing};
use platform::{shell::taskbar, startup, wallpaper, window::close_running};
use shell_core::agents::{Agent, Link};
use std::{fs, path::Path};
use ui::themes;

/// What couldn't be put back. Added up, they are the exit code, which tools\setup\setup.iss turns into words.
pub const RUNNING: i32 = 1;
pub const TASKBAR: i32 = 2;
pub const WALLPAPER: i32 = 4;
pub const AGENTS: i32 = 8;
pub const FILES: i32 = 16;

/// Every file we write. Only these are deleted, so nothing that someone else put there can be lost.
const FILES_OF_OURS: [&str; 15] = ["settings.toml", "pins.toml", "tasks.toml", "notes.toml", "start.toml", "apps.toml", "history.toml", "runs.toml", "restore.toml", "wallpaper.toml", WALL_COLOUR, CRASHED, LAST_CRASH, "licences.txt", "licence.bin"];
/// Those of every theme, and our copy of the user's own.
fn pictures() -> Vec<String> { themes::all_files().into_iter().chain([wallpaper::YOURS.to_string()]).collect() }
const FOLDERS: [&str; 3] = ["logs", "icons", "index"];

pub fn undo(dir: &Path) -> i32 {
    // A copy that still runs would write its files again, and hide the taskbar again.
    if !close_running() { return RUNNING }
    let mut left = 0;
    let mut bar = Taskbar::new(dir);
    if let Some(was) = bar.original.auto_hide {
        bar.restore();
        if taskbar::auto_hides() != was { left |= TASKBAR; let _ = shell_core::store::save(&bar.file, &crate::Original { auto_hide: Some(was) }); }
    }
    let back = wallpaper::restore(&themes::wallpaper(themes::find(""), dir, None));
    if back.is_err() { left |= WALLPAPER }
    // Only a test without a place for the agents' settings has nothing to do here.
    for a in Agent::ALL { if helpers::set(a, false) == Link::Failed { left |= AGENTS } }
    if helpers::line(false) == Link::Failed { left |= AGENTS }
    startup::forget(testing());
    if !clean(dir, &wallpaper::in_use(dir), left) { left |= FILES }
    left
}

/// Deletes our files, except pictures that are on the desktop and the notes on what couldn't be put back.
fn clean(dir: &Path, shown: &[String], left: i32) -> bool {
    let mut all = true;
    let mut gone = |r: std::io::Result<()>| if r.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound) { all = false };
    for f in FILES_OF_OURS {
        if (left & TASKBAR != 0 && f == "restore.toml") || (left & WALLPAPER != 0 && f == "wallpaper.toml") { continue }
        let f = dir.join(f);
        for f in [f.clone(), f.with_extension("tmp"), f.with_extension("bad")] { gone(fs::remove_file(f)) }
    }
    for p in pictures() {
        if left & WALLPAPER != 0 || shown.iter().any(|s| s.eq_ignore_ascii_case(&p)) { continue }
        let p = dir.join(p);
        for f in [p.clone(), p.with_extension("tmp")] { gone(fs::remove_file(f)) }
    }
    for f in FOLDERS { gone(fs::remove_dir_all(dir.join(f))) }
    // Stays if anything is left in it.
    let _ = fs::remove_dir(dir);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("shell-leave-{name}-{}", std::process::id()));
        for f in FOLDERS { fs::create_dir_all(dir.join(f)).unwrap(); fs::write(dir.join(f).join("x"), "x").unwrap(); }
        for f in FILES_OF_OURS.iter().map(|f| f.to_string()).chain(pictures()) { fs::write(dir.join(f), "x").unwrap(); }
        fs::write(dir.join("settings.bad"), "x").unwrap();
        dir
    }
    fn names(dir: &Path) -> Vec<String> { let mut v: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v }

    #[test]
    fn nothing_of_ours_stays() {
        let dir = folder("all");
        assert!(clean(&dir, &[], 0));
        assert!(!dir.exists());
        // Nothing there is fine, too.
        assert!(clean(&dir, &[], 0));
    }
    #[test]
    fn keeps_what_is_not_ours_and_what_is_still_needed() {
        let dir = folder("some");
        fs::write(dir.join("notes.docx"), "x").unwrap();
        assert!(clean(&dir, &["Wallpaper-Yours.jpg".into()], 0));
        assert_eq!(names(&dir), ["notes.docx", "wallpaper-yours.jpg"]);
        fs::remove_dir_all(&dir).unwrap();
        let dir = folder("failed");
        assert!(clean(&dir, &[], TASKBAR | WALLPAPER));
        let mut kept: Vec<String> = pictures().into_iter().chain(["restore.toml", "wallpaper.toml"].map(String::from)).collect();
        kept.sort();
        assert_eq!(names(&dir), kept);
        assert!(kept.iter().any(|f| f == "wallpaper-nord-dark.jpg") && kept.iter().any(|f| f == "wallpaper-light.jpg"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
