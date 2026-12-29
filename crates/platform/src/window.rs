use crate::events::{Event, Key, WAKE, WinId, With, attach, post, pump};
use shell_core::{fullscreen::Rect, shortcut::Shortcut, winkey::{self, Press}};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification}, SystemServices::GUID_CONSOLE_DISPLAY_STATE, Threading::{CreateMutexW, OpenMutexW, OpenProcess, PROCESS_TERMINATE, SYNCHRONIZATION_SYNCHRONIZE, TerminateProcess}, WinRT::*};
use windows::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::{Ime::*, KeyboardAndMouse::*}, WindowsAndMessaging::*};
use windows::core::*;

pub(crate) const APPBAR: u32 = WM_APP + 1;
pub(crate) const NOTICE: u32 = WM_APP + 2;
const CLASS: PCWSTR = w!("ShellLayer.Surface");
/// The name by which copies find each other. Test builds can have another with `SHELL_COPY`, so that tests with hidden
/// windows also run while the user's copy does.
pub(crate) fn ours(name: &str) -> HSTRING { match std::env::var("SHELL_COPY") { Ok(c) if cfg!(debug_assertions) => format!("{name}.{c}"), _ => name.into() }.into() }
const CONTROL: &str = "ShellLayer.Control";
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static QUIT: AtomicU32 = AtomicU32::new(0);
static SETTINGS: AtomicU32 = AtomicU32::new(0);
static SHELL: AtomicU32 = AtomicU32::new(0);
static CONTROL_WINDOW: AtomicIsize = AtomicIsize::new(0);
pub(crate) fn control_window() -> HWND { HWND(CONTROL_WINDOW.load(Ordering::Relaxed) as _) }
/// Asks for [`Event::Leave`], which comes at once if the pointer isn't on the window.
pub(crate) fn watch_pointer(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe { let _ = TrackMouseEvent(&mut t); }
}
thread_local!(static ON_END: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) });
// The first half of a character that arrives in two messages, such as an emoji.
thread_local!(static HALF: Cell<u16> = const { Cell::new(0) });

/// Held by the running copy.
const LOCK: &str = "Local\\ShellLayer.Running";

/// Per-thread setup. Keep it alive for as long as the program runs.
pub struct Session { _queue: windows::System::DispatcherQueueController, control: HWND, _lock: HANDLE }

/// Starts the UI thread. Returns None if another copy is already running.
pub fn start() -> Result<Option<Session>> {
    unsafe {
        QUIT.store(RegisterWindowMessageW(w!("ShellLayer.Quit")), Ordering::Relaxed);
        SETTINGS.store(RegisterWindowMessageW(w!("ShellLayer.Settings")), Ordering::Relaxed);
        let lock = CreateMutexW(None, true, &ours(LOCK))?;
        if GetLastError() == ERROR_ALREADY_EXISTS { return Ok(None) }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        attach();
        // Like CoInitializeEx for a UI thread, plus drag and drop.
        windows::Win32::System::Ole::OleInitialize(None)?;
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let hi = GetModuleHandleW(None)?.into();
        let name = ours(CONTROL);
        let procs: [(PCWSTR, WNDPROC); 2] = [(CLASS, Some(surface)), (PCWSTR(name.as_ptr()), Some(control))];
        for (class, f) in procs {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: f, hInstance: hi, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: crate::notice::icon(), ..Default::default() });
        }
        // A real, never-shown top-level window: message-only windows don't receive broadcasts.
        let control = CreateWindowExW(WS_EX_TOOLWINDOW, &name, &HSTRING::from(shell_core::product::NAME), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi), None)?;
        CONTROL_WINDOW.store(control.0 as _, Ordering::Relaxed);
        // Windows ends this with the window.
        let _ = RegisterPowerSettingNotification(control.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        // Tells which windows flash. Without it, the dock only misses that. Windows ends this one, too.
        SHELL.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::Relaxed);
        let _ = RegisterShellHookWindow(control);
        Ok(Some(Session { _queue: queue, control, _lock: lock }))
    }
}

