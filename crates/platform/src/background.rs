//! Apps that stay open behind an icon beside the clock, and quitting them.
//!
//! Windows has no list of these icons for other programs. It does remember which programs ever had one, for its own
//! page in Settings, and `Shell_NotifyIconGetRect` tells whether one is there now. We only read the first.
use crate::events::{Event, post};
use crate::{apps, text, wide};
use shell_core::apps::{App, Background};
use std::collections::HashMap;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::System::{Com::CoTaskMemFree, Registry::*, RemoteDesktop::*, RestartManager::*, Threading::*};
use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};
use windows::core::*;

const REMEMBERED: PCWSTR = w!(r"Control Panel\NotifyIconSettings");
/// How long an app may take to quit before we say that it didn't.
const PATIENCE: Duration = Duration::from_secs(6);

/// An icon that a program had at some time. Its own number for it, or a GUID.
struct Seen { exe: String, icon: Name }
enum Name { Number(u32), Guid(GUID) }

fn remembered() -> Vec<Seen> {
    let mut out = vec![];
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, REMEMBERED, None, KEY_READ, &mut key) != ERROR_SUCCESS { return out }
        for i in 0.. {
            let (mut name, mut n) = ([0u16; 256], 256);
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS { break }
            let name = PCWSTR(name.as_ptr());
            let string = |what| {
                let (mut b, mut size) = ([0u16; 1024], 2048u32);
                (RegGetValueW(key, name, what, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut size)) == ERROR_SUCCESS).then(|| text(&b)).filter(|s| !s.is_empty())
            };
            let number = || {
                let (mut v, mut size) = (0u32, 4u32);
                (RegGetValueW(key, name, w!("UID"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut size)) == ERROR_SUCCESS).then_some(v)
            };
            let Some(exe) = string(w!("ExecutablePath")).and_then(|p| whole(&p)) else { continue };
            let Some(icon) = string(w!("IconGuid")).and_then(|g| guid(&g)).map(Name::Guid).or_else(|| number().map(Name::Number)) else { continue };
            out.push(Seen { exe, icon });
        }
        let _ = RegCloseKey(key);
    }
    out
}
fn guid(s: &str) -> Option<GUID> { unsafe { windows::Win32::System::Com::CLSIDFromString(PCWSTR(wide(s).as_ptr())) }.ok() }
/// Paths may start with the GUID of a folder, such as Program Files. In lower case.
fn whole(path: &str) -> Option<String> {
    let Some(end) = path.starts_with('{').then(|| path.find('}')).flatten() else { return Some(path.to_lowercase()) };
    let folder = unsafe {
        let p = SHGetKnownFolderPath(&guid(&path[..=end])?, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s?
    };
    Some(format!("{folder}{}", &path[end + 1..]).to_lowercase())
}

/// A window that may own an icon. Many of them are never seen, and some are only for messages.
struct Owner { win: HWND, pid: u32, messages: bool }

/// The windows of each program, by its path in lower case.
fn owners() -> HashMap<String, Vec<Owner>> {
    let (mut out, mut paths) = (HashMap::<String, Vec<Owner>>::new(), HashMap::<u32, String>::new());
    let hidden = std::iter::successors(message_window(None), |h| message_window(Some(*h))).map(|h| (h, true));
    for (win, messages) in apps::windows().into_iter().map(|h| (h, false)).chain(hidden) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(win, Some(&mut pid)); }
        let path = paths.entry(pid).or_insert_with(|| apps::program(pid).0.unwrap_or_default().to_lowercase());
        if !path.is_empty() { out.entry(path.clone()).or_default().push(Owner { win, pid, messages }) }
    }
    out
}
fn message_window(after: Option<HWND>) -> Option<HWND> { unsafe { FindWindowExW(Some(HWND_MESSAGE), after, None, None) }.ok().filter(|h| !h.is_invalid()) }

/// Whether the icon is beside the clock now, or behind the arrow there.
fn there(win: HWND, name: &Name) -> bool {
    let mut id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, ..Default::default() };
    match name { Name::Number(n) => (id.hWnd, id.uID) = (win, *n), Name::Guid(g) => id.guidItem = *g }
    // For icons that a program has but Windows doesn't show, it succeeds with S_FALSE and an empty place.
    unsafe { Shell_NotifyIconGetRect(&id) }.is_ok_and(|r| r.right > r.left && r.bottom > r.top)
}

