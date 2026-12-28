//! Starting with Windows. Windows itself holds the answer, so we never keep our own copy.
use crate::{package, wide};
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    On,
    Off,
    /// Turned off in Windows Settings or Task Manager. Only the user can turn it back on there.
    Blocked,
}

/// The package's own entry. Must match tools\package\AppxManifest.xml.
const TASK: PCWSTR = w!("ShellLayerStartup");
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where Windows notes what the user turned off in Settings or Task Manager. An odd first byte means off.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
/// Used with `--data`, so tests never change what starts on this PC.
const TEST: &str = "Software\\ShellLayerTest";
const TEST_APPROVED: &str = "Software\\ShellLayerTest\\Approved";
const NAME: PCWSTR = w!("ShellLayer");

fn blocked(test: bool) -> bool {
    let key = wide(if test { TEST_APPROVED } else { APPROVED });
    let (mut b, mut n) = ([0u8; 12], 12u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    r == ERROR_SUCCESS && n > 0 && b[0] & 1 == 1
}

/// The same for a package, which has no key of its own that Windows would look at.
fn task(set: Option<bool>) -> Result<Startup> {
    let t = StartupTask::GetAsync(&unsafe { TASK.to_hstring() })?.join()?;
    let now = match set { Some(true) => t.RequestEnableAsync()?.join()?, Some(false) => { t.Disable()?; t.State()? } None => t.State()? };
    Ok(match now {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Startup::On,
        StartupTaskState::Disabled => Startup::Off,
        _ => Startup::Blocked,
    })
}

/// Changes the setting if asked, then says what it now is. Slow, so call it from a worker.
pub fn startup(set: Option<bool>, test: bool) -> Startup {
    if package::installed() && !test { return task(set).unwrap_or(Startup::Blocked) }
    let key = wide(if test { TEST } else { RUN });
    let key = PCWSTR(key.as_ptr());
    unsafe {
        match set {
            Some(true) => if let Ok(exe) = std::env::current_exe() {
                let v = wide(&format!("\"{}\"", exe.display()));
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, NAME, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
            },
            Some(false) => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME); }
            None => {}
        }
        if RegGetValueW(HKEY_CURRENT_USER, key, NAME, RRF_RT_REG_SZ, None, None, None) != ERROR_SUCCESS { Startup::Off } else if blocked(test) { Startup::Blocked } else { Startup::On }
    }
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
        assert_eq!(startup(Some(false), true), Startup::Off);
        assert_eq!(startup(Some(false), true), Startup::Off);
        // Turned off in Task Manager.
        startup(Some(true), true);
        let key = wide(TEST_APPROVED);
        let off = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), NAME, REG_BINARY.0, Some(off.as_ptr() as _), 12); }
        assert_eq!(startup(None, true), Startup::Blocked);
        forget(true);
        assert!(startup(None, true) == Startup::Off && !blocked(true));
        unsafe { for k in [TEST_APPROVED, TEST] { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide(k).as_ptr())); } }
    }
}