impl Session {
    /// Runs when Windows is about to sign out or shut down.
    pub fn on_end(&self, f: impl FnMut() + 'static) { ON_END.with(|o| *o.borrow_mut() = Some(Box::new(f))) }
    pub fn id(&self) -> WinId { self.control.0 as _ }
}

/// Asks a running copy to exit cleanly, or to show its settings. Returns whether one was found.
pub fn ask_to_quit() -> bool { tell(w!("ShellLayer.Quit")) }
/// Asks a running copy to exit, and waits until it is gone. One that hangs is ended: what it changed is noted on the disk.
/// Returns whether none runs any more.
pub fn close_running() -> bool {
    let runs = || unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &ours(LOCK)).map(|h| { let _ = CloseHandle(h); }) }.is_ok();
    let began = std::time::Instant::now();
    let mut asked = false;
    while runs() {
        let late = began.elapsed().as_secs();
        // One that is just starting has no window yet.
        if !asked { asked = ask_to_quit() }
        if late >= 15 { return false }
        if late >= 10 { end_running() }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    true
}
fn end_running() {
    unsafe {
        let mut id = 0;
        let Ok(h) = FindWindowW(&ours(CONTROL), None) else { return };
        GetWindowThreadProcessId(h, Some(&mut id));
        if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, id) { let _ = TerminateProcess(p, 1); let _ = CloseHandle(p); }
    }
}
pub fn ask_for_settings() -> bool { tell(w!("ShellLayer.Settings")) }
fn tell(what: PCWSTR) -> bool {
    unsafe {
        let m = RegisterWindowMessageW(what);
        // We were just started by the user, so we may pass on the right to come to the front.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        FindWindowW(&ours(CONTROL), None).is_ok_and(|h| PostMessageW(Some(h), m, WPARAM(0), LPARAM(0)).is_ok())
    }
}

