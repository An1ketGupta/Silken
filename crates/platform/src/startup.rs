//! Starting with Windows. Windows itself holds the answer, so we never keep our own copy.
use crate::wide;
use windows::ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState};
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Registry::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    On,
    Off,
    /// Turned off in Windows Settings or by an administrator. Only they can turn it back on.
    Blocked,
}

/// Must match the package manifest.
const TASK: PCWSTR = w!("ShellLayerStartup");
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Used with `--data`, so tests never change what starts on this PC.
const TEST: &str = "Software\\ShellLayerTest";
const NAME: PCWSTR = w!("ShellLayer");
/// Tells a start by Windows from one by the user.
const SIGN_IN: &str = "--signed-in";

fn packaged() -> bool { unsafe { let mut n = 0; GetCurrentPackageFullName(&mut n, None) != APPMODEL_ERROR_NO_PACKAGE } }

/// Whether Windows started us when the user signed in, rather than the user.
pub fn at_sign_in() -> bool {
    std::env::args().any(|a| a == SIGN_IN) || (packaged() && AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask))
}

fn from(s: StartupTaskState) -> Startup {
    match s {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Startup::On,
        StartupTaskState::Disabled => Startup::Off,
        _ => Startup::Blocked,
    }
}

/// Changes the setting if asked, then says what it now is. Slow, so call it from a worker.
pub fn startup(set: Option<bool>, test: bool) -> Startup {
    if packaged() && !test {
        let ask = || -> Result<Startup> {
            let t = StartupTask::GetAsync(&unsafe { TASK.to_hstring() })?.join()?;
            match set { Some(true) => return Ok(from(t.RequestEnableAsync()?.join()?)), Some(false) => t.Disable()?, None => {} }
            Ok(from(t.State()?))
        };
        return ask().unwrap_or(Startup::Blocked);
    }
    let key = wide(if test { TEST } else { RUN });
    let key = PCWSTR(key.as_ptr());
    unsafe {
        match set {
            Some(true) => if let Ok(exe) = std::env::current_exe() {
                let v = wide(&format!("\"{}\" {SIGN_IN}", exe.display()));
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, NAME, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
            },
            Some(false) => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME); }
            None => {}
        }
        if RegGetValueW(HKEY_CURRENT_USER, key, NAME, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS { Startup::On } else { Startup::Off }
    }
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
        unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide(TEST).as_ptr())); }
    }
}
