//! A quiet Windows notification. Windows shows it or keeps it back, as the user has chosen there.
use crate::events::{Event, WinId, post};
use crate::window::NOTICE;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};
use windows::core::PCWSTR;

/// The program's own icon, or a plain one in builds without it.
pub(crate) fn icon() -> HICON {
    unsafe { GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default() }
}

fn data(win: HWND) -> NOTIFYICONDATAW { NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: win, uID: 1, ..Default::default() } }
fn put(to: &mut [u16], s: &str) { let room = to.len() - 1; for (a, b) in to[..room].iter_mut().zip(s.encode_utf16()) { *a = b } }

/// Shows it without a sound. Choosing it posts [`Event::Notice`]. `win` is the session's window.
pub fn show(win: WinId, title: &str, text: &str) -> bool {
    let mut d = data(HWND(win as _));
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_INFO;
    d.uCallbackMessage = NOTICE;
    d.hIcon = icon();
    d.dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
    put(&mut d.szTip, shell_core::product::NAME);
    put(&mut d.szInfoTitle, title);
    put(&mut d.szInfo, text);
    unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &d); Shell_NotifyIconW(NIM_ADD, &d).as_bool() }
}
pub fn hide(win: WinId) { unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &data(HWND(win as _))); } }

/// The icon is only there to carry the message, so it leaves with it.
pub(crate) fn heard(win: HWND, what: u32) {
    match what {
        NIN_BALLOONUSERCLICK | WM_LBUTTONUP => { hide(win.0 as _); post(Event::Notice) }
        NIN_BALLOONTIMEOUT => hide(win.0 as _),
        _ => {}
    }
}
