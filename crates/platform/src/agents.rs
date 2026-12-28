//! What the hooks of Claude Code and Codex tell us. They start our program for each, which passes it on to the running copy
//! through a pipe that only this user can open. For a request it then waits for the answer.
use crate::{apps, events::{Event, post}, window::ours};
use shell_core::agents::{Agent, Said, What, answer, folder, line, noted, read, transcript};
use shell_core::whose::{self, Program, Programs, Shown, Typed};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}};
use windows::Win32::Foundation::*;
use windows::Win32::Security::{Authorization::*, EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::{Console::{AttachConsole, FreeConsole, GetConsoleWindow}, Diagnostics::ToolHelp::*, IO::*, Pipes::*, Threading::*};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, HSTRING, PWSTR, Result};

/// What a hook says is short, as the contents of files are left out.
const MOST: usize = 64 * 1024;
/// What Claude Code gives to a hook can hold whole files.
const INPUT: u64 = 32 << 20;
const AT_ONCE: u32 = 32;
const PATIENCE: u32 = 2000;

fn own(h: HANDLE) -> OwnedHandle { unsafe { OwnedHandle::from_raw_handle(h.0) } }
fn raw(h: &OwnedHandle) -> HANDLE { HANDLE(h.as_raw_handle()) }
fn event() -> Result<OwnedHandle> { unsafe { CreateEventW(None, true, false, None) }.map(own) }
fn pipe() -> HSTRING {
    let mut session = 0;
    unsafe { let _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(GetCurrentProcessId(), &mut session); }
    HSTRING::from(format!(r"\\.\pipe\{}.{session}", ours("ShellLayer.Agents")))
}

/// The user this program runs as.
struct User(Vec<u64>);
impl User {
    fn new() -> Result<Self> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
            let t = own(t);
            let (mut b, mut n) = (vec![0u64; 32], 0);
            GetTokenInformation(raw(&t), TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b[..]) as u32, &mut n)?;
            Ok(Self(b))
        }
    }
    fn sid(&self) -> PSID { unsafe { (*(self.0.as_ptr() as *const TOKEN_USER)).User.Sid } }
    fn text(&self) -> Result<String> {
        unsafe {
            let mut p = PWSTR::null();
            ConvertSidToStringSidW(self.sid(), &mut p)?;
            let s = p.to_string().unwrap_or_default();
            let _ = LocalFree(Some(HLOCAL(p.0 as _)));
            Ok(s)
        }
    }
    /// Whether this user made the pipe. Nobody can make one in someone else's name.
    fn owns(&self, pipe: HANDLE) -> bool {
        unsafe {
            let (mut owner, mut all) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
            if GetSecurityInfo(pipe, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, Some(&mut all)).is_err() { return false }
            let same = !owner.is_invalid() && EqualSid(owner, self.sid()).is_ok();
            let _ = LocalFree(Some(HLOCAL(all.0)));
            same
        }
    }
}

/// The number by which Windows knows this user.
pub(crate) fn user() -> Result<String> { User::new()?.text() }

/// Only this user may use the pipe, and it belongs to them.
struct Rules(PSECURITY_DESCRIPTOR);
unsafe impl Send for Rules {}
impl Rules {
    fn new() -> Result<Self> {
        let s = User::new()?.text()?;
        let mut d = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("O:{s}D:P(A;;GA;;;{s})")), SDDL_REVISION_1, &mut d, None)?; }
        Ok(Self(d))
    }
}
impl Drop for Rules { fn drop(&mut self) { unsafe { let _ = LocalFree(Some(HLOCAL(self.0.0))); } } }

fn instance(name: &HSTRING, rules: &Rules, first: bool) -> Result<OwnedHandle> {
    let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: rules.0.0, bInheritHandle: false.into() };
    let mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { Default::default() };
    let h = unsafe { CreateNamedPipeW(name, mode, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, AT_ONCE, 4096, MOST as u32, 0, Some(&a)) };
    if h.is_invalid() { Err(Error::from_thread()) } else { Ok(own(h)) }
}

