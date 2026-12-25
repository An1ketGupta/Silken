//! What is known at the moment of a crash. No memory is saved, only which code was running.
use std::sync::OnceLock;
use windows::Win32::Foundation::{EXCEPTION_BREAKPOINT, HMODULE};
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::core::PCWSTR;

/// An address as `module+offset`, which means the same on every PC. Only the file's name, never its folder.
fn place(at: usize) -> Option<String> {
    unsafe {
        let mut m = HMODULE::default();
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(at as _), &mut m).ok()?;
        let mut b = [0u16; 1024];
        let n = GetModuleFileNameW(Some(m), &mut b) as usize;
        let name = String::from_utf16_lossy(&b[..n]);
        // Our own file may have been renamed by the user, so it gets a fixed name.
        let own = GetModuleHandleW(None).is_ok_and(|o| o == m);
        Some(format!("{}+{:x}", if own { "app" } else { name.rsplit('\\').next()? }, at - m.0 as usize))
    }
}

/// The calls that led here, the most recent first.
pub fn stack() -> Vec<String> {
    let mut at = [std::ptr::null_mut(); 60];
    let n = unsafe { RtlCaptureStackBackTrace(0, &mut at, None) } as usize;
    at[..n].iter().filter_map(|a| place(*a as usize)).collect()
}

type Told = Box<dyn Fn(&str, Vec<String>) + Send + Sync>;
static TOLD: OnceLock<Told> = OnceLock::new();

/// Calls `f` for faults that aren't Rust panics, such as one inside a Windows component, then ends the process at once.
/// Windows would first spend 10 to 17 seconds on a report of its own, with our pieces frozen on the screen.
pub fn watch(f: impl Fn(&str, Vec<String>) + Send + Sync + 'static) {
    unsafe extern "system" fn fault(e: *const EXCEPTION_POINTERS) -> i32 {
        if let (Some(e), Some(f)) = (unsafe { e.as_ref().and_then(|e| e.ExceptionRecord.as_ref()) }, TOLD.get()) && e.ExceptionCode != EXCEPTION_BREAKPOINT {
            // The frames of this very function come first, so the address that failed goes on top.
            let mut s = stack();
            if let Some(p) = place(e.ExceptionAddress as usize) { if let Some(i) = s.iter().position(|x| *x == p) { s.drain(..i); } else { s.insert(0, p) } }
            f(&format!("fault {:x}", e.ExceptionCode.0), s);
            unsafe { let _ = TerminateProcess(GetCurrentProcess(), e.ExceptionCode.0 as u32); }
        }
        EXCEPTION_CONTINUE_SEARCH
    }
    if TOLD.set(Box::new(f)).is_ok() { unsafe { SetUnhandledExceptionFilter(Some(fault)); } }
}

/// Causes a fault, to test the above.
pub fn fault() { unsafe { std::ptr::null_mut::<u8>().write_volatile(1) } }

#[cfg(test)]
mod tests {
    #[test]
    fn the_stack_names_modules_without_folders() {
        let s = super::stack();
        assert!(s.len() > 3 && s[0].starts_with("app+"), "{s:?}");
        assert!(s.iter().all(|l| !l.contains(['\\', ':', ' '])), "{s:?}");
    }
}