extern "system" fn control(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_DISPLAYCHANGE => post(Event::Displays),
        WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => {
            // Only the screens' state was asked for: 0 is off, 1 on, 2 dimmed.
            if let Some(s) = unsafe { (l.0 as *const POWERBROADCAST_SETTING).as_ref() } { post(Event::Screens(s.Data[0] != 0)) }
            return LRESULT(1);
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_POWERBROADCAST => {
            post(Event::Theme);
            if m == WM_POWERBROADCAST && w.0 as u32 == PBT_APMRESUMEAUTOMATIC { post(Event::ClockChanged) }
            if m == WM_POWERBROADCAST { return LRESULT(1) }
        }
        WM_TIMECHANGE => post(Event::ClockChanged),
        WM_ENDSESSION if w.0 != 0 => ON_END.with(|o| if let Some(f) = o.borrow_mut().as_mut() { f() }),
        WAKE => pump(),
        WM_CLIPBOARDUPDATE => crate::clipboard::changed(),
        NOTICE => crate::notice::heard(h, l.0 as u32),
        WM_TIMER if w.0 == TIMER_WIN => follow_win(h),
        WM_TIMER if crate::idle::ticked(w.0) => {}
        // Windows tidies up after it.
        WM_INPUT => { crate::idle::stirred(); return unsafe { DefWindowProcW(h, m, w, l) } }
        WM_TIMER => { unsafe { let _ = KillTimer(Some(h), w.0); } post(Event::Timer(w.0)) }
        // Without the high bit it is a new title or the dark half of a blink.
        _ if m == SHELL.load(Ordering::Relaxed) => if w.0 as u32 == HSHELL_REDRAW | HSHELL_HIGHBIT { post(Event::Attention(crate::apps::main_window(l.0))) },
        _ if m == TASKBAR_CREATED.load(Ordering::Relaxed) => { crate::shell::ask_again(); post(Event::ExplorerRestarted) }
        _ if m == SETTINGS.load(Ordering::Relaxed) => post(Event::ShowSettings),
        _ if m == QUIT.load(Ordering::Relaxed) => post(Event::Quit),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

extern "system" fn surface(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let win = h.0 as WinId;
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    unsafe {
        // The watcher skips our own windows, so the titled ones report for themselves.
        if matches!(m, WM_SHOWWINDOW | WM_ACTIVATE | WM_SIZE | WM_DESTROY) && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW.0 != 0 {
            if m == WM_ACTIVATE { post(Event::Foreground) }
            post(Event::WindowsChanged);
        }
        match m {
            WM_MOUSEMOVE => {
                watch_pointer(h);
                post(Event::Move { win, x, y });
            }
            WM_MOUSELEAVE => post(Event::Leave { win }),
            WM_LBUTTONDOWN => { SetCapture(h); post(Event::Down { win, x, y }) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); post(Event::Up { win, x, y }) }
            WM_RBUTTONUP => post(Event::RightUp { win, x, y }),
            WM_MOUSEACTIVATE if keys(h) == Keys::Passing || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as _),
            WM_ACTIVATE if keys(h) == Keys::Passing => if w.0 as u32 & 0xFFFF != WA_INACTIVE { post(Event::NobodyLeft) },
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP if keys(h) == Keys::Passing => return DefWindowProcW(h, m, w, l),
            // A key that is still held from before doesn't count.
            WM_KEYDOWN | WM_SYSKEYDOWN if keys(h) == Keys::Waking => if l.0 & 1 << 30 == 0 { post(Event::Woken { win }) },
            WM_CHAR | WM_SYSCHAR | WM_KEYUP | WM_SYSKEYUP if keys(h) == Keys::Waking => {}
            WM_SETCURSOR if keys(h) == Keys::Waking => { SetCursor(None); return LRESULT(1) }
            WM_ACTIVATE if w.0 as u32 & 0xFFFF == WA_INACTIVE => post(Event::Deactivated { win }),
            WM_KEYDOWN | WM_SYSKEYDOWN if keys(h) == Keys::Recording => {
                let k = VIRTUAL_KEY(w.0 as u16);
                // Modifiers alone aren't an answer yet. Tab and Escape keep their usual meaning.
                if ![VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].contains(&k) {
                    let (ctrl, alt, shift) = (down(VK_CONTROL), down(VK_MENU), down(VK_SHIFT));
                    let plain = |key| post(Event::Key { win, key, with: With { shift, ctrl } });
                    match k {
                        VK_ESCAPE => plain(Key::Escape),
                        VK_TAB => plain(Key::Tab),
                        _ => post(Event::Combo { win, shortcut: Shortcut::new(ctrl, alt, shift, down(VK_LWIN) || down(VK_RWIN), k.0) }),
                    }
                }
            }
            WM_CHAR | WM_SYSCHAR | WM_SYSKEYUP if keys(h) == Keys::Recording => {}
            // Otherwise Windows would look for a menu here. A window with a title bar has one.
            WM_KEYUP | WM_SYSKEYUP if VIRTUAL_KEY(w.0 as u16) == VK_MENU && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW.0 == 0 => post(Event::AltUp { win }),
            WM_CHAR if keys(h) == Keys::Typing => {
                let c = w.0 as u16;
                // Comes with Ctrl+Space, which is a shortcut.
                if c == b' ' as u16 && down(VK_CONTROL) && !down(VK_MENU) { return LRESULT(0) }
                if (0xD800..0xDC00).contains(&c) { HALF.set(c); return LRESULT(0) }
                let text = String::from_utf16_lossy(&[HALF.take(), c][(c & 0xFC00 != 0xDC00) as usize..]);
                if !text.chars().any(char::is_control) { post(Event::Typed { win, text }) }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let (typing, with) = (keys(h) == Keys::Typing, With { shift: down(VK_SHIFT), ctrl: down(VK_CONTROL) });
                let key = match VIRTUAL_KEY(w.0 as u16) {
                    VK_SPACE if typing && with.ctrl && m == WM_KEYDOWN => Key::Peek,
                    VK_F2 if typing => Key::Rename,
                    // Typed as a character, or Alt+Space for the window's own menu.
                    VK_SPACE if typing || m == WM_SYSKEYDOWN => return DefWindowProcW(h, m, w, l),
                    VK_BACK => Key::Back,
                    VK_DELETE => Key::Delete,
                    VK_A if typing && with.ctrl => Key::SelectAll,
                    VK_C if typing && with.ctrl => Key::Copy,
                    VK_X if typing && with.ctrl => Key::Cut,
                    VK_V if typing && with.ctrl => Key::Paste,
                    VK_LEFT => Key::Left, VK_RIGHT => Key::Right, VK_UP => Key::Up, VK_DOWN => Key::Down, VK_HOME => Key::Home, VK_END => Key::End,
                    VK_RETURN | VK_SPACE => Key::Enter, VK_ESCAPE => Key::Escape, VK_APPS => Key::Menu, VK_TAB => Key::Tab,
                    _ => return DefWindowProcW(h, m, w, l),
                };
                post(Event::Key { win, key, with });
            }
            WM_MOUSEWHEEL => post(Event::Wheel { win, by: (w.0 >> 16) as i16 as f32 / 120. }),
            // Closing is up to the feature that owns the window.
            WM_CLOSE => post(Event::Close { win }),
            WM_DPICHANGED if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                post(Event::Rescaled { win, scale: (w.0 & 0xFFFF) as f32 / 96. });
            }
            APPBAR => match w.0 as u32 {
                windows::Win32::UI::Shell::ABN_FULLSCREENAPP => post(Event::Fullscreen { win, on: l.0 != 0 }),
                windows::Win32::UI::Shell::ABN_POSCHANGED => post(Event::WorkAreaChanged { win }),
                _ => {}
            },
            WM_DPICHANGED => {} // We place the others ourselves after a display change.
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
    /// Like Input, but Windows may give it the keyboard once no app is left to have it. It passes that on, see [`Event::NobodyLeft`].
    Edge,
    /// Shows pixels and takes clicks without becoming active.
    Panel,
    /// Like Panel, but becomes active, so it can take keys and close when it loses focus.
    Popup,
    /// An ordinary window with a title bar, listed with the user's other apps.
    Window,
}

/// What a window does with the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys { Moving = 0, Typing = 1, Recording = 2, /** Wants none, and says so when it gets the keyboard. */ Passing = 3, /** Any key will do, and the pointer isn't shown. */ Waking = 4 }
fn keys(h: HWND) -> Keys { match unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) } { 1 => Keys::Typing, 2 => Keys::Recording, 3 => Keys::Passing, 4 => Keys::Waking, _ => Keys::Moving } }
/// Whether Alt is down at this moment, whoever has the keyboard.
pub fn alt_down() -> bool { unsafe { GetAsyncKeyState(VK_MENU.0 as i32) < 0 } }
/// The key above Tab in the user's keyboard layout, and the character on it. None if it has a special meaning, as in Japanese.
pub fn above_tab() -> Option<(u16, char)> {
    let key = unsafe { MapVirtualKeyW(0x29, MAPVK_VSC_TO_VK) };
    // The highest bit marks an accent that waits for a letter.
    let c = char::from_u32(unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF)?;
    (key != 0 && c > ' ').then_some((key as u16, c))
}
fn down(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }

