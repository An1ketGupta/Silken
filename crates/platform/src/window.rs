use crate::events::{Event, Key, WinId, With, attach, post};
use shell_core::fullscreen::Rect;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, WinRT::*};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

pub(crate) const APPBAR: u32 = WM_APP + 1;
const CLASS: PCWSTR = w!("ShellLayer.Surface");
const CONTROL: PCWSTR = w!("ShellLayer.Control");
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static QUIT: AtomicU32 = AtomicU32::new(0);
thread_local!(static ON_END: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) });

/// Per-thread setup. Keep it alive for as long as the program runs.
pub struct Session { _queue: windows::System::DispatcherQueueController, control: HWND, _lock: HANDLE }

/// Starts the UI thread. Returns None if another copy is already running.
pub fn start() -> Result<Option<Session>> {
    unsafe {
        QUIT.store(RegisterWindowMessageW(w!("ShellLayer.Quit")), Ordering::Relaxed);
        let lock = windows::Win32::System::Threading::CreateMutexW(None, true, w!("Local\\ShellLayer.Running"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS { return Ok(None) }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        attach();
        // Like CoInitializeEx for a UI thread, plus drag and drop.
        windows::Win32::System::Ole::OleInitialize(None)?;
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let hi = GetModuleHandleW(None)?.into();
        let procs: [(PCWSTR, WNDPROC); 2] = [(CLASS, Some(surface)), (CONTROL, Some(control))];
        for (class, f) in procs {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: f, hInstance: hi, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        }
        // A real, never-shown top-level window: message-only windows don't receive broadcasts.
        let control = CreateWindowExW(WS_EX_TOOLWINDOW, CONTROL, w!("Shell Layer"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi), None)?;
        Ok(Some(Session { _queue: queue, control, _lock: lock }))
    }
}

impl Session {
    /// Runs when Windows is about to sign out or shut down.
    pub fn on_end(&self, f: impl FnMut() + 'static) { ON_END.with(|o| *o.borrow_mut() = Some(Box::new(f))) }
    pub fn id(&self) -> WinId { self.control.0 as _ }
}

/// Asks a running copy to exit cleanly. Returns whether one was found.
pub fn ask_to_quit() -> bool {
    unsafe {
        let m = RegisterWindowMessageW(w!("ShellLayer.Quit"));
        FindWindowW(CONTROL, None).is_ok_and(|h| PostMessageW(Some(h), m, WPARAM(0), LPARAM(0)).is_ok())
    }
}

extern "system" fn control(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_DISPLAYCHANGE => post(Event::Displays),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_POWERBROADCAST => {
            post(Event::Theme);
            if m == WM_POWERBROADCAST && w.0 as u32 == PBT_APMRESUMEAUTOMATIC { post(Event::ClockChanged) }
            if m == WM_POWERBROADCAST { return LRESULT(1) }
        }
        WM_TIMECHANGE => post(Event::ClockChanged),
        WM_ENDSESSION if w.0 != 0 => ON_END.with(|o| if let Some(f) = o.borrow_mut().as_mut() { f() }),
        WM_TIMER => { unsafe { let _ = KillTimer(Some(h), w.0); } post(Event::Timer(w.0)) }
        _ if m == TASKBAR_CREATED.load(Ordering::Relaxed) => post(Event::ExplorerRestarted),
        _ if m == QUIT.load(Ordering::Relaxed) => post(Event::Quit),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

extern "system" fn surface(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let win = h.0 as WinId;
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    unsafe {
        match m {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                post(Event::Move { win, x, y });
            }
            WM_MOUSELEAVE => post(Event::Leave { win }),
            WM_LBUTTONDOWN => { SetCapture(h); post(Event::Down { win, x, y }) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); post(Event::Up { win, x, y }) }
            WM_RBUTTONUP => post(Event::RightUp { win, x, y }),
            WM_MOUSEACTIVATE if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as _),
            WM_ACTIVATE if w.0 as u32 & 0xFFFF == WA_INACTIVE => post(Event::Deactivated { win }),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let with = With { shift: down(VK_SHIFT), ctrl: down(VK_CONTROL) };
                let key = match VIRTUAL_KEY(w.0 as u16) {
                    VK_LEFT => Key::Left, VK_RIGHT => Key::Right, VK_UP => Key::Up, VK_DOWN => Key::Down, VK_HOME => Key::Home, VK_END => Key::End,
                    VK_RETURN | VK_SPACE => Key::Enter, VK_ESCAPE => Key::Escape, VK_APPS => Key::Menu, VK_TAB => Key::Tab,
                    _ => return DefWindowProcW(h, m, w, l),
                };
                post(Event::Key { win, key, with });
            }
            WM_MOUSEWHEEL => post(Event::Wheel { win, by: (w.0 >> 16) as i16 as f32 / 120. }),
            APPBAR => match w.0 as u32 {
                windows::Win32::UI::Shell::ABN_FULLSCREENAPP => post(Event::Fullscreen { win, on: l.0 != 0 }),
                windows::Win32::UI::Shell::ABN_POSCHANGED => post(Event::WorkAreaChanged { win }),
                _ => {}
            },
            WM_DPICHANGED => {} // We place windows ourselves after a display change.
            WM_ERASEBKGND => return LRESULT(1),
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Shows pixels and lets every click through.
    Picture,
    /// Invisible, and takes clicks without becoming active.
    Input,
    /// Shows pixels and takes clicks without becoming active.
    Panel,
    /// Like Panel, but becomes active, so it can take keys and close when it loses focus.
    Popup,
}

fn down(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }

pub struct Surface { h: HWND }

impl Surface {
    pub fn new(kind: Kind, title: &str) -> Result<Self> {
        unsafe {
            let mut ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            if kind != Kind::Popup { ex |= WS_EX_NOACTIVATE }
            if kind == Kind::Picture { ex |= WS_EX_LAYERED | WS_EX_TRANSPARENT }
            let h = CreateWindowExW(ex, CLASS, &HSTRING::from(title), WS_POPUP, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            if kind == Kind::Picture { SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)? }
            let on = TRUE;
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            // Keep our own surfaces out of Aero Peek and the like.
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            Ok(Self { h })
        }
    }
    pub fn id(&self) -> WinId { self.h.0 as _ }
    pub(crate) fn hwnd(&self) -> HWND { self.h }
    pub fn place(&self, r: Rect) {
        unsafe { let _ = SetWindowPos(self.h, Some(HWND_TOPMOST), r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE); }
    }
    pub fn show(&self, on: bool) { unsafe { let _ = ShowWindow(self.h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }); } }
    pub fn activate(&self) -> bool {
        unsafe { let ok = SetForegroundWindow(self.h).as_bool(); let _ = SetFocus(Some(self.h)); ok }
    }
    /// Limits where the window exists, in client pixels.
    pub fn region(&self, parts: &[Rect]) {
        unsafe {
            let all = CreateRectRgn(0, 0, 0, 0);
            for p in parts {
                let r = CreateRectRgn(p.left, p.top, p.right, p.bottom);
                CombineRgn(Some(all), Some(all), Some(r), RGN_OR);
                let _ = DeleteObject(r.into());
            }
            // Windows owns the region from here on.
            SetWindowRgn(self.h, Some(all), false);
        }
    }
}
impl Drop for Surface { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.h); } } }

/// Fires once as [`Event::Timer`]. Starting it again resets it.
pub fn timer(s: WinId, id: usize, ms: u32) { unsafe { SetTimer(Some(HWND(s as _)), id, ms, None); } }
pub fn cancel_timer(s: WinId, id: usize) { unsafe { let _ = KillTimer(Some(HWND(s as _)), id); } }

/// Ctrl+Alt+key. Fails if another app already owns the combination.
pub fn hotkey(id: i32, key: char) -> bool { unsafe { RegisterHotKey(None, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32).is_ok() } }
