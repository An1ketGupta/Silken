//! Notices new screenshots and downloads. Each has a folder of its own, so nothing has to be read from the clipboard or asked
//! of a browser. Only names are read, and the files stay where they are.
use crate::{apps, events::{Event, post}, wide};
use shell_core::shelf::{is_download, is_picture};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath};
use windows::core::PCWSTR;

/// Sends [`Event::Screenshot`] or [`Event::Download`] for as long as someone holds it.
pub struct Shots { stop: Arc<Stop> }

/// Closed when both the owner and the thread are done with it.
struct Stop(HANDLE);
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}
impl Drop for Stop { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

impl Shots {
    pub fn watch() -> Option<Self> { Self::known(&FOLDERID_Screenshots, 0, is_picture, Event::Screenshot) }
    /// The same for the folder for downloads. While one is on its way, its folder changes all the time, so this looks less often.
    pub fn downloads() -> Option<Self> { Self::known(&FOLDERID_Downloads, 400, is_download, Event::Download) }
    fn known(which: &windows::core::GUID, calm: u32, wanted: fn(&str) -> bool, how: fn(String) -> Event) -> Option<Self> {
        let dir = unsafe { SHGetKnownFolderPath(which, KF_FLAG_DONT_VERIFY, None) }.ok().and_then(apps::take)?;
        Self::folder(dir.into(), calm, wanted, move |path| post(how(path)))
    }
    fn folder(dir: PathBuf, calm: u32, wanted: fn(&str) -> bool, found: impl Fn(String) + Send + 'static) -> Option<Self> {
        let stop = Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let theirs = stop.clone();
        std::thread::Builder::new().name("shots".into()).spawn(move || look(&dir, theirs.0, calm, wanted, found)).ok()?;
        Some(Self { stop })
    }
}
impl Drop for Shots { fn drop(&mut self) { unsafe { let _ = SetEvent(self.stop.0); } } }

/// The files in a folder.
fn files(dir: &Path) -> Vec<PathBuf> { std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file())).map(|f| f.path()).collect() }

/// Waits until Windows says that something in the folder changed, and never looks without that.
fn look(dir: &Path, stop: HANDLE, calm: u32, wanted: fn(&str) -> bool, found: impl Fn(String)) {
    let from = SystemTime::now();
    // What is there already is nothing new. If the folder comes later, as with a drive that is plugged in, its old files aren't either.
    let late = !dir.is_dir();
    let mut known: HashSet<PathBuf> = files(dir).into_iter().collect();
    // Files that aren't finished yet, and since when. Only while there are some does this wait for a time, and not for long.
    let mut open: Vec<(PathBuf, Instant)> = vec![];
    loop {
        // Windows makes the folder with the first screenshot. Until then, wait for that in the one above.
        let there = dir.is_dir();
        let Some(at) = (if there { Some(dir) } else { dir.ancestors().skip(1).find(|d| d.is_dir()) }) else { break };
        let what = if there { FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE } else { FILE_NOTIFY_CHANGE_DIR_NAME };
        let Ok(changes) = (unsafe { FindFirstChangeNotificationW(PCWSTR(wide(&at.to_string_lossy()).as_ptr()), false, what) }) else { break };
        let ended = loop {
            if there {
                let all = files(dir);
                for path in &all {
                    if known.contains(path) || open.iter().any(|o| o.0 == *path) || !path.file_name().is_some_and(|n| wanted(&n.to_string_lossy())) { continue }
                    if late && std::fs::metadata(path).and_then(|m| m.created()).is_ok_and(|c| c < from) { known.insert(path.clone()); continue }
                    open.push((path.clone(), Instant::now()));
                }
                // Whoever deletes one and saves it again sees it again.
                let all: HashSet<PathBuf> = all.into_iter().collect();
                known.retain(|p| all.contains(p));
                // Whoever writes it doesn't share it. A browser may keep an empty one until the whole download is there.
                open.retain(|(path, _)| all.contains(path) && if finished(path) { found(path.to_string_lossy().into_owned()); known.insert(path.clone()); false } else { true });
            }
            let soon = open.iter().any(|(p, since)| since.elapsed() < Duration::from_secs(5) && std::fs::metadata(p).is_ok_and(|m| m.len() > 0));
            let w = unsafe { WaitForMultipleObjects(&[stop, changes], false, if soon { 100 } else { u32::MAX }) };
            if w == WAIT_OBJECT_0 { break true }
            if w.0 == WAIT_OBJECT_0.0 + 1 {
                if calm > 0 && unsafe { WaitForMultipleObjects(&[stop], false, calm) } == WAIT_OBJECT_0 { break true }
                if unsafe { FindNextChangeNotification(changes) }.is_err() { break false }
            }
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
        let shots = Shots::folder(dir.clone(), 0, is_picture, move |p| { let _ = tx.send(p); }).unwrap();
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
    #[test]
    fn a_download_counts_once_it_has_its_name() {
        let dir = std::env::temp_dir().join(format!("shell-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.zip"), b"1").unwrap();
        let (tx, rx) = channel();
        let shots = Shots::folder(dir.clone(), 50, is_download, move |p| { let _ = tx.send(p); }).unwrap();
        let next = |ms| rx.recv_timeout(Duration::from_millis(ms)).ok().map(|p| p.rsplit('\\').next().unwrap().to_string());
        std::thread::sleep(Duration::from_millis(150));
        // As Chrome and Edge do it.
        std::fs::write(dir.join("Unconfirmed 12.crdownload"), b"half").unwrap();
        assert_eq!(next(300), None);
        std::fs::rename(dir.join("Unconfirmed 12.crdownload"), dir.join("Report.pdf")).unwrap();
        assert_eq!(next(3000).as_deref(), Some("Report.pdf"));
        // As Firefox does it: an empty file holds the name.
        std::fs::write(dir.join("song.zip"), b"").unwrap();
        std::fs::write(dir.join("song.zip.part"), b"half").unwrap();
        assert_eq!(next(300), None);
        std::fs::rename(dir.join("song.zip.part"), dir.join("song.zip")).unwrap();
        assert_eq!(next(3000).as_deref(), Some("song.zip"));
        assert_eq!(next(200), None);
        drop(shots);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
