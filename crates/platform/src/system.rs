//! Clock text and power actions.
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::Security::*;
use windows::Win32::System::{Power::SetSuspendState, Shutdown::*, SystemInformation::GetLocalTime, Threading::*};
use windows::core::*;

/// Date and time in the user's regional format, and milliseconds until the next minute.
pub fn clock() -> (String, u32) {
    unsafe {
        let now: SYSTEMTIME = GetLocalTime();
        let (mut t, mut d) = ([0u16; 64], [0u16; 64]);
        GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&now), None, Some(&mut t));
        GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&now), w!("ddd d MMM"), Some(&mut d), None);
        (format!("{}   {}", crate::text(&d), crate::text(&t)), 60_000 - (now.wSecond as u32 * 1000 + now.wMilliseconds as u32).min(59_999) + 20)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power { Lock, Sleep, Restart, ShutDown }

/// Apps with unsaved work can still stop a restart or shutdown.
pub fn power(p: Power) -> Result<()> {
    unsafe {
        if p == Power::Lock { return LockWorkStation() }
        allow_shutdown()?;
        match p {
            Power::Sleep => if SetSuspendState(false, false, false) { Ok(()) } else { Err(Error::from_thread()) },
            Power::Restart => ExitWindowsEx(EWX_REBOOT, SHTDN_REASON_FLAG_PLANNED),
            _ => ExitWindowsEx(EWX_POWEROFF, SHTDN_REASON_FLAG_PLANNED),
        }
    }
}
unsafe fn allow_shutdown() -> Result<()> {
    unsafe {
        let (mut token, mut id) = (HANDLE::default(), LUID::default());
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
        let done = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut id).and_then(|_| {
            let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
            AdjustTokenPrivileges(token, false, Some(&p), 0, None, None)
        });
        let _ = CloseHandle(token);
        done
    }
}

/// Days since 30 December 1899 in universal time, which is how the file index counts.
pub fn days() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64()) / 86400. + 25569. }

/// Seconds since 1970, in universal time.
pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// A random name, made fresh each time.
pub fn random_id() -> String { unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_or_else(|_| format!("{:x}", now()), |g| format!("{g:?}").to_lowercase()) }

/// The Windows version, such as "10.0.26100".
pub fn windows() -> String {
    let mut v = windows::Win32::System::SystemInformation::OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<windows::Win32::System::SystemInformation::OSVERSIONINFOW>() as u32, ..Default::default() };
    unsafe { let _ = windows::Wdk::System::SystemServices::RtlGetVersion(&mut v); }
    format!("{}.{}.{}", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber)
}

/// Milliseconds since Windows created this process.
pub fn age() -> u64 {
    use windows::Win32::{Foundation::FILETIME, System::SystemInformation::GetSystemTimePreciseAsFileTime};
    let (mut born, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), &mut born, &mut a, &mut b, &mut c);
        n(GetSystemTimePreciseAsFileTime()).saturating_sub(n(born)) / 10_000
    }
}