enum Ended { Done(u32), Failed, Stopped, Late }
/// Waits for what `start` began, unless one of `stop` comes first. Nothing is left running on the pipe afterwards.
fn finish(pipe: &OwnedHandle, stop: &[&OwnedHandle], ms: u32, start: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Ended {
    let Ok(e) = event() else { return Ended::Failed };
    let mut o = OVERLAPPED { hEvent: raw(&e), ..Default::default() };
    let mut n = 0;
    unsafe {
        if let Err(x) = start(&mut o) {
            if x.code() == ERROR_PIPE_CONNECTED.to_hresult() { return Ended::Done(0) }
            if x.code() != ERROR_IO_PENDING.to_hresult() { return Ended::Failed }
        }
        let all: Vec<HANDLE> = std::iter::once(raw(&e)).chain(stop.iter().map(|h| raw(h))).collect();
        let w = WaitForMultipleObjects(&all, false, ms);
        if w == WAIT_OBJECT_0 { return if GetOverlappedResult(raw(pipe), &o, &mut n, false).is_ok() { Ended::Done(n) } else { Ended::Failed } }
        let _ = CancelIoEx(raw(pipe), Some(&o));
        let _ = GetOverlappedResult(raw(pipe), &o, &mut n, true);
        if w == WAIT_TIMEOUT { Ended::Late } else { Ended::Stopped }
    }
}
/// Fills the buffer.
fn receive(pipe: &OwnedHandle, stop: &OwnedHandle, b: &mut [u8]) -> bool {
    let mut at = 0;
    while at < b.len() { match finish(pipe, &[stop], PATIENCE, |o| unsafe { ReadFile(raw(pipe), Some(&mut b[at..]), None, Some(o)) }) { Ended::Done(n) if n > 0 => at += n as usize, _ => return false } }
    true
}

struct Reply { ready: OwnedHandle, allow: Mutex<Option<bool>> }
type Open = Arc<Mutex<HashMap<u64, Arc<Reply>>>>;
type Tell = Arc<dyn Fn(Event) + Send + Sync>;

fn serve(pipe: OwnedHandle, id: u64, open: &Open, stop: &OwnedHandle, tell: &Tell) {
    let mut n = [0; 4];
    if !receive(&pipe, stop, &mut n) { return }
    let n = u32::from_le_bytes(n) as usize;
    if n == 0 || n > MOST { return }
    let mut b = vec![0; n];
    if !receive(&pipe, stop, &mut b) { return }
    let Some(said) = Said::unpack(&b) else { return };
    if !matches!(said.what, What::Ask(_)) { return tell(Event::Agent(id, said)) }
    let Ok(ready) = event() else { return };
    let r = Arc::new(Reply { ready, allow: Mutex::new(None) });
    open.lock().unwrap().insert(id, r.clone());
    tell(Event::Agent(id, said));
    // They send nothing more, so this ends when they go away.
    let mut more = [0; 1];
    let end = finish(&pipe, &[&r.ready, stop], INFINITE, |o| unsafe { ReadFile(raw(&pipe), Some(&mut more), None, Some(o)) });
    open.lock().unwrap().remove(&id);
    let allow = *r.allow.lock().unwrap();
    match (end, allow) {
        (Ended::Stopped, Some(yes)) => {
            let b = [yes as u8];
            let _ = finish(&pipe, &[stop], PATIENCE, |o| unsafe { WriteFile(raw(&pipe), Some(&b), None, Some(o)) });
            // Closing at once would throw away what they haven't read yet. They close it when they have.
            let _ = finish(&pipe, &[stop], PATIENCE, |o| unsafe { ReadFile(raw(&pipe), Some(&mut more), None, Some(o)) });
        }
        (Ended::Stopped, None) => {}
        _ => tell(Event::AgentGone(id)),
    }
}

/// Hears Claude Code for as long as someone holds it. Whoever still waits when it goes gets no answer, so Claude Code asks in its own window.
pub struct Agents { open: Open, stop: Arc<OwnedHandle>, thread: Option<std::thread::JoinHandle<()>> }

impl Agents {
    pub fn listen() -> Result<Self> { Self::on(&pipe(), Arc::new(post)) }
    fn on(name: &HSTRING, tell: Tell) -> Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (open, stop, rules) = (Open::default(), Arc::new(event()?), Rules::new()?);
        // Fails if someone else has the name already.
        let mut next = Some(instance(name, &rules, true)?);
        let (o, s, name) = (open.clone(), stop.clone(), name.clone());
        let thread = std::thread::Builder::new().name("agents".into()).spawn(move || loop {
            let Some(p) = next.take().or_else(|| instance(&name, &rules, false).ok()) else {
                // All are in use.
                if unsafe { WaitForSingleObject(raw(&s), 1000) } == WAIT_TIMEOUT { continue } else { return }
            };
            match finish(&p, &[&s], INFINITE, |o| unsafe { ConnectNamedPipe(raw(&p), Some(o)) }) {
                Ended::Done(_) => {}
                Ended::Stopped => return,
                _ => { if unsafe { WaitForSingleObject(raw(&s), 50) } != WAIT_TIMEOUT { return } continue }
            }
            next = instance(&name, &rules, false).ok();
            let (o, s, tell, id) = (o.clone(), s.clone(), tell.clone(), NEXT.fetch_add(1, Ordering::Relaxed));
            let _ = std::thread::Builder::new().name("agent".into()).spawn(move || serve(p, id, &o, &s, &tell));
        }).map_err(|_| Error::from_thread())?;
        Ok(Self { open, stop, thread: Some(thread) })
    }
    fn end(&self, id: u64, allow: Option<bool>) -> bool {
        let Some(r) = self.open.lock().unwrap().remove(&id) else { return false };
        *r.allow.lock().unwrap() = allow;
        unsafe { SetEvent(raw(&r.ready)) }.is_ok()
    }
    /// The user's answer. False if nobody waits for it any more.
    pub fn answer(&self, id: u64, allow: bool) -> bool { self.end(id, Some(allow)) }
    /// Ends all others without an answer.
    pub fn keep(&self, ids: &[u64]) {
        let others: Vec<u64> = self.open.lock().unwrap().keys().filter(|k| !ids.contains(k)).copied().collect();
        for id in others { self.end(id, None); }
    }
}
impl Drop for Agents {
    fn drop(&mut self) { unsafe { let _ = SetEvent(raw(&self.stop)); } if let Some(t) = self.thread.take() { let _ = t.join(); } }
}

