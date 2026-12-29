//! Monitors, the Windows taskbar, reserved screen space and window-change events.
use crate::events::{Event, WinId, post};
use crate::window::{APPBAR, Kind, Surface};
use shell_core::{fullscreen::Rect, settings::Edge};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock, atomic::{AtomicU32, Ordering}, mpsc::{Sender, channel}};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::{Accessibility::*, HiDpi::*, Shell::*, WindowsAndMessaging::*};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{BOOL, implement, w};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor { pub rect: Rect, /** Without the taskbar, unless it hides itself. Space that we reserve still counts as free. */ pub free: Rect, pub work: Rect, pub scale: f32, pub primary: bool }

impl Monitor {
    /// Whether nothing we draw for would change. The work area doesn't count, as we change that ourselves.
    pub fn same(&self, o: &Self) -> bool { (self.rect, self.free, self.scale, self.primary) == (o.rect, o.free, o.scale, o.primary) }
}

pub(crate) fn from(r: RECT) -> Rect { Rect::new(r.left, r.top, r.right, r.bottom) }

/// Every taskbar that is always there. Windows 11 26H2 lets the user put it at any edge.
fn taskbars() -> Vec<Rect> {
    if taskbar::auto_hides() { return vec![] }
    // Asked for, as the window itself may still be on its way there.
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    let mut all = if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut d) } != 0 { vec![from(d.rc)] } else { vec![] };
    for h in others() {
        let mut r = RECT::default();
        if unsafe { IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() } { all.push(from(r)) }
    }
    all
}
/// The taskbars of the other monitors.
fn others() -> impl Iterator<Item = HWND> {
    let next = |last| unsafe { FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) }.ok();
    std::iter::successors(next(None), move |h| next(Some(*h)))
}

pub fn monitors() -> Vec<Monitor> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut i).as_bool() {
                let (mut x, mut y) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                (*(out.0 as *mut Vec<Monitor>)).push(Monitor { rect: from(i.rcMonitor), free: from(i.rcMonitor), work: from(i.rcWork), scale: x as f32 / 96., primary: i.dwFlags & 1 != 0 });
            }
        }
        true.into()
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)); }
    let bars = taskbars();
    for m in &mut v { m.free = bars.iter().fold(m.free, |r, b| r.without(*b)) }
    v.sort_by_key(|m| (!m.primary, m.rect.left, m.rect.top));
    v
}

/// Where the user is working: the window in front, or else the pointer.
pub fn here() -> (i32, i32) {
    unsafe {
        let mut r = RECT::default();
        if let Some((h, false)) = crate::apps::front() && !crate::apps::minimized(h) && GetWindowRect(HWND(h as _), &mut r).is_ok() { return ((r.left + r.right) / 2, (r.top + r.bottom) / 2) }
        pointer()
    }
}
pub fn pointer() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }

/// Tells when Windows' own Start comes up, as [`Event::WindowsStart`], through the interface Windows has for that.
pub struct StartWatch { of: IAppVisibility, cookie: u32 }
#[implement(IAppVisibilityEvents)]
struct Seen;
impl IAppVisibilityEvents_Impl for Seen_Impl {
    fn AppVisibilityOnMonitorChanged(&self, _: HMONITOR, _: MONITOR_APP_VISIBILITY, _: MONITOR_APP_VISIBILITY) -> windows::core::Result<()> { Ok(()) }
    fn LauncherVisibilityChange(&self, visible: BOOL) -> windows::core::Result<()> { post(Event::WindowsStart(visible.as_bool())); Ok(()) }
}
impl StartWatch {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let of: IAppVisibility = CoCreateInstance(&AppVisibility, None, CLSCTX_INPROC_SERVER)?;
            let cookie = of.Advise(&IAppVisibilityEvents::from(Seen))?;
            Ok(Self { of, cookie })
        }
    }
    pub fn visible(&self) -> bool { unsafe { self.of.IsLauncherVisible() }.is_ok_and(|v| v.as_bool()) }
}
impl Drop for StartWatch { fn drop(&mut self) { unsafe { let _ = self.of.Unadvise(self.cookie); } } }