pub struct Surface { h: HWND }

impl Surface {
    pub fn new(kind: Kind, title: &str) -> Result<Self> {
        unsafe {
            let titled = kind == Kind::Window;
            let mut ex = WS_EX_NOREDIRECTIONBITMAP | if titled { WS_EX_APPWINDOW } else { WS_EX_TOPMOST | WS_EX_TOOLWINDOW };
            if !titled && !matches!(kind, Kind::Popup | Kind::Edge) { ex |= WS_EX_NOACTIVATE }
            if kind == Kind::Picture { ex |= WS_EX_LAYERED | WS_EX_TRANSPARENT }
            let h = CreateWindowExW(ex, CLASS, &HSTRING::from(title), if titled { WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX } else { WS_POPUP }, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            if kind == Kind::Picture { SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)? }
            let on = TRUE;
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            if titled { return Ok(Self { h }) }
            if kind == Kind::Edge { SetWindowLongPtrW(h, GWLP_USERDATA, Keys::Passing as isize); }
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
    /// Like [`Self::place`], but what lies in front of it stays there.
    pub fn resize(&self, r: Rect) { unsafe { let _ = SetWindowPos(self.h, None, r.left, r.top, r.width(), r.height(), SWP_NOZORDER | SWP_NOACTIVATE); } }
    /// Where it is on the screen.
    pub fn area(&self) -> Rect { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.h, &mut r); } Rect::new(r.left, r.top, r.right, r.bottom) }
    /// Whether this window lies in front of another one of ours.
    pub fn in_front_of(&self, o: &Self) -> bool {
        let mut h = self.h;
        while let Ok(next) = unsafe { GetWindow(h, GW_HWNDNEXT) } { if next == o.h { return true } h = next }
        false
    }
    /// Places a titled window so that its inside is `r`.
    pub fn place_inside(&self, r: Rect, scale: f32) {
        unsafe {
            let mut o = RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
            let (style, ex) = (GetWindowLongPtrW(self.h, GWL_STYLE) as u32, GetWindowLongPtrW(self.h, GWL_EXSTYLE) as u32);
            let _ = AdjustWindowRectExForDpi(&mut o, WINDOW_STYLE(style), false, WINDOW_EX_STYLE(ex), (scale * 96.) as u32);
            let _ = SetWindowPos(self.h, None, o.left, o.top, o.right - o.left, o.bottom - o.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    /// Size of the inside, in pixels.
    pub fn inside(&self) -> (i32, i32) { let mut r = RECT::default(); unsafe { let _ = GetClientRect(self.h, &mut r); } (r.right, r.bottom) }
    pub fn dark_title(&self, on: bool) { let on = BOOL::from(on); unsafe { let _ = DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4); } }
    pub fn keys(&self, k: Keys) { unsafe { SetWindowLongPtrW(self.h, GWLP_USERDATA, k as isize); } }
    /// Where an input method should show unfinished text.
    pub fn typing_at(&self, x: i32, y: i32) {
        unsafe {
            let c = ImmGetContext(self.h);
            if c.is_invalid() { return }
            let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x, y }, ..Default::default() });
            let _ = ImmReleaseContext(self.h, c);
        }
    }
    /// Leaves it out of screenshots, recordings and screen sharing.
    pub fn private(&self, on: bool) -> bool { unsafe { SetWindowDisplayAffinity(self.h, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_ok() } }
    /// In front of our other windows too, without becoming active.
    pub fn raise(&self) { unsafe { let _ = SetWindowPos(self.h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    pub fn show(&self, on: bool) { unsafe { let _ = ShowWindow(self.h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }); } }
    pub fn activate(&self) -> bool {
        unsafe {
            if IsIconic(self.h).as_bool() { let _ = ShowWindow(self.h, SW_RESTORE); }
            let ok = SetForegroundWindow(self.h).as_bool(); let _ = SetFocus(Some(self.h)); ok }
    }
    /// Like [`Self::activate`], also while something of Windows' own that the user has just opened is in front.
    pub fn take_over(&self) -> bool { self.activate(); to_front(self.h, self.h) && { unsafe { let _ = SetFocus(Some(self.h)); } true } }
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
    /// Whether the window exists at this place inside it, as limited by [`Self::region`].
    pub fn takes(&self, x: i32, y: i32) -> bool {
        unsafe {
            let r = CreateRectRgn(0, 0, 0, 0);
            let inside = if GetWindowRgn(self.h, r) == RGN_ERROR { let (w, h) = self.inside(); (0..w).contains(&x) && (0..h).contains(&y) } else { PtInRegion(r, x, y).as_bool() };
            let _ = DeleteObject(r.into());
            inside
        }
    }
}
impl Drop for Surface { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.h); } } }

