//! Monitors, the Windows taskbar, reserved screen space and window-change events.
use crate::events::{Event, post};
use crate::window::{APPBAR, Surface};
use shell_core::{fullscreen::Rect, settings::Edge};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Accessibility::*, HiDpi::*, Shell::*, WindowsAndMessaging::*};
use windows::core::BOOL;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor { pub rect: Rect, pub work: Rect, pub scale: f32, pub primary: bool }

pub(crate) fn from(r: RECT) -> Rect { Rect::new(r.left, r.top, r.right, r.bottom) }

pub fn monitors() -> Vec<Monitor> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut i).as_bool() {
                let (mut x, mut y) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                (*(out.0 as *mut Vec<Monitor>)).push(Monitor { rect: from(i.rcMonitor), work: from(i.rcWork), scale: x as f32 / 96., primary: i.dwFlags & 1 != 0 });
            }
        }
        true.into()
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)); }
    v.sort_by_key(|m| (!m.primary, m.rect.left, m.rect.top));
    v
}

pub mod taskbar {
    use super::*;
    pub fn auto_hides() -> bool {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0 }
    }
    pub fn set_auto_hide(on: bool) {
        if on == auto_hides() { return }
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, lParam: LPARAM(if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize), ..Default::default() };
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d); }
    }
}

/// Screen space reserved at an edge. Released when dropped.
pub struct AppBar { data: APPBARDATA }

impl AppBar {
    pub fn new(s: &Surface) -> Self {
        let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: s.hwnd(), uCallbackMessage: APPBAR, ..Default::default() };
        unsafe { SHAppBarMessage(ABM_NEW, &mut data); }
        Self { data }
    }
    /// Reserves `size` pixels, and returns the strip Windows gave us.
    pub fn reserve(&mut self, edge: Option<Edge>, monitor: Rect, size: i32) -> Rect {
        let d = &mut self.data;
        d.uEdge = match edge { None => ABE_TOP, Some(Edge::Bottom) => ABE_BOTTOM, Some(Edge::Left) => ABE_LEFT, Some(Edge::Right) => ABE_RIGHT };
        d.rc = RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, d);
            match d.uEdge {
                ABE_TOP => d.rc.bottom = d.rc.top + size,
                ABE_BOTTOM => d.rc.top = d.rc.bottom - size,
                ABE_LEFT => d.rc.right = d.rc.left + size,
                _ => d.rc.left = d.rc.right - size,
            }
            SHAppBarMessage(ABM_SETPOS, d);
        }
        from(d.rc)
    }
}
impl Drop for AppBar { fn drop(&mut self) { unsafe { SHAppBarMessage(ABM_REMOVE, &mut self.data); } } }

/// Watches top-level windows. No code is loaded into other apps.
pub struct Watcher(Vec<HWINEVENTHOOK>);

impl Watcher {
    pub fn new() -> Self {
        extern "system" fn changed(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
            if event == EVENT_SYSTEM_FOREGROUND { post(Event::Foreground); post(Event::WindowsChanged); return }
            if object == OBJID_WINDOW.0 && child == 0 && unsafe { GetAncestor(h, GA_ROOT) } == h { post(Event::WindowsChanged) }
        }
        let hook = |a, b| unsafe { SetWinEventHook(a, b, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        Self(vec![
            hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            hook(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
            hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ])
    }
}
impl Default for Watcher { fn default() -> Self { Self::new() } }
impl Drop for Watcher { fn drop(&mut self) { for h in &self.0 { unsafe { let _ = UnhookWinEvent(*h); } } } }