/// What of Windows' own can be in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Native { Start, Search, Taskbar }

/// Whether the Start menu, Windows Search or the taskbar has the keyboard. Windows 11 gives it to Search for both of the
/// first two, so only [`StartWatch`] tells them apart. The names aren't documented.
/// If they change, this says no, and Windows' own just stays.
pub fn native() -> Option<Native> {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() { None } else { native_of(h) }
}
pub(crate) fn native_of(h: HWND) -> Option<Native> {
    match crate::apps::class(h).as_str() {
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => Some(Native::Taskbar),
        "Windows.UI.Core.CoreWindow" => match crate::apps::program_of(h).as_str() { "startmenuexperiencehost.exe" => Some(Native::Start), "searchhost.exe" | "searchapp.exe" => Some(Native::Search), _ => None },
        _ => None,
    }
}
/// Closes Windows' own Start or Search the way the user would, with a key, but only if one of them really has the keyboard.
/// Start takes 16 ms to go with Ctrl+Esc, and 200 with Esc. As that key also opens it, `start` must be certain.
/// While they are open, Windows lets no other program come to the front.
pub fn dismiss(start: bool) -> bool { let there = matches!(native(), Some(Native::Start | Native::Search)); if there { crate::window::close_panel(start) } there }
/// Gives the keyboard to an app, or to the desktop if there is none, so that what Windows opened goes away.
/// `ours` is any of our windows.
pub fn give_to(h: shell_core::apps::Handle, ours: WinId) {
    let app = HWND(h as _);
    unsafe {
        let there = h != 0 && IsWindow(Some(app)).as_bool() && IsWindowVisible(app).as_bool() && !IsIconic(app).as_bool();
        crate::window::to_front(if there { GetLastActivePopup(app) } else { GetShellWindow() }, HWND(ours as _));
    }
}

pub mod taskbar {
    use super::*;
    pub fn auto_hides() -> bool {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0 }
    }
    /// Whether there is one yet. Right after signing in, we may be there before it.
    pub fn there() -> bool { unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok() }
    /// The only place where Windows lets it hide itself.
    pub fn at_bottom() -> bool {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut d) == 0 || d.uEdge == ABE_BOTTOM }
    }
    /// Whether Windows brings a hidden taskbar up while an app flashes. There is no supported way to change this,
    /// or to ask: this is where Windows keeps the user's choice. If that ever moves, we take it for the usual one.
    pub fn shows_flashing() -> bool {
        let (mut on, mut size) = (1u32, 4u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"), w!("TaskbarFlashing"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut size)) };
        r != ERROR_SUCCESS || on != 0
    }
    /// How much of a taskbar is on the screen at the bottom of `r`, and its height. Nothing if there is none at the bottom.
    pub fn at(r: Rect) -> Option<(i32, i32)> {
        let main = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok();
        main.into_iter().chain(others()).find_map(|h| {
            let mut b = RECT::default();
            if unsafe { !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut b).is_err() } { return None }
            let here = b.left < r.right && b.right > r.left && b.top > r.top + r.height() / 2 && b.top <= r.bottom && b.bottom >= r.bottom;
            here.then_some((r.bottom - b.top, b.bottom - b.top))
        })
    }
    /// Brings the hidden taskbar up, and gives it the keyboard. It hides again once another window is used.
    pub fn reveal(ours: WinId) { if let Ok(h) = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) } { crate::window::to_front(h, HWND(ours as _)); } }
    pub fn set_auto_hide(on: bool) {
        if on == auto_hides() { return }
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, lParam: LPARAM(if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize), ..Default::default() };
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d); }
    }
}