/// When [`to_front`] last pressed its key, as Windows counts time. Tests need it to tell that from a person.
static PRESSED: AtomicU32 = AtomicU32::new(0);
pub fn last_pressed() -> u32 { PRESSED.load(Ordering::Relaxed) }

/// Whether the Windows key went down since [`forget_windows_key`]. Only known while someone holds a [`WinKey`].
static WINDOWS_KEY: AtomicBool = AtomicBool::new(false);
pub fn windows_key_pressed() -> bool { WINDOWS_KEY.load(Ordering::Relaxed) }
pub fn forget_windows_key() { WINDOWS_KEY.store(false, Ordering::Relaxed) }

fn press(keys: &[(VIRTUAL_KEY, bool)]) {
    let all: Vec<INPUT> = keys.iter().map(|(k, up)| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: if *up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } }).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32); }
    PRESSED.store(unsafe { windows::Win32::System::SystemInformation::GetTickCount() }, Ordering::Relaxed);
}
/// Not assigned to any key, so no app does anything with it.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Keeps Windows' own Start closed, and sends [`Event::WindowsKey`] when the Windows key was pressed and let go by itself.
///
/// Windows lets a program register that key as a shortcut, and tells it as soon as the key goes down. Its own Start still
/// opens when the key comes up, but not if another key was pressed in between, so we press one that no keyboard has.
/// Combinations such as Win+E work as before.
pub struct WinKey(());
const WIN_KEYS: [(i32, VIRTUAL_KEY); 2] = [(9100, VK_LWIN), (9101, VK_RWIN)];
const TIMER_WIN: usize = 9100;
thread_local!(static WIN: Cell<(HWND, VIRTUAL_KEY)> = const { Cell::new((HWND(std::ptr::null_mut()), VK_LWIN)) });

impl WinKey {
    /// None if another app has the key. `control` is [`Session::id`].
    pub fn new(control: WinId) -> Option<Self> {
        WIN.set((HWND(control as _), VK_LWIN));
        // Dropping it lets go of whatever was registered.
        let s = Self(());
        WIN_KEYS.iter().all(|(id, k)| unsafe { RegisterHotKey(None, *id, MOD_WIN | MOD_NOREPEAT, k.0 as u32) }.is_ok()).then_some(s)
    }
}
impl Drop for WinKey {
    fn drop(&mut self) {
        for (id, _) in WIN_KEYS { drop_hotkey(id) }
        cancel_timer(WIN.get().0.0 as _, TIMER_WIN);
    }
}
fn is_down(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }
/// The states of all other keys and mouse buttons. Which one is pressed doesn't matter, and isn't kept.
fn others() -> impl Iterator<Item = i16> { (1..255).filter(|k| ![VK_LWIN.0, VK_RWIN.0, NO_KEY.0].contains(k)).map(|k| unsafe { GetAsyncKeyState(k as i32) }) }
/// Handles the shortcut, if it is one of [`WinKey`]'s.
pub(crate) fn win_pressed(id: i32) -> bool {
    let Some((_, key)) = WIN_KEYS.into_iter().find(|k| k.0 == id) else { return false };
    let (control, _) = WIN.get();
    WIN.set((control, key));
    WINDOWS_KEY.store(true, Ordering::Relaxed);
    let arrived = || unsafe { GetAsyncKeyState(NO_KEY.0 as i32) } != 0;
    arrived();
    // Let go already means that we were too slow, and Windows opens its own.
    if is_down(key) {
        // The other key of a combination may be down already, and up again before the timer looks.
        let joined = winkey::joined(others());
        press(&[(NO_KEY, false), (NO_KEY, true)]);
        // Windows drops it without a word while an app that runs as administrator is in front, and opens its own too.
        if arrived() && !joined { timer(control.0 as _, TIMER_WIN, 10) }
    }
    true
}
/// Runs only while the key is held, and until another one is pressed. Windows has no message for letting it go.
fn follow_win(control: HWND) {
    // Asked first, so a key pressed while we look can't be missed.
    let down = is_down(WIN.get().1);
    let press = winkey::look(others(), down);
    if press == Press::Held { return }
    cancel_timer(control.0 as _, TIMER_WIN);
    // Nothing is in front while the PC is locked, as after Win+L.
    if press == Press::Alone && !unsafe { GetForegroundWindow() }.is_invalid() { post(Event::WindowsKey) }
}