/// Passes it on to the copy that listens, and returns the answer to a request. None if there is none, for any reason.
fn tell(name: &HSTRING, said: &Said) -> Option<bool> {
    let b = said.pack();
    if b.is_empty() || b.len() > MOST { return None }
    let open = || unsafe { CreateFileW(name, (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None) };
    // It is busy for a moment after each hook.
    let h = (0..5).find_map(|_| match open() {
        Ok(h) => Some(Some(own(h))),
        Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => { unsafe { let _ = WaitNamedPipeW(name, 200); } None }
        Err(_) => Some(None),
    })??;
    if !User::new().ok()?.owns(raw(&h)) { return None }
    let mut f = std::fs::File::from(h);
    f.write_all(&[&(b.len() as u32).to_le_bytes()[..], &b].concat()).ok()?;
    if !matches!(said.what, What::Ask(_)) {
        // Until they have read it.
        let _ = f.read(&mut [0; 1]);
        return None;
    }
    let mut yes = [0; 1];
    f.read_exact(&mut yes).ok()?;
    match yes[0] { 1 => Some(true), 0 => Some(false), _ => None }
}

/// What our program does as a hook. Whatever goes wrong, it says nothing, and the agent goes on as if we weren't there.
pub fn hook(agent: Agent) {
    let mut text = String::new();
    if std::io::stdin().lock().take(INPUT).read_to_string(&mut text).is_err() { return }
    let Some(mut said) = read(agent, &text) else { return };
    // Codex notes in its session how much of the plan is used.
    if agent == Agent::Codex && said.what == What::Done && let Some(l) = transcript(&text).and_then(|f| end_of(&f)).and_then(|t| noted(&t, crate::system::now() as i64)) {
        tell(&pipe(), &Said { agent, session: String::new(), project: String::new(), window: 0, sure: false, what: What::Used(l) });
    }
    let folders = whose::folders(&folder(&text).unwrap_or_default());
    drop(text);
    let all = programs();
    let above = whose::above(&all, std::process::id(), began);
    if !matches!(said.what, What::Did(_) | What::Ended) {
        let typed = Typed((said.what == What::Began).then(|| apps::main_window(apps::foreground())));
        (said.window, said.sure) = window(agent, &all, &above, &folders, typed);
    }
    // Codex has PowerShell between itself and us, which may stay a little longer.
    for p in above.iter().take(if agent == Agent::Codex { 2 } else { 1 }).filter(|_| matches!(said.what, What::Ask(_))) {
        // Nobody is left to hear the answer.
        if let Ok(p) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, *p) }.map(own) { std::thread::spawn(move || { unsafe { WaitForSingleObject(raw(&p), INFINITE); } std::process::exit(0) }); }
    }
    if let Some(allow) = tell(&pipe(), &said) { let _ = std::io::stdout().write_all(answer(allow).as_bytes()); }
}

