//! Starting with Windows. Windows itself holds the answer, so we never keep our own copy.
//!
//! The `Run` key says whether we start, as that is what the user sees and can turn off in Windows. But Windows goes through
//! it only 15 to 30 seconds after signing in, and until then its own taskbar is there. So a task starts us at once.
//! It asks the key first, and whichever copy comes second leaves again.
//!
//! A package has neither. It brings an entry of its own, which Windows removes with it.
use crate::{agents::user, package, wide};
use shell_core::product;
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::{Com::*, Registry::*, TaskScheduler::*, Variant::VARIANT};
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    On,
    Off,
    /// Turned off in Windows Settings or Task Manager. Only the user can turn it back on there.
    Blocked,
}

/// The package's own entry. Must match tools\package\AppxManifest.xml.
const ENTRY: PCWSTR = w!("ShellLayerStartup");
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where Windows notes what the user turned off in Settings or Task Manager. An odd first byte means off.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
/// Used with `--data`, so tests never change what starts on this PC.
const TEST: &str = "Software\\ShellLayerTest";
const TEST_APPROVED: &str = "Software\\ShellLayerTest\\Approved";
const NAME: PCWSTR = w!("ShellLayer");
/// How Windows starts us. Then we say nothing if we aren't wanted or a copy runs already.
pub const FLAG: &str = "--startup";

fn line(exe: &str) -> String { format!("\"{exe}\" {FLAG}") }
fn exe() -> Option<String> { std::env::current_exe().ok()?.to_str().map(str::to_string) }
fn escaped(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

/// All users of a PC share the names of tasks, so ours has the user in it.
fn task_name(user: &str, test: bool) -> BSTR { BSTR::from(format!("ShellLayer{}.{user}", if test { "Test" } else { "" })) }
/// Runs on battery too, for as long as it likes and as any other app, or the apps opened from the dock would be slower.
fn task(user: &str, exe: &str, on: bool) -> String {
    format!(r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><RegistrationInfo><Description>Starts {} as soon as you sign in. To turn it off, use its settings.</Description></RegistrationInfo><Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers><Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals><Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority><Enabled>{on}</Enabled></Settings><Actions Context="Author"><Exec><Command>{}</Command><Arguments>{FLAG}</Arguments></Exec></Actions></Task>"#, escaped(product::NAME), escaped(exe))
}
fn folder() -> Result<ITaskFolder> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
/// The program that our task starts, if there is one.
fn planned(test: bool) -> Option<String> {
    unsafe {
        let a = folder().ok()?.GetTask(&task_name(&user().ok()?, test)).ok()?.Definition().ok()?.Actions().ok()?.get_Item(1).ok()?;
        let mut path = BSTR::new();
        a.cast::<IExecAction>().ok()?.Path(&mut path).ok()?;
        Some(path.to_string())
    }
}
/// Makes the task for this program, or takes it away. Without it, the `Run` key still starts us, only later. A test's never starts anything.
fn plan(exe: Option<&str>, test: bool) -> Result<()> {
    let (user, f) = (user()?, folder()?);
    let (name, none) = (task_name(&user, test), VARIANT::default());
    unsafe {
        match exe {
            Some(exe) => f.RegisterTask(&name, &BSTR::from(task(&user, exe, !test)), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(|_| ()),
            None => f.DeleteTask(&name, 0),
        }
    }
}
fn read(key: PCWSTR) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048u32);
    (unsafe { RegGetValueW(HKEY_CURRENT_USER, key, NAME, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) } == ERROR_SUCCESS).then(|| crate::text(&b))
}
fn write(key: PCWSTR, exe: &str) { let v = wide(&line(exe)); unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, NAME, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2); } }

fn blocked(test: bool) -> bool {
    let key = wide(if test { TEST_APPROVED } else { APPROVED });
    let (mut b, mut n) = ([0u8; 12], 12u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    r == ERROR_SUCCESS && n > 0 && b[0] & 1 == 1
}

/// The same for a package, which has no key of its own that Windows would look at.
fn entry(set: Option<bool>) -> Result<Startup> {
    let t = StartupTask::GetAsync(&unsafe { ENTRY.to_hstring() })?.join()?;
    let now = match set { Some(true) => t.RequestEnableAsync()?.join()?, Some(false) => { t.Disable()?; t.State()? } None => t.State()? };
    Ok(match now {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Startup::On,
        StartupTaskState::Disabled => Startup::Off,
        _ => Startup::Blocked,
    })
}

/// Changes the setting if asked, then says what it now is. Slow, so call it from a worker.
pub fn startup(set: Option<bool>, test: bool) -> Startup {
    if package::installed() && !test { return entry(set).unwrap_or(Startup::Blocked) }
    let key = wide(if test { TEST } else { RUN });
    let key = PCWSTR(key.as_ptr());
    match set {
        Some(true) => if let Some(exe) = exe() { write(key, &exe); let _ = plan(Some(&exe), test); },
        Some(false) => { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME); } let _ = plan(None, test); }
        None => {}
    }
    if read(key).is_none() { Startup::Off } else if blocked(test) { Startup::Blocked } else { Startup::On }
}

/// Earlier versions only had the `Run` key, and the user may have turned it off in Windows since. Slow, so call it from a worker.
/// Another copy of the program, such as one being tried out, changes nothing.
pub fn renew() {
    if package::installed() { return }
    let key = wide(RUN);
    let key = PCWSTR(key.as_ptr());
    let (Some(run), Some(exe)) = (read(key), exe()) else { return };
    if !run.to_lowercase().starts_with(&format!("\"{}\"", exe.to_lowercase())) { return }
    if blocked(false) { if planned(false).is_some() { let _ = plan(None, false); } return }
    if run != line(&exe) { write(key, &exe) }
    if planned(false).as_deref() != Some(&exe) { let _ = plan(Some(&exe), false); }
}

/// Leaves nothing behind that starts us, nor the note on whether it may.
pub fn forget(test: bool) {
    startup(Some(false), test);
    let key = wide(if test { TEST_APPROVED } else { APPROVED });
    unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns_on_and_off_in_the_test_key() {
        assert_eq!(startup(Some(true), true), Startup::On);
        assert_eq!(startup(None, true), Startup::On);
        assert_eq!(planned(true), exe(), "no task");
        assert_eq!(startup(Some(false), true), Startup::Off);
        assert_eq!(planned(true), None);
        assert_eq!(startup(Some(false), true), Startup::Off);
        // Turned off in Task Manager.
        startup(Some(true), true);
        let key = wide(TEST_APPROVED);
        let off = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME, REG_BINARY.0, Some(off.as_ptr() as _), 12); }
        assert_eq!(startup(None, true), Startup::Blocked);
        forget(true);
        assert!(startup(None, true) == Startup::Off && !blocked(true) && planned(true).is_none());
        unsafe { for k in [TEST_APPROVED, TEST] { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide(k).as_ptr())); } }
    }
}
