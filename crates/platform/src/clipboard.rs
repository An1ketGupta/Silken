//! Plain text on the clipboard, and what is copied while the user wants it kept.
use crate::events::{Event, post};
use std::sync::{Mutex, mpsc::{Sender, channel}};
use std::time::Duration;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::{DataExchange::*, Memory::*, Ole::{CF_BITMAP, CF_DIB, CF_HDROP, CF_UNICODETEXT}};
use windows::core::w;

struct Open;
impl Open {
    /// Another app may be using the clipboard for a moment.
    fn new() -> Option<Self> { Self::patient(5, 5) }
    fn patient(times: u32, ms: u64) -> Option<Self> {
        (0..times).find_map(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(ms)) } unsafe { OpenClipboard(None) }.ok().map(|_| Self) })
    }
}
impl Drop for Open { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }

pub fn copy(s: &str) -> bool { put(s, false) }
/// For a sign-in code: asks Windows to keep it out of the clipboard history and off other devices.
pub fn copy_secret(s: &str) -> bool { put(s, true) }

fn put(s: &str, secret: bool) -> bool {
    let (Some(_open), t) = (Open::new(), crate::wide(s)) else { return false };
    unsafe {
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) else { return false };
        let p = GlobalLock(m) as *mut u16;
        if p.is_null() { let _ = GlobalFree(Some(m)); return false }
        p.copy_from_nonoverlapping(t.as_ptr(), t.len());
        let _ = GlobalUnlock(m);
        // Once it is accepted, the memory belongs to Windows.
        let done = EmptyClipboard().is_ok() && SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(m.0))).is_ok();
        if !done { let _ = GlobalFree(Some(m)); }
        // Both are documented under "Cloud Clipboard and Clipboard History Formats", and hold the number 0.
        if done && secret { for name in [w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
            let Ok(m) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4) else { continue };
            if SetClipboardData(RegisterClipboardFormatW(name), Some(HANDLE(m.0))).is_err() { let _ = GlobalFree(Some(m)); }
        } }
        done
    }
}

pub fn paste() -> Option<String> {
    let _open = Open::new()?;
    text(usize::MAX)
}
/// The clipboard has to be open. None if it is longer than `most` letters.
fn text(most: usize) -> Option<String> {
    unsafe {
        let m = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
        let p = GlobalLock(m) as *const u16;
        if p.is_null() { return None }
        let n = GlobalSize(m) / 2;
        let s = (n <= most).then(|| crate::text(std::slice::from_raw_parts(p, n)));
        let _ = GlobalUnlock(m);
        s
    }
}

/// Sends [`Event::Copied`] for as long as someone holds it. Only one can be held at a time.
pub struct Copies(());
/// Wakes the thread that reads. The app that copied may take its time to hand the text over, so our UI thread can't wait for it.
static READER: Mutex<Option<Sender<()>>> = Mutex::new(None);

impl Copies {
    pub fn watch() -> Option<Self> {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("copies".into()).spawn(move || while rx.recv().is_ok() {
            // Whoever copied may not be done yet, and some apps copy several times in a row.
            std::thread::sleep(Duration::from_millis(60));
            while rx.try_recv().is_ok() {}
            if let Some(s) = copied() && READER.lock().unwrap().is_some() { post(Event::Copied(s)) }
        }).ok()?;
        *READER.lock().unwrap() = Some(tx);
        let me = Self(());
        unsafe { AddClipboardFormatListener(crate::window::control_window()) }.ok().map(|_| me)
    }
}
impl Drop for Copies {
    fn drop(&mut self) {
        unsafe { let _ = RemoveClipboardFormatListener(crate::window::control_window()); }
        // The thread ends with this.
        *READER.lock().unwrap() = None;
    }
}
/// Something was copied. What it is, nobody has looked at yet.
pub(crate) fn changed() { if let Some(r) = &*READER.lock().unwrap() { let _ = r.send(()); } }