/// The end of a file, which may be long.
fn end_of(path: &str) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let long = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(long.saturating_sub(512 << 10))).ok()?;
    let mut b = vec![];
    f.take(512 << 10).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// What our program does as Claude Code's status line: passes on how much of the plan is used, and says it there, too.
pub fn status_line() {
    let mut text = String::new();
    if std::io::stdin().lock().take(INPUT).read_to_string(&mut text).is_err() { return }
    let (said, shown) = line(&text);
    let _ = std::io::stdout().write_all(shown.as_bytes());
    if let Some(s) = said { tell(&pipe(), &s); }
}

fn programs() -> Programs {
    let mut all = Programs::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(own) else { return all };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(raw(&s), &mut e).is_ok();
        while more { all.insert(e.th32ProcessID, Program { parent: e.th32ParentProcessID, exe: crate::text(&e.szExeFile).to_lowercase() }); more = Process32NextW(raw(&s), &mut e).is_ok() }
    }
    all
}
/// When a program was started, if Windows tells us.
fn began(id: u32) -> Option<u64> {
    let mut t = [FILETIME::default(); 4];
    let [made, ended, kernel, user] = &mut t;
    unsafe { let p = own(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?); GetProcessTimes(raw(&p), made, ended, kernel, user).ok()?; }
    Some((made.dwHighDateTime as u64) << 32 | made.dwLowDateTime as u64)
}

