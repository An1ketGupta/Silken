//! Plain text on the clipboard.
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT};
use windows::core::w;

struct Open;
impl Open {
    /// Another app may be using the clipboard for a moment.
    fn new() -> Option<Self> {
        (0..5).find_map(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(5)) } unsafe { OpenClipboard(None) }.ok().map(|_| Self) })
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
    unsafe {
        let m = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
        let p = GlobalLock(m) as *const u16;
        if p.is_null() { return None }
        let s = crate::text(std::slice::from_raw_parts(p, GlobalSize(m) / 2));
        let _ = GlobalUnlock(m);
        Some(s)
    }
}