/// What was just copied, as [`Event::Copied`] has it. None if nothing was, or if its app asks others to leave it alone.
/// Then not even a text is read. Pictures and files never are.
fn copied() -> Option<Option<String>> {
    let _open = Open::patient(20, 15)?;
    let has = |name| unsafe { let f = RegisterClipboardFormatW(name); IsClipboardFormatAvailable(f).is_ok().then_some(f) };
    let skip = has(w!("ExcludeClipboardContentFromMonitorProcessing")).or(has(w!("Clipboard Viewer Ignore"))).is_some();
    // Says something that can't be read? Then it is taken for a no.
    let can = has(w!("CanIncludeInClipboardHistory")).map(|f| unsafe {
        let Ok(d) = GetClipboardData(f) else { return 0 };
        let m = HGLOBAL(d.0);
        let p = GlobalLock(m) as *const u32;
        let n = if p.is_null() || GlobalSize(m) < 4 { 0 } else { p.read_unaligned() };
        let _ = GlobalUnlock(m);
        n
    });
    if shell_core::clips::is_private(skip, can) { return None }
    let there = |f| unsafe { IsClipboardFormatAvailable(f) }.is_ok();
    if there(CF_UNICODETEXT.0 as u32) { return Some(text(shell_core::clips::LONGEST)) }
    [CF_HDROP, CF_DIB, CF_BITMAP].iter().any(|f| there(f.0 as u32)).then_some(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::*;
    use windows::core::PCWSTR;

    const CHILD: &str = "SHELL_CLIPBOARD_TEST";

    /// The clipboard belongs to the user, so this runs in a process of its own, in a hidden window station that has another one.
    #[test]
    fn notices_copies_but_not_private_ones() {
        if std::env::var_os(CHILD).is_none() {
            let out = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "clipboard::tests::notices_copies_but_not_private_ones", "--nocapture", "--test-threads=1"]).env(CHILD, "1").env("SHELL_COPY", format!("clip{}", std::process::id())).output().unwrap();
            assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(String::from_utf8_lossy(&out.stdout).contains("all of it ran"));
            return;
        }
        unsafe {
            let station = CreateWindowStationW(PCWSTR::null(), 0, 0x37F, None).unwrap();
            SetProcessWindowStation(station).unwrap();
            // The user's is always called WinSta0. This has to be certain before anything is written.
            let mut name = [0u16; 128];
            GetUserObjectInformationW(HANDLE(GetProcessWindowStation().unwrap().0), UOI_NAME, Some(name.as_mut_ptr() as _), 256, None).unwrap();
            let name = crate::text(&name);
            assert!(!name.is_empty() && !name.eq_ignore_ascii_case("WinSta0"), "this has to be another clipboard");
            let desk = CreateDesktopW(w!("test"), None, None, Default::default(), 0x1FF, None).unwrap();
            SetThreadDesktop(desk).unwrap();
        }
        // Windows may keep the station from an earlier run, and what was copied there.
        { let _open = Open::new().unwrap(); unsafe { EmptyClipboard() }.unwrap(); }
        assert_eq!(paste(), None);
        let session = crate::window::start().unwrap().unwrap();
        let next = || {
            crate::window::timer(session.id(), 99, 700);
            let mut got = None;
            crate::run(|e| match e { Event::Copied(s) => { got = Some(s); false } Event::Timer(99) => false, _ => true });
            got
        };
        let put_as = |all: &[(u32, Vec<u8>)]| unsafe {
            let _open = Open::new().unwrap();
            EmptyClipboard().unwrap();
            for (f, bytes) in all {
                let m = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).unwrap();
                (GlobalLock(m) as *mut u8).copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                let _ = GlobalUnlock(m);
                SetClipboardData(*f, Some(HANDLE(m.0))).unwrap();
            }
        };
        let put_with = |s: &str, name: PCWSTR, n: u32| put_as(&[(unsafe { RegisterClipboardFormatW(name) }, n.to_le_bytes().to_vec()), (CF_UNICODETEXT.0 as u32, crate::wide(s).iter().flat_map(|c| c.to_le_bytes()).collect())]);
        copy("before");
        let watch = Copies::watch().unwrap();
        assert_eq!(next(), None, "only what is copied from now on");
        copy("Größe 👍");
        assert_eq!(next(), Some(Some("Größe 👍".into())));
        copy_secret("123456");
        assert_eq!(next(), None);
        put_with("password", w!("ExcludeClipboardContentFromMonitorProcessing"), 1);
        assert_eq!(next(), None);
        put_with("password", w!("Clipboard Viewer Ignore"), 1);
        assert_eq!(next(), None);
        put_with("fine", w!("CanIncludeInClipboardHistory"), 1);
        assert_eq!(next(), Some(Some("fine".into())));
        copy(&"x".repeat(shell_core::clips::LONGEST + 1));
        assert_eq!(next(), Some(None), "too long to keep, but it was copied");
        put_as(&[(CF_HDROP.0 as u32, vec![0; 24])]);
        assert_eq!(next(), Some(None), "files");
        put_as(&[(CF_HDROP.0 as u32, vec![0; 24]), (unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) }, vec![1; 4])]);
        assert_eq!(next(), None, "private files");
        { let _open = Open::new().unwrap(); unsafe { EmptyClipboard() }.unwrap(); }
        assert_eq!(next(), None, "emptied");
        drop(watch);
        copy("after");
        assert_eq!(next(), None);
        println!("all of it ran");
    }
}