/// The windows that are shown, from the front to the back.
fn shown() -> Vec<Shown> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let all = unsafe { &mut *(l.0 as *mut Vec<Shown>) };
        let mut program = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut program)); }
        if apps::main_window(h.0 as _) == h.0 as isize && unsafe { IsWindowVisible(h).as_bool() } { let title = apps::title(h.0 as _); if !title.is_empty() { all.push(Shown { program, window: h.0 as _, title }) } }
        true.into()
    }
    let mut all: Vec<Shown> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&raw mut all as _)); }
    all
}
/// Windows Terminal isn't above a program that it only took over. The console it gave that program belongs to its window.
/// The nearest may have one that nobody sees.
fn console(above: &[u32]) -> Option<isize> {
    above.iter().take(6).find_map(|p| unsafe {
        AttachConsole(*p).ok()?;
        let h = GetAncestor(GetConsoleWindow(), GA_ROOTOWNER);
        let _ = FreeConsole();
        IsWindowVisible(h).as_bool().then_some(h.0 as isize)
    })
}
/// The window that an agent works in, or 0, and whether that is certain.
fn window(agent: Agent, all: &Programs, above: &[u32], folders: &[String], typed: Typed) -> (isize, bool) {
    let mut shown = shown();
    if let Some(w) = whose::own(above, &shown, folders, typed) { return w }
    if let Some(w) = console(above) { return (w, true) }
    if agent != Agent::Codex { return (0, false) }
    // Codex may work in the background, started by nobody who is still there. Then another Codex shows it, in a terminal or an editor.
    let mut lines = vec![];
    for id in all.iter().filter(|(id, p)| p.exe == "codex.exe" && !above.contains(id)).map(|(id, _)| *id) {
        let line: Vec<u32> = std::iter::once(id).chain(whose::above(all, id, began)).collect();
        if !line.iter().any(|p| shown.iter().any(|s| s.program == *p)) && let Some(w) = console(&line) { shown.push(Shown { program: id, window: w, title: apps::title(w as _) }) }
        lines.push(line);
    }
    whose::others(&lines, &shown, folders, typed).unwrap_or((0, false))
}
/// Whether the window is still there.
pub fn there(window: isize) -> bool { window != 0 && unsafe { IsWindow(Some(HWND(window as _))).as_bool() } }

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::agents::Ask;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    fn said(what: What) -> Said { Said { agent: Agent::Claude, session: "s".into(), project: "p".into(), window: 0, sure: false, what } }
    fn ask() -> What { What::Ask(Ask { title: "Run a command?".into(), text: "ls".into(), yes_or_no: true, whole: true, did: String::new() }) }
    fn start(name: &str) -> (HSTRING, Agents, Receiver<Event>) {
        let (name, (tx, rx)) = (HSTRING::from(format!(r"\\.\pipe\ShellLayer.Test.{name}.{}", std::process::id())), channel());
        let tx = Mutex::new(tx);
        let a = Agents::on(&name, Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); })).unwrap();
        (name, a, rx)
    }
    fn next(rx: &Receiver<Event>) -> Event { rx.recv_timeout(Duration::from_secs(5)).expect("an event") }
    fn asks(name: &HSTRING) -> std::thread::JoinHandle<Option<bool>> { let n = name.clone(); std::thread::spawn(move || tell(&n, &said(ask()))) }
    fn id(e: Event) -> u64 { match e { Event::Agent(id, s) if s.what == ask() => id, _ => panic!("no request") } }

    #[test]
    fn each_answer_goes_to_the_one_who_asked() {
        let (name, a, rx) = start("answers");
        let one = asks(&name); let first = id(next(&rx));
        let two = asks(&name); let second = id(next(&rx));
        assert!(a.answer(second, false) && !a.answer(second, true) && a.answer(first, true));
        assert_eq!((one.join().unwrap(), two.join().unwrap()), (Some(true), Some(false)));
    }
    #[test]
    fn without_a_click_there_is_no_answer() {
        assert_eq!(tell(&HSTRING::from(r"\\.\pipe\ShellLayer.Test.nobody"), &said(ask())), None);
        let (name, a, rx) = start("silence");
        let one = asks(&name); let first = id(next(&rx));
        let two = asks(&name); let second = id(next(&rx));
        a.keep(&[second]);
        assert_eq!(one.join().unwrap(), None);
        assert!(!a.answer(first, true));
        drop(a);
        assert_eq!(two.join().unwrap(), None);
    }
    #[test]
    fn hears_what_needs_no_answer_and_who_leaves() {
        let (name, a, rx) = start("news");
        for _ in 0..20 { assert_eq!(tell(&name, &said(What::Done)), None); assert!(matches!(next(&rx), Event::Agent(_, s) if s.what == What::Done)); }
        // One that goes away while it waits, as when Claude Code stops.
        let b = said(ask()).pack();
        let mut f = std::fs::OpenOptions::new().read(true).write(true).open(name.to_string()).unwrap();
        f.write_all(&[&(b.len() as u32).to_le_bytes()[..], &b].concat()).unwrap();
        let first = id(next(&rx));
        drop(f);
        assert!(matches!(next(&rx), Event::AgentGone(x) if x == first));
        // Rubbish is ignored, and doesn't keep others out.
        for bad in [&[255u8; 9][..], &[2, 0, 0, 0, b'{', b'}'], &[]] { std::fs::OpenOptions::new().read(true).write(true).open(name.to_string()).unwrap().write_all(bad).unwrap(); std::thread::sleep(Duration::from_millis(30)) }
        let one = asks(&name);
        assert!(a.answer(id(next(&rx)), true));
        assert_eq!(one.join().unwrap(), Some(true));
    }
    #[test]
    fn nobody_else_can_take_the_name_or_open_it() {
        let (name, _a, _rx) = start("name");
        assert!(Agents::on(&name, Arc::new(|_| {})).is_err());
        let f = std::fs::OpenOptions::new().read(true).write(true).open(name.to_string()).unwrap();
        assert!(User::new().unwrap().owns(HANDLE(f.as_raw_handle())));
        unsafe {
            let mut d = PSECURITY_DESCRIPTOR::default();
            GetSecurityInfo(HANDLE(f.as_raw_handle()), SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION | windows::Win32::Security::DACL_SECURITY_INFORMATION, None, None, None, None, Some(&mut d)).ok().unwrap();
            // Windows writes some users as two letters, such as LA for the built-in administrator, so both sides go through it.
            let text = |d, what| { let mut s = PWSTR::null(); ConvertSecurityDescriptorToStringSecurityDescriptorW(d, SDDL_REVISION_1, what, &mut s, None).unwrap(); s.to_string().unwrap() };
            let s = text(d, OWNER_SECURITY_INFORMATION | windows::Win32::Security::DACL_SECURITY_INFORMATION);
            let me = text(Rules::new().unwrap().0, OWNER_SECURITY_INFORMATION).replacen("O:", "", 1);
            assert!(s.starts_with(&format!("O:{me}D:P(")) && s.matches("(A;").count() == 1 && s.ends_with(&format!(";;;{me})")), "{s}");
        }
    }
    /// Listens like the app does for 100 seconds, says what comes in, and denies every request. For trying a real Claude Code.
    #[test]
    #[ignore = "waits for a Claude Code that someone starts by hand"]
    fn live_denies() {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let a = Agents::on(&pipe(), Arc::new(move |e| { let _ = tx.lock().unwrap().send(e); })).unwrap();
        println!("listening");
        let end = std::time::Instant::now() + Duration::from_secs(100);
        while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) {
            println!("{e:?}, window known: {}", matches!(&e, Event::Agent(_, s) if s.window != 0));
            match e { Event::Agent(id, s) if matches!(s.what, What::Ask(_)) => { a.answer(id, false); } Event::Agent(_, s) if s.what == What::Ended => return, _ => {} }
        }
    }
    #[test]
    fn knows_who_started_it() {
        let me = std::process::id();
        let above = whose::above(&programs(), me, began);
        assert!(!above.is_empty() && !above.contains(&me));
        assert!(began(me).unwrap() >= began(above[0]).unwrap() && began(0).is_none());
    }
    /// Where a Codex that works in the background would be found for the folders in `$env:SHELL_FOLDERS`, with ; between them.
    #[test]
    #[ignore = "looks at the windows that are open"]
    fn live_windows() {
        let all = programs();
        for f in std::env::var("SHELL_FOLDERS").unwrap_or_default().split(';') {
            let began = std::time::Instant::now();
            let (w, sure) = window(Agent::Codex, &all, &[], &whose::folders(f), Typed(None));
            println!("window {w}, sure: {sure}, in {} ms", began.elapsed().as_millis());
        }
    }
}
