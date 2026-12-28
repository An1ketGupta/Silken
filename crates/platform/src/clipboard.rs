//! Texts and pictures on the clipboard, and what is copied while the user wants it kept.
use crate::events::{Event, post};
use shell_core::clips::{Copy, LONGEST, Picture};
use std::sync::{Arc, Mutex, mpsc::{Sender, channel}};
use std::time::Duration;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::{Com::{COINIT_MULTITHREADED, CoInitializeEx}, DataExchange::*, Memory::*, Ole::{CF_BITMAP, CF_DIB, CF_HDROP, CF_UNICODETEXT}};
use windows::Win32::UI::Shell::HDROP;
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

/// Hands bytes to Windows. The clipboard has to be open and empty.
fn give(format: u32, b: &[u8]) -> bool {
    unsafe {
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
        let p = GlobalLock(m) as *mut u8;
        if p.is_null() { let _ = GlobalFree(Some(m)); return false }
        p.copy_from_nonoverlapping(b.as_ptr(), b.len());
        let _ = GlobalUnlock(m);
        // Once it is accepted, the memory belongs to Windows.
        let done = SetClipboardData(format, Some(HANDLE(m.0))).is_ok();
        if !done { let _ = GlobalFree(Some(m)); }
        done
    }
}
fn put(s: &str, secret: bool) -> bool {
    let (Some(_open), t) = (Open::new(), crate::wide(s)) else { return false };
    let done = unsafe { EmptyClipboard() }.is_ok() && give(CF_UNICODETEXT.0 as u32, &t.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>());
    // Both are documented under "Cloud Clipboard and Clipboard History Formats", and hold the number 0.
    if done && secret { for name in [w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] { give(unsafe { RegisterClipboardFormatW(name) }, &[0; 4]); } }
    done
}
/// Puts a picture that was copied before on the clipboard again. Large ones take a moment, so this happens on a thread of its own.
pub fn copy_picture(p: Arc<Picture>) {
    let _ = std::thread::Builder::new().name("picture".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        put_picture(&p);
    });
}
fn put_picture(p: &Picture) -> bool {
    let (Some(b), Some(_open)) = (crate::picture::bitmap(&p.file), Open::new()) else { return false };
    // Some apps prefer the file, which many others put there by this name, too.
    unsafe { EmptyClipboard().is_ok() && { give(RegisterClipboardFormatW(w!("PNG")), &p.file); give(CF_DIB.0 as u32, &b) } }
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
        std::thread::Builder::new().name("copies".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            while rx.recv().is_ok() {
                // Whoever copied may not be done yet, and some apps copy several times in a row.
                std::thread::sleep(Duration::from_millis(60));
                while rx.try_recv().is_ok() {}
                // The clipboard is closed again before the picture is looked at, as others may want it.
                let c = match copied() { Some(Raw::Done(c)) => c, Some(Raw::Bitmap(b)) => crate::picture::copied(&b).map_or(Copy::Other, |p| Copy::Picture(Arc::new(p))), None => continue };
                if READER.lock().unwrap().is_some() { post(Event::Copied(c)) }
            }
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

/// Bitmaps larger than this aren't kept, in bytes. That is a picture of about 60 million pixels.
const LARGEST: usize = 256 << 20;
enum Raw { Done(Copy), /** A picture that still has to be read. */ Bitmap(Vec<u8>) }

/// What was just copied. None if nothing was, or if its app asks others to leave it alone. Then nothing of it is read.
fn copied() -> Option<Raw> {
    let _open = Open::patient(20, 15)?;
    let has = |name| unsafe { let f = RegisterClipboardFormatW(name); IsClipboardFormatAvailable(f).is_ok().then_some(f) };
    let skip = has(w!("ExcludeClipboardContentFromMonitorProcessing")).or(has(w!("Clipboard Viewer Ignore"))).is_some();
    // Says something that can't be read? Then it is taken for a no.
    let can = has(w!("CanIncludeInClipboardHistory")).map(|f| bytes(f, 4).and_then(|b| b.first_chunk().map(|b| u32::from_le_bytes(*b))).unwrap_or(0));
    if shell_core::clips::is_private(skip, can) { return None }
    let there = |f| unsafe { IsClipboardFormatAvailable(f) }.is_ok();
    // A spreadsheet copies its cells as a picture, too. The text is what most want.
    if there(CF_UNICODETEXT.0 as u32) { return Some(Raw::Done(text(LONGEST).map_or(Copy::Other, Copy::Text))) }
    if there(CF_HDROP.0 as u32) {
        let files = unsafe { GetClipboardData(CF_HDROP.0 as u32) }.ok().map(|h| crate::files::listed(HDROP(h.0))).unwrap_or_default();
        return Some(Raw::Done(if files.is_empty() { Copy::Other } else { Copy::Files(files) }));
    }
    // Windows makes one of these from the other.
    if !there(CF_DIB.0 as u32) && !there(CF_BITMAP.0 as u32) { return None }
    Some(bytes(CF_DIB.0 as u32, LARGEST).map_or(Raw::Done(Copy::Other), Raw::Bitmap))
}
/// The bytes of a format. The clipboard has to be open. None if there are more than `most`, except that 4 are all that is asked of a number.
fn bytes(format: u32, most: usize) -> Option<Vec<u8>> {
    unsafe {
        let m = HGLOBAL(GetClipboardData(format).ok()?.0);
        let p = GlobalLock(m) as *const u8;
        if p.is_null() { return None }
        let n = GlobalSize(m);
        let b = (n <= most || most == 4).then(|| std::slice::from_raw_parts(p, n.min(most)).to_vec());
        let _ = GlobalUnlock(m);
        b
    }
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
        assert_eq!(next(), Some(Copy::Text("Größe 👍".into())));
        copy_secret("123456");
        assert_eq!(next(), None);
        put_with("password", w!("ExcludeClipboardContentFromMonitorProcessing"), 1);
        assert_eq!(next(), None);
        put_with("password", w!("Clipboard Viewer Ignore"), 1);
        assert_eq!(next(), None);
        put_with("fine", w!("CanIncludeInClipboardHistory"), 1);
        assert_eq!(next(), Some(Copy::Text("fine".into())));
        copy(&"x".repeat(LONGEST + 1));
        assert_eq!(next(), Some(Copy::Other), "too long to keep, but it was copied");
        // A header that says where the names begin and that they are wide, two names, and an empty one.
        let drop_of = || [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).chain("C:\\a.txt\0C:\\größe\0\0".encode_utf16().flat_map(|c| c.to_le_bytes())).collect::<Vec<u8>>();
        put_as(&[(CF_HDROP.0 as u32, drop_of())]);
        assert_eq!(next(), Some(Copy::Files(vec![r"C:\a.txt".into(), r"C:\größe".into()])));
        let dib: Vec<u8> = [40u32, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0, 0x04030201, 0x0605].iter().flat_map(|n| n.to_le_bytes()).collect();
        put_as(&[(CF_DIB.0 as u32, dib.clone())]);
        let Some(Copy::Picture(p)) = next() else { panic!("no picture") };
        assert_eq!(p.size, (2, 1));
        assert!(put_picture(&p));
        assert!(matches!(next(), Some(Copy::Picture(q)) if q == p), "the same one again");
        put_as(&[(CF_HDROP.0 as u32, drop_of()), (unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) }, vec![1; 4])]);
        assert_eq!(next(), None, "private files");
        { let _open = Open::new().unwrap(); unsafe { EmptyClipboard() }.unwrap(); }
        assert_eq!(next(), None, "emptied");
        drop(watch);
        copy("after");
        assert_eq!(next(), None);
        println!("all of it ran");
    }
}
