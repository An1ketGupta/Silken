//! Shows our wallpaper, and puts the user's own back.
use shell_core::{store, wallpaper::{Kept, Old, plan}};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{DSS_SLIDESHOW, DESKTOP_WALLPAPER_POSITION, DWPOS_FILL, DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall { Fine, /** A slideshow or Windows Spotlight, which we couldn't put back. */ Moving, /** The user has chosen another one since. */ Theirs }

#[derive(Clone)]
pub struct Ask { /** Where our pictures and the note about the user's own are kept. */ pub dir: PathBuf, /** JPEG files for light and dark. */ pub files: [&'static [u8]; 2], /** Which to show. None puts the user's own back. */ pub dark: Option<bool> }

fn take(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }
fn open() -> Result<IDesktopWallpaper> { unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) } }

/// Every connected monitor and its picture.
fn now(d: &IDesktopWallpaper) -> Result<Vec<Old>> {
    let mut all = vec![];
    unsafe {
        for i in 0..d.GetMonitorDevicePathCount()? {
            let monitor = take(d.GetMonitorDevicePathAt(i)?);
            let id = HSTRING::from(&monitor);
            // Windows also remembers monitors that aren't connected.
            if monitor.is_empty() || d.GetMonitorRECT(&id).is_err() { continue }
            all.push(Old { path: take(d.GetWallpaper(&id)?), monitor });
        }
    }
    Ok(all)
}
fn moving(d: &IDesktopWallpaper, now: &[Old]) -> bool {
    let show = unsafe { d.GetStatus() }.is_ok_and(|s| s.0 & DSS_SLIDESHOW.0 != 0);
    show || now.iter().any(|o| ["\\IrisService\\", "ContentDeliveryManager"].iter().any(|p| o.path.contains(p)))
}

/// Whether ours could be shown and later replaced by what is there now.
pub fn look() -> Wall { open().and_then(|d| Ok(if moving(&d, &now(&d)?) { Wall::Moving } else { Wall::Fine })).unwrap_or(Wall::Moving) }

/// The place of a file as other programs see it. An installed package has private folders.
fn seen(p: &Path) -> String { p.canonicalize().map_or_else(|_| p.display().to_string(), |p| p.display().to_string().trim_start_matches(r"\\?\").into()) }

/// Takes some tenths of a second, as Explorer does the work.
pub fn show(a: &Ask) -> Result<Wall> {
    let note = a.dir.join("wallpaper.toml");
    if a.dark.is_none() && !note.exists() { return Ok(Wall::Fine) }
    let d = open()?;
    let kept: Kept = store::load(&note);
    let files = ["wallpaper-light.jpg", "wallpaper-dark.jpg"].map(|n| a.dir.join(n));
    let mut now = now(&d)?;
    if a.dark.is_some() {
        if kept.old.is_empty() && moving(&d, &now) { return Ok(Wall::Moving) }
        for (f, bytes) in files.iter().zip(a.files) { if std::fs::metadata(f).map_or(0, |m| m.len()) != bytes.len() as u64 { store::save_bytes(f, bytes).map_err(|e| Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))? } }
    }
    let ours = files.map(|f| seen(&f));
    // The user may have deleted the file since choosing it. Windows still has a copy, so keep that.
    for o in now.iter_mut().filter(|o| kept.old.is_empty() && !o.path.is_empty() && !Path::new(&o.path).exists()) {
        let (Some(from), to) = (std::env::var_os("APPDATA").map(|d| Path::new(&d).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")), a.dir.join("wallpaper-yours.jpg")) else { continue };
        if std::fs::copy(from, &to).is_ok() { o.path = seen(&to) }
    }
    let position = unsafe { d.GetPosition()?.0 };
    let (set, keep, theirs) = plan(&now, &kept, position, &ours, a.dark.map(|k| ours[k as usize].as_str()));
    // Written first, so a crash in between loses nothing.
    if a.dark.is_some() && !theirs { store::save(&note, &keep).map_err(|e| Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))? }
    unsafe {
        if !set.is_empty() { d.SetPosition(if a.dark.is_some() { DWPOS_FILL } else { DESKTOP_WALLPAPER_POSITION(kept.position) })? }
        if !set.is_empty() && set.iter().all(|o| o.path.is_empty()) {
            let mut none = [0u16];
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(none.as_mut_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)?;
        } else {
            for o in set.iter().filter(|o| !o.path.is_empty()) { d.SetWallpaper(&HSTRING::from(&o.monitor), &HSTRING::from(&o.path))? }
        }
    }
    if a.dark.is_none() || theirs { let _ = std::fs::remove_file(&note); }
    Ok(if theirs { Wall::Theirs } else { Wall::Fine })
}
