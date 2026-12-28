//! What is different in the copy from the Microsoft Store. Windows installs, updates and removes it by itself, as a package.
//!
//! A package can't bring an uninstaller. Windows deletes its files, but doesn't know about the taskbar, the wallpaper or
//! the settings of Claude Code and Codex. So Settings has a button that puts them back first, and [`watch`] hears about it if someone
//! uninstalls us elsewhere while we run.
use crate::events::{Event, post};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use windows::ApplicationModel::PackageCatalog;
use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::core::PWSTR;

/// The package's name in Windows. None in a copy that the setup program installed.
fn family() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        let (mut name, mut n) = ([0u16; 256], 256);
        (unsafe { GetCurrentPackageFamilyName(&mut n, Some(PWSTR(name.as_mut_ptr()))) } == ERROR_SUCCESS).then(|| crate::text(&name))
    }).as_deref()
}
pub fn installed() -> bool { family().is_some() }

fn local() -> Option<PathBuf> { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) }
fn folder_of(local: &Path, family: &str) -> PathBuf { local.join("Packages").join(family).join("LocalState") }
fn alias_of(local: &Path, family: &str) -> PathBuf { local.join(r"Microsoft\WindowsApps").join(family).join("shell-layer.exe") }

/// Where the package keeps its files. Windows deletes them with it. Anywhere else in AppData, Windows would put them
/// somewhere that Explorer can't see, and Explorer has to read our wallpaper.
pub fn folder() -> Option<PathBuf> { Some(folder_of(&local()?, family()?)) }

/// How other programs start this one. The package's own folder has another name in every version, so they get the
/// name that tools\package\AppxManifest.xml gives us, which stays.
pub fn program() -> Option<PathBuf> {
    match family() { Some(f) => Some(alias_of(&local()?, f)), None => std::env::current_exe().ok() }
}

/// Whether everything is back as it was.
static DONE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
/// How long the removal is held up for that, if Windows lets us.
const PATIENCE: Duration = Duration::from_secs(5);

/// Sends [`Event::Removing`] when Windows starts to remove the package. Hold on to it.
pub struct Removal(PackageCatalog, i64);
pub fn watch() -> Option<Removal> {
    family()?;
    let all = PackageCatalog::OpenForCurrentPackage().ok()?;
    let token = all.PackageUninstalling(&TypedEventHandler::new(|_, _| {
        post(Event::Removing);
        let _ = DONE.1.wait_timeout_while(DONE.0.lock().unwrap_or_else(|e| e.into_inner()), PATIENCE, |done| !*done);
        Ok(())
    })).ok()?;
    Some(Removal(all, token))
}
impl Drop for Removal { fn drop(&mut self) { let _ = self.0.RemovePackageUninstalling(self.1); } }
/// Everything is back, so the removal may go on.
pub fn done() { *DONE.0.lock().unwrap_or_else(|e| e.into_inner()) = true; DONE.1.notify_all(); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_without_a_package_is_like_before() {
        assert!(!installed() && folder().is_none() && watch().is_none());
        assert_eq!(program(), std::env::current_exe().ok());
    }
    #[test]
    fn a_package_has_places_that_stay_the_same_in_every_version() {
        let local = Path::new(r"C:\L");
        assert_eq!(folder_of(local, "A.B_c"), Path::new(r"C:\L\Packages\A.B_c\LocalState"));
        assert_eq!(alias_of(local, "A.B_c"), Path::new(r"C:\L\Microsoft\WindowsApps\A.B_c\shell-layer.exe"));
    }
}