/// Invisible strips over the screen edge where a hidden taskbar waits for the pointer, so it doesn't slide in.
/// The taskbar itself isn't touched, and is as before once these are dropped.
///
/// When the last open window goes away, Windows gives the keyboard to the first window in front that takes it. That was the
/// taskbar, which then slides in for a second, even if it loses the keyboard at once. The strips lie in front of it, so they get it instead.
#[derive(Default)]
pub struct Guard(Vec<Strip>);
/// `edge` is where its taskbar waits, and `at` where the strip is.
struct Strip { win: Surface, edge: Rect, at: Rect }
impl Guard {
    /// How much of a hidden taskbar stays on the screen, in physical pixels at any scaling.
    const DEEP: i32 = 2;
    /// Where a strip waits while a fullscreen app has the monitor: outside every screen, but still there to take the keyboard.
    const ASIDE: Rect = Rect { left: -32000, top: -32000, right: -32000 + Self::DEEP, bottom: -32000 + Self::DEEP };
    /// Covers the bottom edge of these monitors, apart from those that a fullscreen app has for itself.
    pub fn cover(&mut self, monitors: impl Iterator<Item = (Rect, bool)>) -> windows::core::Result<()> {
        let places: Vec<(Rect, Rect)> = monitors.map(|(m, fullscreen)| { let edge = m.foot(Self::DEEP); (edge, if fullscreen { Self::ASIDE } else { edge }) }).collect();
        if self.0.iter().map(|s| (s.edge, s.at)).eq(places.iter().copied()) { return Ok(()) }
        self.0.truncate(places.len());
        for (i, (edge, at)) in places.into_iter().enumerate() {
            if i == self.0.len() { self.0.push(Strip { win: Surface::new(Kind::Edge, "Screen edge")?, edge, at }) }
            let s = &mut self.0[i];
            (s.edge, s.at) = (edge, at);
            s.win.resize(at);
            s.win.show(true);
        }
        self.raise();
        Ok(())
    }
    /// The taskbar goes to the front whenever it is used, and stays there when it hides again.
    /// The strips go just in front of it and no further, so a dock that is in front as well keeps its edge.
    /// Windows puts the taskbar behind a fullscreen app, and gives the keyboard to what is next behind an app that closes.
    /// So the strip goes there with it.
    pub fn raise(&self) {
        for s in &self.0 {
            let next = tray(&s.edge).and_then(|(h, _)| unsafe { GetWindow(h, GW_HWNDPREV) }.ok());
            if next == Some(s.win.hwnd()) { continue }
            let put = |after| unsafe { SetWindowPos(s.win.hwnd(), Some(after), s.at.left, s.at.top, s.at.width(), s.at.height(), SWP_NOACTIVATE) };
            if next.is_none_or(|n| put(n).is_err()) { let _ = put(HWND_TOPMOST); }
        }
    }
    /// Where on the screen the pointer is, if it reached a strip while the taskbar there is hidden.
    pub fn touched(&self, win: WinId, x: i32, y: i32) -> Option<(i32, i32)> {
        let s = self.0.iter().find(|s| s.win.id() == win)?;
        tray(&s.edge).is_none_or(|(_, r)| r.top >= s.edge.top).then_some((s.at.left + x, s.at.top + y))
    }
}

/// The taskbar that reaches into `area`, and where it is.
fn tray(area: &Rect) -> Option<(HWND, Rect)> {
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut last = None;
        while let Ok(h) = unsafe { FindWindowExW(None, last, class, None) } {
            let mut r = RECT::default();
            if unsafe { GetWindowRect(h, &mut r) }.is_ok() && r.left < area.right && r.right > area.left && r.top < area.bottom && r.bottom > area.top { return Some((h, from(r))) }
            last = Some(h);
        }
    }
    None
}

/// Screen space reserved at an edge. Released when dropped.
///
/// Explorer can take a second to answer these calls, so a thread of their own makes them,
/// in order, and the dock and bar keep reacting meanwhile.
pub struct AppBar { win: WinId, asked: Cell<Option<(Option<Space>, u32)>> }

/// Counts the times all reserved space has to be asked for again.
static ROUND: AtomicU32 = AtomicU32::new(0);
/// Makes the next `reserve` calls ask again even if nothing changed, because Explorer forgot them or their order matters.
pub fn ask_again() { ROUND.fetch_add(1, Ordering::Relaxed); }

