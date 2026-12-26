//! Notices new screenshots. Windows saves them in a folder of its own, so nothing has to be read from the clipboard or copied.
use crate::{apps, events::{Event, post}, wide};
use shell_core::shelf::is_picture;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath};
use windows::core::PCWSTR;

/// Sends [`Event::Screenshot`] for as long as someone holds it.
pub struct Shots { stop: Arc<Stop> }

/// Closed when both the owner and the thread are done with it.
struct Stop(HANDLE);
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}
impl Drop for Stop { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

impl Shots {
    pub fn watch() -> Option<Self> {
        let dir = unsafe { SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None) }.ok().and_then(apps::take)?;
        Self::folder(dir.into(), |path| post(Event::Screenshot(path)))
    }
    fn folder(dir: PathBuf, found: impl Fn(String) + Send + 'static) -> Option<Self> {
        let stop = Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let (theirs, from) = (stop.clone(), SystemTime::now());
        std::thread::Builder::new().name("shots".into()).spawn(move || look(&dir, theirs.0, from, found)).ok()?;
        Some(Self { stop })
    }
}
impl Drop for Shots { fn drop(&mut self) { unsafe { let _ = SetEvent(self.stop.0); } } }

/// Waits until Windows says that something in the folder changed, and never looks without that.
fn look(dir: &Path, stop: HANDLE, mut last: SystemTime, found: impl Fn(String)) {
    // Files that aren't finished yet. Only while there are some does this wait for a time.
    let mut open: Vec<(PathBuf, Instant)> = vec![];
    let mut done: Vec<PathBuf> = vec![];
    loop {
        // Windows makes the folder with the first screenshot. Until then, wait for that in the one above.
        let there = dir.is_dir();
        let Some(at) = (if there { Some(dir) } else { dir.ancestors().skip(1).find(|d| d.is_dir()) }) else { break };
        let what = if there { FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE } else { FILE_NOTIFY_CHANGE_DIR_NAME };
        let Ok(changes) = (unsafe { FindFirstChangeNotificationW(PCWSTR(wide(&at.to_string_lossy()).as_ptr()), false, what) }) else { break };
        let ended = loop {
            let now = SystemTime::now();
            for (path, made) in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|_| there).filter_map(|f| Some((f.path(), f.metadata().ok().filter(|m| m.is_file())?.created().ok()?))) {
                if made < last || done.contains(&path) || open.iter().any(|o| o.0 == path) || !path.file_name().is_some_and(|n| is_picture(&n.to_string_lossy())) { continue }
                open.push((path, Instant::now()));
            }
            open.retain(|(path, since)| {
                // Whoever writes it doesn't share it. One that stays that way for long isn't ours to wait for.
                if finished(path) { found(path.to_string_lossy().into_owned()); done.push(path.clone()); false } else { since.elapsed() < Duration::from_secs(5) }
            });
            // Only the names of new files are needed, and only until time has moved past them.
            if open.is_empty() && done.len() > 20 { last = now; done.clear() }
            let w = unsafe { WaitForMultipleObjects(&[stop, changes], false, if open.is_empty() { u32::MAX } else { 100 }) };
            if w == WAIT_OBJECT_0 { break true }
            if w.0 == WAIT_OBJECT_0.0 + 1 && unsafe { FindNextChangeNotification(changes) }.is_err() { break false }
            if there != dir.is_dir() { break false }
        };
        unsafe { let _ = FindCloseChangeNotification(changes); }
        if ended { break }
    }
}
fn finished(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.len() > 0) && std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn finds_new_pictures_once_and_only_when_they_are_finished() {
        let root = std::env::temp_dir().join(format!("shell-shots-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.join("Screenshots");
        let (tx, rx) = channel();
        let shots = Shots::folder(dir.clone(), move |p| { let _ = tx.send(p); }).unwrap();
        let next = |ms| rx.recv_timeout(Duration::from_millis(ms)).ok();
        std::thread::sleep(Duration::from_millis(100));
        // The folder comes with the first one.
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("one.png"), b"1").unwrap();
        assert!(next(3000).is_some_and(|p| p.ends_with("one.png")));
        std::fs::write(dir.join("notes.txt"), b"1").unwrap();
        std::fs::write(dir.join("one.png"), b"changed").unwrap();
        assert_eq!(next(300), None);
        // Still being written.
        use std::{io::Write, os::windows::fs::OpenOptionsExt};
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(dir.join("two.png")).unwrap();
        f.write_all(b"half").unwrap();
        assert_eq!(next(300), None);
        drop(f);
        assert!(next(3000).is_some_and(|p| p.ends_with("two.png")));
        drop(shots);
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(dir.join("three.png"), b"1").unwrap();
        assert_eq!(next(300), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
