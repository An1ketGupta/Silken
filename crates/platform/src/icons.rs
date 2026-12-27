//! Finished app icons, kept on disk so the dock is complete at once. Windows takes 15 to 130 ms for each it hasn't shown yet.
use crate::{apps, events::{Event, post}};
use shell_core::{apps::App, pixels::{Dress, dress}, store};
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};

/// More than any dock holds. Sizes and looks no longer used make up the rest.
const MOST: usize = 200;
const QUIET: Duration = Duration::from_secs(3);

pub type Wanted = (App, u32, Dress);

struct Icons(PathBuf);
impl Icons {
    fn new(dir: &Path) -> Self {
        let dir = dir.join("icons");
        if std::fs::read_dir(&dir).is_ok_and(|d| d.count() > MOST) { let _ = std::fs::remove_dir_all(&dir); }
        Self(dir)
    }
    /// The name says nothing about the app.
    fn file(&self, (app, size, how): &Wanted) -> PathBuf {
        let mut h = DefaultHasher::new();
        (&app.key, size, how.tile, how.shadow.to_bits()).hash(&mut h);
        self.0.join(format!("{:016x}", h.finish()))
    }
    fn kept(&self, w: &Wanted) -> Option<Vec<u8>> { std::fs::read(self.file(w)).ok().filter(|p| p.len() == (w.1 * w.1 * 4) as usize) }
    fn keep(&self, w: &Wanted, px: &[u8]) { let _ = store::save_bytes(&self.file(w), px); }
}

fn make((app, size, how): &Wanted) -> Option<Vec<u8>> {
    // From a larger picture, as it is resized anyway.
    let from = (size * 2).min(256);
    apps::icon(app, from).map(|px| dress(&px, from as usize, *size as usize, how))
}

/// Answers with [`Event::Icon`]. A thread of its own, so icons don't wait for other work, or hold it up. One at a time:
/// asked for several at once, Windows sometimes answers with its blank icon.
pub fn start(dir: &Path) -> Sender<Wanted> {
    let ((tx, rx), icons) = (channel::<Wanted>(), Icons::new(dir));
    std::thread::Builder::new().name("icons".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
        let tell = |w: Wanted, pixels| post(Event::Icon { app: w.0, size: w.1, pixels, dressed: Some(w.2) });
        // Those from the disk are compared with Windows' own once things are quiet, as an app may have a new one.
        let mut check = VecDeque::new();
        loop {
            let next = if check.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(QUIET) };
            match next {
                Ok(w) => match icons.kept(&w) {
                    Some(px) => { check.push_back(w.clone()); tell(w, px) }
                    None => if let Some(px) = make(&w) { icons.keep(&w, &px); tell(w, px) }
                },
                Err(RecvTimeoutError::Timeout) => if let Some(w) = check.pop_front() && let Some(px) = make(&w) && icons.kept(&w).as_ref() != Some(&px) { icons.keep(&w, &px); tell(w, px) },
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }).expect("start icon thread");
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_kept_icon_belongs_to_one_app_size_and_look() {
        let dir = std::env::temp_dir().join(format!("shell-icons-{}", std::process::id()));
        let i = Icons::new(&dir);
        let how = Dress { tile: None, shadow: 0.3 };
        let w: Wanted = (App::new("Notes", None, Some("C:\\notes.exe")), 2, how);
        i.keep(&w, &[7; 16]);
        assert_eq!(i.kept(&w), Some(vec![7; 16]));
        assert_eq!(i.kept(&(w.0.clone(), 3, how)), None);
        assert_eq!(i.kept(&(w.0.clone(), 2, Dress { shadow: 0., ..how })), None);
        assert_eq!(i.kept(&(App::new("Other", None, None), 2, how)), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
