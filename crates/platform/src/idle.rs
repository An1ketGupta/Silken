//! Whether somebody uses the PC, where the pointer goes, and that something is typed. Never which key it was.
use crate::events::{Event, post};
use crate::window::control_window;
use std::cell::Cell;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::{Power::*, SystemInformation::GetTickCount, SystemServices::{GUID_VIDEO_POWERDOWN_TIMEOUT, GUID_VIDEO_SUBGROUP}, SystemInformation::GetLocalTime};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::{KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long nobody has touched the keyboard, the mouse or the screen, in milliseconds.
pub fn idle() -> u32 {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { if GetLastInputInfo(&mut l).as_bool() { GetTickCount().wrapping_sub(l.dwTime) } else { 0 } }
}
/// Whether some program asks Windows to keep the screens on, as for a video, a call or a presentation.
pub fn screen_needed() -> bool {
    let mut state = 0u32;
    let asked = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&raw mut state as _), size_of::<u32>() as u32) };
    asked.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}
/// Whether the lock screen is in front.
pub fn locked() -> bool {
    use windows::Win32::System::RemoteDesktop::*;
    unsafe {
        let (mut p, mut n) = (windows::core::PWSTR::null(), 0);
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).is_err() || p.is_null() { return false }
        // 0 is locked, 1 is not, and anything else is unknown.
        let locked = n as usize >= size_of::<WTSINFOEXW>() && { let i = (p.0 as *const WTSINFOEXW).read_unaligned(); i.Level == 1 && i.Data.WTSInfoExLevel1.SessionFlags == 0 };
        WTSFreeMemory(p.0 as _);
        locked
    }
}
/// After how many seconds Windows turns the screens off, with the PC as it is plugged in now. None is never.
pub fn screens_off_after() -> Option<u32> {
    unsafe {
        let mut scheme = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut scheme).ok().ok()?;
        let mut s = 0u32;
        let read = if plugged_in() { PowerReadACValueIndex(None, Some(scheme), Some(&GUID_VIDEO_SUBGROUP), Some(&GUID_VIDEO_POWERDOWN_TIMEOUT), &mut s).is_ok() } else { PowerReadDCValueIndex(None, Some(scheme), Some(&GUID_VIDEO_SUBGROUP), Some(&GUID_VIDEO_POWERDOWN_TIMEOUT), &mut s) == 0 };
        let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(scheme as _)));
        (read && s > 0).then_some(s)
    }
}
fn power() -> Option<SYSTEM_POWER_STATUS> { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut s) }.ok().map(|_| s) }
/// Also true for a PC without a battery.
pub fn plugged_in() -> bool { power().is_none_or(|s| s.ACLineStatus != 0) }
/// How many minutes the battery still lasts, if Windows knows.
pub fn battery_lasts() -> Option<u32> { power().filter(|s| s.ACLineStatus == 0 && s.BatteryLifeTime != u32::MAX).map(|s| s.BatteryLifeTime / 60) }
/// The hour and the minute on the user's clock.
pub fn hour() -> (u32, u32) { let n = unsafe { GetLocalTime() }; (n.wHour.into(), n.wMinute.into()) }

const TIMER: usize = 9200;
/// How often the pointer is looked at while it moves, in milliseconds.
const STEP: u32 = 50;
thread_local! {
    static FOLLOWED: Cell<bool> = const { Cell::new(false) };
    /// Where the pointer was, and how often it has been there in a row.
    static LAST: Cell<((i32, i32), u32)> = const { Cell::new(((0, 0), 0)) };
    /// The last time the mouse was in use, or none if it hasn't been.
    static MOUSE: Cell<Option<u32>> = const { Cell::new(None) };
}
/// Tells where the pointer is, wherever it goes, as [`Event::Pointer`].
///
/// Windows sends a message for the first movement. Then the place is looked at 20 times a second, until the pointer
/// rests. So nothing runs while it does, and a mouse that reports 1000 times a second costs no more than another.
pub struct Follow(());
impl Follow {
    pub fn new() -> Option<Self> { FOLLOWED.set(true); listen(true).then_some(Self(())) }
}
impl Drop for Follow { fn drop(&mut self) { FOLLOWED.set(false); listen(false); unsafe { let _ = KillTimer(Some(control_window()), TIMER); } } }
/// Only the mouse, and only that something came from it.
fn listen(on: bool) -> bool {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { control_window() } else { HWND::default() } };
    unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
}
/// The mouse moved.
pub(crate) fn stirred() {
    // One may still be on its way after we stopped listening.
    if !FOLLOWED.get() { return }
    listen(false);
    LAST.set((LAST.get().0, 0));
    unsafe { SetTimer(Some(control_window()), TIMER, STEP, None); }
    look();
}
/// Handles the timer, if it is ours.
pub(crate) fn ticked(id: usize) -> bool { if id == TIMER { look() } id == TIMER }
fn look() {
    let (now, (was, n)) = (crate::shell::pointer(), LAST.get());
    MOUSE.set(Some(unsafe { GetTickCount() }));
    if now != was { LAST.set((now, 0)); return post(Event::Pointer(now.0, now.1)) }
    LAST.set((was, n + 1));
    if n < 5 { return }
    unsafe { let _ = KillTimer(Some(control_window()), TIMER); }
    if FOLLOWED.get() { listen(true); }
}

