//! Shows our wallpaper, and puts the user's own back.
use crate::theme::Rgb;
use shell_core::{store, tint::main_colour, wallpaper::{Kept, Old, plan}};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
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

/// The whole path of a file, as Windows gives it back.
fn seen(p: &Path) -> String { p.canonicalize().map_or_else(|_| p.display().to_string(), |p| p.display().to_string().trim_start_matches(r"\\?\").into()) }

/// Where Windows keeps a copy of the picture it shows.
fn copy() -> Option<PathBuf> { std::env::var_os("APPDATA").map(|d| Path::new(&d).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")) }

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
        let (Some(from), to) = (copy(), a.dir.join(YOURS)) else { continue };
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

/// Our copy of the user's picture, if they had deleted the file.
pub const YOURS: &str = "wallpaper-yours.jpg";

/// Puts the user's own back from a program that does nothing else.
pub fn restore(a: &Ask) -> Result<Wall> {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    show(a)
}
/// The names of the files in this folder that are on the desktop now. Call it after `restore`.
pub fn in_use(dir: &Path) -> Vec<String> {
    let dir = PathBuf::from(seen(dir));
    open().and_then(|d| now(&d)).unwrap_or_default().into_iter().filter_map(|o| {
        let p = PathBuf::from(o.path);
        let here = p.parent()?.as_os_str().eq_ignore_ascii_case(dir.as_os_str());
        here.then(|| p.file_name().map(|n| n.to_string_lossy().into_owned())).flatten()
    }).collect()
}

/// The last picture whose colour was looked for, as reading a large one takes a while.
#[derive(Default)]
pub(crate) struct Seen(Option<(PathBuf, Option<SystemTime>, Option<Rgb>)>);
impl Seen {
    /// The main colour of the wallpaper on the main monitor. None if it is grey or can't be read.
    pub fn colour(&mut self) -> Option<Rgb> {
        let d = open().ok()?;
        // The main monitor is the one that starts at zero.
        let path = now(&d).ok()?.into_iter().find(|o| unsafe { d.GetMonitorRECT(&HSTRING::from(&o.monitor)) }.is_ok_and(|r| (r.left, r.top) == (0, 0)))?.path;
        if path.is_empty() {
            let c = unsafe { d.GetBackgroundColor() }.ok()?.0;
            return main_colour(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
        }
        // Windows keeps its own copy, in case the user has deleted the file.
        let file = Some(PathBuf::from(path)).filter(|p| p.exists()).or_else(copy)?;
        let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if let Some((f, t, c)) = &self.0 && (f, t) == (&file, &changed) { return *c }
        // Not kept if it can't be read, as it may still be on its way there.
        let c = main_colour(&crate::picture::read(&std::fs::read(&file).ok()?, (96, 54))?);
        self.0 = Some((file, changed, c));
        c
    }
}

#[cfg(test)]
mod tests {
    /// Only reads. cargo test -p platform wallpaper -- --ignored --nocapture
    #[test]
    #[ignore = "depends on this PC's wallpaper"]
    fn main_colour_of_this_wallpaper() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let mut seen = super::Seen::default();
        let mut time = || { let t = std::time::Instant::now(); (seen.colour(), t.elapsed()) };
        let (first, again) = (time(), time());
        println!("{:?} in {:?}, then in {:?}", first.0, first.1, again.1);
        assert!(first.0 == again.0 && again.1 < first.1);
    }
}