enum Ask { Register(WinId, Option<Space>), Remove(WinId, Sender<()>) }
#[derive(Clone, Copy, PartialEq)]
struct Space { edge: Option<Edge>, monitor: Rect, size: i32 }

fn ask(a: Ask) {
    static THREAD: OnceLock<Mutex<Sender<Ask>>> = OnceLock::new();
    let tx = THREAD.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("space".into()).spawn(move || for a in rx {
            match a {
                Ask::Register(win, space) => { remove(win); register(win, space) }
                Ask::Remove(win, done) => { remove(win); let _ = done.send(()); }
            }
        }).expect("start space thread");
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send(a);
}
fn data(win: WinId) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(win as _), uCallbackMessage: APPBAR, ..Default::default() } }
fn remove(win: WinId) { unsafe { SHAppBarMessage(ABM_REMOVE, &mut data(win)); } }
fn register(win: WinId, space: Option<Space>) {
    let mut d = data(win);
    unsafe { SHAppBarMessage(ABM_NEW, &mut d); }
    let Some(Space { edge, monitor, size }) = space else { return };
    d.uEdge = match edge { None => ABE_TOP, Some(Edge::Bottom) => ABE_BOTTOM, Some(Edge::Left) => ABE_LEFT, Some(Edge::Right) => ABE_RIGHT };
    d.rc = RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut d);
        match d.uEdge {
            ABE_TOP => d.rc.bottom = d.rc.top + size,
            ABE_BOTTOM => d.rc.top = d.rc.bottom - size,
            ABE_LEFT => d.rc.right = d.rc.left + size,
            _ => d.rc.left = d.rc.right - size,
        }
        SHAppBarMessage(ABM_SETPOS, &mut d);
    }
}

impl AppBar {
    pub fn new(s: &Surface) -> Self { Self { win: s.id(), asked: Cell::new(None) } }
    /// Every change freezes all windows for half a second, so an unchanged request isn't repeated.
    fn want(&self, s: Option<Space>) {
        let now = Some((s, ROUND.load(Ordering::Relaxed)));
        if self.asked.replace(now) != now { ask(Ask::Register(self.win, s)) }
    }
    /// Reserves `size` pixels at an edge, or at the top without one. Also starts reports of fullscreen apps.
    pub fn reserve(&self, edge: Option<Edge>, monitor: Rect, size: i32) { self.want(Some(Space { edge, monitor, size })) }
    /// Takes no space, but still hears about fullscreen apps.
    pub fn listen(&self) { self.want(None) }
}
impl Drop for AppBar {
    /// Waits, because the space must be free before the window or the program is gone.
    fn drop(&mut self) {
        let (tx, rx) = channel();
        ask(Ask::Remove(self.win, tx));
        let _ = rx.recv_timeout(std::time::Duration::from_secs(5));
    }
}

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

/// How long [`Moves`] stops listening after it heard something, in milliseconds. Whoever waits for windows to come to
/// rest has to wait longer than this and a timer's delay.
const PAUSE: u32 = 80;
/// Tells when windows of the app in front move or change size, as [`Event::WindowsMoved`]. Only for one app, and only
/// while something needs it. Windows also reports each step of the pointer and of the text cursor here, up to 125 a second,
/// and that can't be left out. Each costs about 0.1 ms, so it pauses after each, and then compares where the windows are.
pub struct Moves(Rc<Moving>);
#[derive(Default)]
pub(crate) struct Moving { app: Cell<(u32, u32)>, hook: Cell<HWINEVENTHOOK>, timer: Cell<usize>, places: RefCell<Vec<(isize, RECT)>> }
thread_local!(static MOVING: RefCell<Vec<Rc<Moving>>> = const { RefCell::new(vec![]) });

#[cfg(test)]
pub(crate) static HEARD: AtomicU32 = AtomicU32::new(0);