/// Whether the last input, at the time `input`, can have come from the mouse, which was last in use at `mouse`.
fn by_mouse(input: u32, mouse: Option<u32>) -> bool { mouse.is_some_and(|m| m.wrapping_sub(input) as i32 >= 0) }

/// Tells that something is being typed in the app in front, as [`Event::Typing`]. It only hears that the text cursor
/// moved, so it can't know what was typed. Apps that draw a text cursor of their own may not tell.
pub struct Typing(Vec<HWINEVENTHOOK>);
impl Typing {
    pub fn new() -> Self { let mut t = Self(vec![]); t.follow(); t }
    /// Call when another app came to the front.
    pub fn follow(&mut self) {
        extern "system" fn moved(_: HWINEVENTHOOK, event: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
            thread_local!(static BEFORE: Cell<u32> = const { Cell::new(0) });
            if event == EVENT_OBJECT_LOCATIONCHANGE && object != OBJID_CARET.0 { return }
            let now = unsafe { GetTickCount() };
            // Text that an app writes by itself moves it too, but then nobody has pressed anything.
            let idle = idle();
            if now.wrapping_sub(BEFORE.get()) < 150 || idle > 300 || by_mouse(now.wrapping_sub(idle), MOUSE.get()) { return }
            BEFORE.set(now);
            post(Event::Typing);
        }
        self.stop();
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            if pid == 0 { return }
            for e in [EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_TEXTSELECTIONCHANGED] { self.0.push(SetWinEventHook(e, e, None, Some(moved), pid, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)) }
        }
    }
    fn stop(&mut self) { for h in self.0.drain(..) { unsafe { let _ = UnhookWinEvent(h); } } }
}
impl Default for Typing { fn default() -> Self { Self::new() } }
impl Drop for Typing { fn drop(&mut self) { self.stop() } }

/// Pretends that the mouse moved, for tests.
#[doc(hidden)]
pub fn stir() { unsafe { let _ = PostMessageW(Some(control_window()), WM_INPUT, WPARAM(1), LPARAM(0)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_the_state_of_the_pc() {
        assert!(idle() < 40 * 24 * 3_600_000 && hour().0 < 24 && hour().1 < 60);
        assert!(screens_off_after() != Some(0) && battery_lasts().is_none_or(|m| m < 7 * 24 * 60));
        assert!(plugged_in() || power().is_some());
        println!("locked: {}", locked());
    }
    /// What a video does is what [`crate::system::Awake`] does.
    #[test]
    fn sees_that_the_screen_is_needed() {
        let _a = crate::system::Awake::new().unwrap();
        assert!(screen_needed());
    }
    #[test]
    fn tells_the_mouse_from_the_keyboard() {
        assert!(!by_mouse(1000, None));
        assert!(by_mouse(1000, Some(1000)) && by_mouse(1000, Some(1200)));
        assert!(!by_mouse(1300, Some(1200)), "pressed after the mouse came to rest");
        assert!(by_mouse(u32::MAX - 5, Some(10)) && !by_mouse(10, Some(u32::MAX - 5)), "Windows starts counting again after 49 days");
    }
    #[test]
    fn follows_the_pointer_only_while_it_moves() {
        let Some(s) = crate::window::start().unwrap() else { println!("skipped: another copy is running"); return };
        let seen = |ms: u32| { let mut n = 0; crate::window::timer(s.id(), 99, ms); crate::run(|e| { if matches!(e, Event::Pointer(..)) { n += 1 } !matches!(e, Event::Timer(99)) }); n };
        LAST.set(((i32::MIN, 0), 0));
        stir();
        assert_eq!(seen(100), 0, "nobody follows it");
        let f = Follow::new().unwrap();
        stir();
        assert!(seen(600) >= 1);
        drop(f);
        stir();
        LAST.set(((i32::MIN, 0), 0));
        assert_eq!(seen(200), 0);
        drop(Typing::new());
    }
}