/// Each program with an icon, and the processes it belongs to.
fn found() -> Vec<(String, Vec<u32>)> {
    let (owners, mut out) = (owners(), Vec::<(String, Vec<u32>)>::new());
    for s in remembered() {
        let Some(all) = owners.get(&s.exe) else { continue };
        let mut pids: Vec<u32> = match s.icon {
            Name::Number(_) => all.iter().filter(|o| there(o.win, &s.icon)).map(|o| o.pid).collect(),
            // It doesn't say whose it is, so any process that can be asked to quit counts.
            Name::Guid(_) if there(HWND::default(), &s.icon) => all.iter().filter(|o| !o.messages).map(|o| o.pid).collect(),
            Name::Guid(_) => vec![],
        };
        pids.sort();
        pids.dedup();
        if pids.is_empty() { continue }
        match out.iter_mut().find(|o| o.0 == s.exe) { Some(o) => { o.1.extend(pids); o.1.sort(); o.1.dedup() } None => out.push((s.exe, pids)) }
    }
    out
}

/// The apps with an icon beside the clock, by name. Not Explorer, whose icons are those of Windows, and not us.
pub(crate) fn list() -> Vec<Background> {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase() + "\\";
    let mut all: Vec<Background> = found().into_iter().filter(|(exe, pids)| *exe != format!("{windows}explorer.exe") && !pids.contains(&std::process::id())).filter_map(|(exe, pids)| {
        // Its icon belongs to a helper, which can't open the app.
        let known = exe.ends_with("\\securityhealthsystray.exe").then(|| apps::by_id("Microsoft.SecHealthUI_8wekyb3d8bbwe!SecHealthUI")).flatten();
        Some(Background { app: known.or_else(|| pids.iter().find_map(|p| apps::of_process(*p)))?, quits: !exe.starts_with(&windows) })
    }).collect();
    all.sort_by_key(|b| b.app.name.to_lowercase());
    all
}

/// Asks an app to quit, as an installer would before replacing it. With `force`, it is ended without asking.
/// Answers with [`Event::Quitted`], on a thread of its own, as it can take seconds.
pub fn quit(app: App, force: bool) {
    let _ = std::thread::Builder::new().name("quit".into()).spawn(move || {
        let gone = app.exe.as_deref().is_some_and(|exe| if force { end(&every(exe)) } else { ask(&mains(exe), PATIENCE) });
        post(Event::Quitted { app, gone });
    });
}
/// The processes that own the app's icon.
fn mains(exe: &str) -> Vec<u32> { found().into_iter().find(|f| f.0.eq_ignore_ascii_case(exe)).map_or(vec![], |f| f.1) }