/// Closes Windows' Start with Ctrl+Esc, the same as its own key, or Search with Esc. Keys that are still held from a shortcut would change its meaning, so they are let go first.
pub(crate) fn close_panel(start: bool) {
    let held = [VK_LWIN, VK_RWIN, VK_CONTROL, VK_SHIFT].into_iter().filter(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0).map(|k| (k, true));
    let keys: &[_] = if start { &[(VK_CONTROL, false), (VK_ESCAPE, false), (VK_ESCAPE, true), (VK_CONTROL, true)] } else { &[(VK_ESCAPE, false), (VK_ESCAPE, true)] };
    press(&held.chain(keys.iter().copied()).collect::<Vec<_>>());
}

/// Brings a window to the front, and says whether it is there. `ours` is one of our windows.
/// Windows allows that to a program whose shortcut was just pressed. So if it refuses, we take a shortcut on a key
/// that no keyboard has for a moment, and press it. No other app sees that key. While Windows' Start is open, not even that works.
pub(crate) fn to_front(h: HWND, ours: HWND) -> bool {
    const ID: i32 = 9000;
    let there = || unsafe { SetForegroundWindow(h).as_bool() && GetForegroundWindow() == h };
    if there() { return true }
    // The user may still hold a key of the shortcut that opened Windows' own.
    let held = [HOT_KEY_MODIFIERS(0), MOD_WIN, MOD_CONTROL, MOD_ALT, MOD_WIN | MOD_SHIFT];
    unsafe {
        for (i, m) in held.iter().enumerate() { let _ = RegisterHotKey(Some(ours), ID + i as i32, *m | MOD_NOREPEAT, NO_KEY.0 as u32); }
        press(&[(NO_KEY, false), (NO_KEY, true)]);
        // It arrives within a few milliseconds, or not at all.
        let mut m = MSG::default();
        for _ in 0..40 {
            if PeekMessageW(&mut m, Some(ours), WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool() { break }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let done = there();
        for i in 0..held.len() { let _ = UnregisterHotKey(Some(ours), ID + i as i32); }
        done
    }
}

/// Fires once as [`Event::Timer`]. Starting it again resets it.
pub fn timer(s: WinId, id: usize, ms: u32) { unsafe { SetTimer(Some(HWND(s as _)), id, ms, None); } }
pub fn cancel_timer(s: WinId, id: usize) { unsafe { let _ = KillTimer(Some(HWND(s as _)), id); } }

/// Asks for a shortcut that works everywhere, replacing the one with this id. Fails if another app already owns it.
pub fn hotkey(id: i32, s: Shortcut) -> bool {
    drop_hotkey(id);
    let mut m = MOD_NOREPEAT;
    for (on, k) in [(s.ctrl, MOD_CONTROL), (s.alt, MOD_ALT), (s.shift, MOD_SHIFT), (s.win, MOD_WIN)] { if on { m |= k } }
    unsafe { RegisterHotKey(None, id, m, s.key as u32).is_ok() }
}
pub fn drop_hotkey(id: i32) { unsafe { let _ = UnregisterHotKey(None, id); } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{run, take};
    use std::sync::{Mutex, MutexGuard};

    /// There is one queue for all events, so tests that read it take turns.
    fn alone() -> MutexGuard<'static, ()> { static TURN: Mutex<()> = Mutex::new(()); TURN.lock().unwrap_or_else(|e| e.into_inner()) }

    /// With a window outside the screen, on a thread of its own as if it were another app's.
    #[test]
    fn hears_of_moved_windows_but_little_of_the_pointer() {
        use std::{sync::mpsc::channel, thread::sleep, time::{Duration, Instant}};
        use windows::Win32::UI::Accessibility::NotifyWinEvent;
        let _turn = alone();
        attach();
        let ((tell, told), (done, end)) = (channel(), channel::<()>());
        let other = std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP | WS_VISIBLE, -20000, -20000, 9, 9, None, None, None, None).unwrap();
            let to = |x| { let _ = SetWindowPos(h, None, x, -20000, 9, 9, SWP_NOACTIVATE | SWP_NOZORDER); };
            tell.send(windows::Win32::System::Threading::GetCurrentThreadId()).unwrap();
            let wait = |ms| sleep(Duration::from_millis(ms));
            wait(300);
            // The second and third come during the pause after the first.
            for x in [-20100, -20200, -20300] { to(x); wait(15); }
            wait(500);
            tell.send(0).unwrap();
            for _ in 0..60 { NotifyWinEvent(EVENT_OBJECT_LOCATIONCHANGE, h, OBJID_CURSOR.0, 0); wait(8); }
            // Moved while the pointer moves.
            to(-20400);
            wait(300);
            tell.send(0).unwrap();
            let _ = end.recv();
            let _ = DestroyWindow(h);
        });
        let moves = crate::shell::Moving::of(told.recv().unwrap());
        while take().is_some() {}
        // Until the other thread goes on to its next part: how often a window moved, and what was heard.
        let part = || {
            let (from, mut n, mut m) = (crate::shell::HEARD.load(Ordering::Relaxed), 0, MSG::default());
            let began = Instant::now();
            while told.try_recv().is_err() {
                assert!(began.elapsed() < Duration::from_secs(20));
                unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
                while let Some(e) = take() { if matches!(e, Event::WindowsMoved) { n += 1 } }
                sleep(Duration::from_millis(1));
            }
            (n, crate::shell::HEARD.load(Ordering::Relaxed) - from)
        };
        let (moved, _) = part();
        assert!((2..=3).contains(&moved), "once at once, and once for where it ended: {moved}");
        let (moved, heard) = part();
        assert!((1..=2).contains(&moved), "{moved}");
        assert!((2..=20).contains(&heard), "60 steps of the pointer woke us {heard} times");
        drop(moves);
        done.send(()).unwrap();
        other.join().unwrap();
    }
    /// Prints what the pointer's movements cost us, with a plain hook and with ours. Moves nothing:
    /// cargo test --profile fast -p platform live_moves -- --ignored --nocapture
    #[test]
    #[ignore = "for measuring"]
    fn live_moves() {
        use std::{sync::mpsc::channel, thread::sleep, time::Duration};
        use windows::Win32::{System::{Threading::*, WindowsProgramming::QueryThreadCycleTime}, UI::Accessibility::*};
        extern "system" fn plain(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) { assert_eq!(object, OBJID_CURSOR.0) }
        let _turn = alone();
        attach();
        let (tell, told) = channel();
        std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            tell.send(GetCurrentThreadId()).unwrap();
            loop { NotifyWinEvent(EVENT_OBJECT_LOCATIONCHANGE, h, OBJID_CURSOR.0, 0); sleep(Duration::from_millis(8)); }
        });
        let from = told.recv().unwrap();
        // Two seconds of messages, in millions of cycles for each second.
        let cost = || unsafe {
            let (mut a, mut b, mut m) = (0, 0, MSG::default());
            let t = SetTimer(None, 0, 2000, None);
            QueryThreadCycleTime(GetCurrentThread(), &mut a).unwrap();
            while GetMessageW(&mut m, None, 0, 0).as_bool() && !(m.message == WM_TIMER && m.wParam.0 == t) { DispatchMessageW(&m); }
            QueryThreadCycleTime(GetCurrentThread(), &mut b).unwrap();
            let _ = KillTimer(None, t);
            (b - a) as f64 / 2e6
        };
        for _ in 0..6 {
            let hook = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(plain), GetCurrentProcessId(), from, WINEVENT_OUTOFCONTEXT) };
            let old = cost();
            unsafe { let _ = UnhookWinEvent(hook); }
            let moves = crate::shell::Moving::of(from);
            let new = cost();
            drop(moves);
            println!("a plain hook {old:.1}, ours {new:.1} million cycles a second");
        }
    }
    #[test]
    fn backspace_arrives_where_nothing_is_typed() {
        let _turn = alone();
        // Not `start`, which would make another test skip itself.
        attach();
        unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(surface), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: CLASS, ..Default::default() }); }
        let win = Surface::new(Kind::Popup, "Key test").unwrap();
        for typing in [false, true] {
            win.keys(if typing { Keys::Typing } else { Keys::Moving });
            unsafe { SendMessageW(win.h, WM_KEYDOWN, Some(WPARAM(VK_BACK.0 as _)), None); }
            let mut seen = vec![];
            while let Some(e) = take() { if let Event::Key { key, .. } = e { seen.push(key) } }
            assert_eq!(seen, [Key::Back], "typing: {typing}");
        }
    }

    #[test]
    fn letting_go_of_alt_is_reported_by_panels_only() {
        let _turn = alone();
        attach();
        unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(surface), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: CLASS, ..Default::default() }); }
        for (kind, told) in [(Kind::Popup, 2), (Kind::Window, 0)] {
            let win = Surface::new(kind, "Alt test").unwrap();
            // It counts as an ordinary key once another key was pressed with it.
            for m in [WM_SYSKEYUP, WM_KEYUP] { unsafe { SendMessageW(win.h, m, Some(WPARAM(VK_MENU.0 as _)), None); } }
            unsafe { SendMessageW(win.h, WM_KEYUP, Some(WPARAM(VK_SHIFT.0 as _)), None); }
            let mut n = 0;
            while let Some(e) = take() { if matches!(e, Event::AltUp { win: w } if w == win.id()) { n += 1 } }
            assert_eq!(n, told);
        }
        println!("above Tab: {:?}", above_tab());
    }

    #[test]
    fn the_strip_passes_the_keyboard_on_and_reports_nothing_else() {
        let _turn = alone();
        attach();
        unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(surface), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: CLASS, ..Default::default() }); }
        // The test before may have closed a titled window, which reports that.
        while take().is_some() {}
        let win = Surface::new(Kind::Edge, "Edge test").unwrap();
        // Windows only gives the keyboard to windows without this, once no app is left.
        assert_eq!(unsafe { GetWindowLongPtrW(win.h, GWL_EXSTYLE) } as u32 & WS_EX_NOACTIVATE.0, 0);
        unsafe {
            assert_eq!(SendMessageW(win.h, WM_MOUSEACTIVATE, None, None).0, MA_NOACTIVATE as isize, "a click must not take the keyboard from an app");
            // Gets the keyboard, a key arrives before it is passed on, and it is gone again.
            for (m, w) in [(WM_ACTIVATE, WA_ACTIVE), (WM_KEYDOWN, VK_RETURN.0 as u32), (WM_KEYUP, VK_RETURN.0 as u32), (WM_ACTIVATE, WA_INACTIVE)] { SendMessageW(win.h, m, Some(WPARAM(w as _)), None); }
        }
        let seen: Vec<Event> = std::iter::from_fn(take).collect();
        assert!(matches!(seen[..], [Event::NobodyLeft]), "{seen:?}");
    }

    /// Shows a small window for a moment, without the focus. cargo test -p platform flashing -- --ignored
    #[test]
    #[ignore = "shows a window for a second"]
    fn a_flashing_window_is_reported_and_a_new_title_is_not() {
        let Some(session) = start().unwrap() else { panic!("another copy is running: set SHELL_COPY") };
        let win = Surface::new(Kind::Window, "Flash test").unwrap();
        win.place_inside(Rect::new(80, 220, 320, 300), 1.);
        win.show(true);
        let wait = |ms| { timer(session.id(), 99, ms); let mut seen = vec![]; run(|e| match e { Event::Timer(99) => false, Event::Attention(h) => { seen.push(h); true } _ => true }); seen };
        wait(300);
        unsafe { let _ = SetWindowTextW(win.h, w!("Another title")); }
        assert!(!wait(300).contains(&win.id()), "a new title counted as flashing");
        let f = FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: win.h, dwFlags: FLASHW_TRAY, uCount: 1, dwTimeout: 0 };
        unsafe { let _ = FlashWindowEx(&f); }
        assert!(wait(700).contains(&win.id()), "flashing was not reported");
        while take().is_some() {}
    }

    /// Flashes a small window, so that Windows brings its hidden taskbar up. cargo test -p platform sliding -- --ignored
    #[test]
    #[ignore = "shows a window and the taskbar for a few seconds"]
    fn a_sliding_taskbar_is_reported() {
        use crate::shell::{Slides, monitors, taskbar};
        if !taskbar::auto_hides() || !taskbar::at_bottom() || !taskbar::shows_flashing() { println!("skipped: this taskbar doesn't slide in"); return }
        let Some(session) = start().unwrap() else { panic!("another copy is running: set SHELL_COPY") };
        let screen = monitors()[0].free;
        assert!(taskbar::at(screen).unwrap().0 <= 4, "the taskbar is already there");
        let _slides = Slides::new().unwrap();
        let win = Surface::new(Kind::Window, "Taskbar test").unwrap();
        win.place_inside(Rect::new(80, 220, 320, 300), 1.);
        win.show(true);
        let f = FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: win.h, dwFlags: FLASHW_TRAY, uCount: 1, dwTimeout: 0 };
        unsafe { let _ = FlashWindowEx(&f); }
        // Windows sometimes takes a second before it starts.
        timer(session.id(), 99, 4000);
        let (mut steps, begun) = (vec![], std::time::Instant::now());
        let there = |s: &[(u128, i32, i32)]| s.last().is_some_and(|(_, now, high)| now >= high);
        run(|e| match e { Event::Timer(99) => false, Event::TaskbarMoved => { steps.extend(taskbar::at(screen).map(|(now, high)| (begun.elapsed().as_millis(), now, high))); !there(&steps) } _ => true });
        println!("milliseconds, pixels on the screen, height: {steps:?}");
        assert!(there(&steps), "the taskbar never arrived");
        while take().is_some() {}
    }
}