impl Moves {
    pub fn new() -> Self {
        let mut m = Self(Rc::default());
        MOVING.with(|all| all.borrow_mut().push(m.0.clone()));
        m.follow();
        m
    }
    /// Call when another app came to the front.
    pub fn follow(&mut self) {
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        self.0.follow(pid, thread);
    }
}
impl Default for Moves { fn default() -> Self { Self::new() } }
impl Drop for Moves { fn drop(&mut self) { self.0.stop(); MOVING.with(|all| all.borrow_mut().retain(|m| !Rc::ptr_eq(m, &self.0))) } }

impl Moving {
    /// Follows a thread of the tests, whatever is in front.
    #[cfg(test)]
    pub(crate) fn of(thread: u32) -> Moves { let m = Moves::new(); m.0.follow(std::process::id(), thread); m }
    fn find(which: impl Fn(&Moving) -> bool) -> Option<Rc<Moving>> { MOVING.with(|all| all.borrow().iter().find(|m| which(m)).cloned()) }
    fn follow(&self, pid: u32, thread: u32) {
        self.stop();
        self.app.set((pid, thread));
        if thread != 0 { self.listen(); self.changed(); }
    }
    fn stop(&self) {
        let (hook, timer) = (self.hook.take(), self.timer.take());
        if !hook.is_invalid() { unsafe { let _ = UnhookWinEvent(hook); } }
        if timer != 0 { unsafe { let _ = KillTimer(None, timer); } }
    }
    fn listen(&self) {
        extern "system" fn moved(hook: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
            let Some(m) = Moving::find(|m| m.hook.get() == hook) else { return };
            #[cfg(test)]
            HEARD.fetch_add(1, Ordering::Relaxed);
            m.stop();
            m.timer.set(unsafe { SetTimer(None, 0, PAUSE, Some(again)) });
            // Without a timer it would never listen again.
            if m.timer.get() == 0 { m.listen() }
            if object == OBJID_WINDOW.0 && child == 0 && unsafe { GetAncestor(h, GA_ROOT) } == h { post(Event::WindowsMoved) }
        }
        extern "system" fn again(_: HWND, _: u32, timer: usize, _: u32) {
            let Some(m) = Moving::find(|m| m.timer.get() == timer) else { return };
            m.stop();
            // Listens first, so that nothing is missed in between.
            m.listen();
            if m.changed() { post(Event::WindowsMoved) }
        }
        let (pid, thread) = self.app.get();
        self.hook.set(unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), pid, thread, WINEVENT_OUTOFCONTEXT) });
    }
    /// Whether the windows are elsewhere than the last time.
    fn changed(&self) -> bool {
        extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
            let mut r = RECT::default();
            unsafe { if IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() { (*(out.0 as *mut Vec<(isize, RECT)>)).push((h.0 as _, r)) } }
            true.into()
        }
        let mut now: Vec<(isize, RECT)> = vec![];
        unsafe { let _ = EnumThreadWindows(self.app.get().1, Some(each), LPARAM(&mut now as *mut _ as isize)); }
        // The order changes when one comes to the front.
        now.sort_by_key(|w| w.0);
        let same = *self.places.borrow() == now;
        self.places.replace(now);
        !same
    }
}

/// Tells when the Windows taskbar slides in or out, as [`Event::TaskbarMoved`]. Windows moves it in about eight steps.
pub struct Slides(HWINEVENTHOOK);
impl Slides {
    /// None while Explorer isn't running. Make a new one when it is back.
    pub fn new() -> Option<Self> {
        extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
            if object != OBJID_WINDOW.0 || child != 0 { return }
            let mut name = [0; 32];
            let n = unsafe { GetClassNameW(h, &mut name) } as usize;
            if ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].iter().any(|c| c.encode_utf16().eq(name[..n].iter().copied())) { post(Event::TaskbarMoved) }
        }
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(FindWindowW(w!("Shell_TrayWnd"), None).ok()?, Some(&mut pid));
            let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), pid, thread, WINEVENT_OUTOFCONTEXT);
            (thread != 0 && !hook.is_invalid()).then_some(Self(hook))
        }
    }
}
impl Drop for Slides { fn drop(&mut self) { unsafe { let _ = UnhookWinEvent(self.0); } } }