/// A process, kept open so that its number can't come to mean another one.
struct Process(HANDLE);
impl Process {
    fn open(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> Option<Self> { unsafe { OpenProcess(rights | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Self) }
    fn ended(&self, within: Duration) -> bool { unsafe { WaitForSingleObject(self.0, within.as_millis() as u32) == WAIT_OBJECT_0 } }
    fn began(&self) -> Option<FILETIME> {
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        unsafe { GetProcessTimes(self.0, a, b, c, d) }.ok().map(|_| t[0])
    }
}
impl Drop for Process { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

/// Whether all have ended within the time.
fn all_ended(all: &[Process], within: Duration) -> bool {
    let until = std::time::Instant::now() + within;
    all.iter().all(|p| p.ended(until.saturating_duration_since(std::time::Instant::now())))
}

/// Asks these processes to quit, and tells whether they did. An ordinary close message often only hides such an app, so
/// this goes through the Restart Manager, which says that the app should end.
fn ask(pids: &[u32], patience: Duration) -> bool {
    let all: Vec<(u32, Process)> = pids.iter().filter_map(|p| Some((*p, Process::open(*p, PROCESS_ACCESS_RIGHTS(0))?))).collect();
    if all.is_empty() || all.len() < pids.len() { return false }
    let whom: Vec<RM_UNIQUE_PROCESS> = all.iter().filter_map(|(pid, p)| Some(RM_UNIQUE_PROCESS { dwProcessId: *pid, ProcessStartTime: p.began()? })).collect();
    let (mut session, mut key) = (0u32, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
    unsafe {
        if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())) != ERROR_SUCCESS { return false }
        if RmRegisterResources(session, None, Some(&whom), None) != ERROR_SUCCESS { let _ = RmEndSession(session); return false }
        // For an app that stays, this takes 30 seconds and can't be cut short. It asks once and then only waits, so it
        // may do that by itself. Without a flag, it never ends an app that doesn't want to.
        std::thread::spawn(move || { let _ = RmShutdown(session, 0, None); let _ = RmEndSession(session); });
    }
    all_ended(&all.into_iter().map(|a| a.1).collect::<Vec<_>>(), patience)
}

/// Every process of the user that runs this program.
fn every(exe: &str) -> Vec<u32> {
    let mut out = vec![];
    unsafe {
        let (mut mine, mut all, mut n) = (0, std::ptr::null_mut(), 0);
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut mine).is_err() || WTSEnumerateProcessesW(None, 0, 1, &mut all, &mut n).is_err() { return out }
        for p in std::slice::from_raw_parts(all, n as usize) {
            if p.SessionId == mine && p.ProcessId != GetCurrentProcessId() && apps::program(p.ProcessId).0.is_some_and(|e| e.eq_ignore_ascii_case(exe)) { out.push(p.ProcessId) }
        }
        WTSFreeMemory(all as _);
    }
    out
}
/// Ends these processes at once. Whatever wasn't saved is lost.
fn end(pids: &[u32]) -> bool {
    let all: Vec<Process> = pids.iter().filter_map(|p| Process::open(*p, PROCESS_TERMINATE)).collect();
    // One may already have ended with another.
    for p in &all { unsafe { let _ = TerminateProcess(p.0, 1); } }
    !all.is_empty() && all.len() == pids.len() && all_ended(&all, Duration::from_secs(3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::time::Instant;

    static MANNERS: AtomicU8 = AtomicU8::new(0);
    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match (m, MANNERS.load(Ordering::Relaxed)) {
            // Like most apps with an icon: closing only hides the window.
            (WM_CLOSE, _) => { unsafe { let _ = ShowWindow(h, SW_HIDE); } LRESULT(0) }
            (WM_QUERYENDSESSION, b's') => LRESULT(0),
            (WM_ENDSESSION, b'p') if w.0 != 0 => { unsafe { PostQuitMessage(0) } LRESULT(0) }
            _ => unsafe { DefWindowProcW(h, m, w, l) },
        }
    }
    /// Not a test, but the program that the ones below start and quit. Its window is never shown.
    #[test]
    #[ignore = "started by other tests"]
    fn stand_in() {
        let Some(how) = std::env::var("SHELL_STAND_IN").ok().and_then(|s| s.bytes().next()) else { return };
        MANNERS.store(how, Ordering::Relaxed);
        unsafe {
            let c = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("StandIn"), ..Default::default() };
            RegisterClassW(&c);
            CreateWindowExW(Default::default(), w!("StandIn"), w!("Stand-in"), WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, None, None, None, None).unwrap();
            // Never outlives a test that fails.
            SetTimer(None, 0, 60_000, None);
            let mut m = MSG::default();
            if how == b'f' { std::thread::sleep(Duration::from_secs(60)) }
            while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_TIMER && m.hwnd.is_invalid() { return } DispatchMessageW(&m); }
        }
    }
    fn start(how: &str) -> Child {
        let c = Command::new(std::env::current_exe().unwrap()).args(["--exact", "background::tests::stand_in", "--ignored"]).env("SHELL_STAND_IN", how).stdout(std::process::Stdio::null()).spawn().unwrap();
        let has_window = || apps::windows().into_iter().any(|h| { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p == c.id() && apps::class(h) == "StandIn" });
        let began = Instant::now();
        while !has_window() { assert!(began.elapsed() < Duration::from_secs(20), "the stand-in didn't start"); std::thread::sleep(Duration::from_millis(20)) }
        c
    }

    #[test]
    fn asks_first_and_ends_only_when_told() {
        // Side by side, as the ones that stay take their time.
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut c = start("polite");
                assert!(ask(&[c.id()], Duration::from_secs(10)), "it should have quit");
                assert!(c.wait().unwrap().success(), "it should have quit by itself");
            });
            for how in ["hides", "says no", "frozen"] {
                s.spawn(move || {
                    let (mut c, t) = (start(how), Instant::now());
                    assert!(!ask(&[c.id()], Duration::from_secs(2)), "{how}: said it quit");
                    assert!(t.elapsed() < Duration::from_secs(15), "{how}: the answer took too long");
                    assert!(c.try_wait().unwrap().is_none(), "{how}: was ended without asking");
                    assert!(end(&[c.id()]), "{how}: couldn't be ended");
                    c.wait().unwrap();
                });
            }
        });
    }
    #[test]
    fn folders_in_paths() {
        let windows = std::env::var("SystemRoot").unwrap().to_lowercase();
        assert_eq!(whole("{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\Notepad.exe"), Some(format!("{windows}\\notepad.exe")));
        assert_eq!(whole("C:\\Tools\\A.exe").as_deref(), Some("c:\\tools\\a.exe"));
        assert_eq!(whole("{no guid}\\a.exe"), None);
    }
    /// Counts what is beside the clock, without names: cargo test -p platform live_background -- --ignored --nocapture
    #[test]
    #[ignore = "depends on the PC"]
    fn live_background() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        for _ in 0..3 {
            let t = Instant::now();
            let all = list();
            println!("{} apps, {} can be quit, {:?}", all.len(), all.iter().filter(|b| b.quits).count(), t.elapsed());
        }
        if std::env::var("SHELL_NAMES").is_ok() { for b in list() { println!("{} {} {:?}", b.app.name, b.quits, b.app.exe.as_deref().map(mains)) } }
    }
}
