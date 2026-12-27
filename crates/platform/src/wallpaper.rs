//! Shows our wallpaper, and puts the user's own back.
use crate::theme::Rgb;
use shell_core::{scene::Picture, store, tint::main_colour, wallpaper::{Kept, Old, plan}};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{DSS_SLIDESHOW, DESKTOP_WALLPAPER_POSITION, DWPOS_FILL, DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall { Fine, /** A slideshow or Windows Spotlight, which we couldn't put back. */ Moving, /** The user has chosen another one since. */ Theirs }

#[derive(Clone)]
pub struct Ask {
    /// Where our pictures and the note about the user's own are kept.
    pub dir: PathBuf,
    pub picture: Picture,
    /// What its files for light and dark are called. Another theme needs other names, or Windows wouldn't see a change.
    pub files: [String; 2],
    /// The names that any of our themes uses. Whatever else is on the desktop is the user's.
    pub all: Vec<String>,
    /// Which to show. None puts the user's own back.
    pub dark: Option<bool>,
}
/// How large a drawn wallpaper is. Its shapes are soft, so a larger screen can stretch it.
pub const SIZE: (u32, u32) = (2560, 1440);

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
pub fn show(a: &Ask) -> Result<Wall> { turn(&LEFT, || change(a)).unwrap_or(Ok(Wall::Fine)) }

/// Puts the user's own back for good, before the program ends. Waits for a picture that is still being drawn, and lets none come after.
pub fn leave(a: &Ask) -> Result<Wall> {
    let mut left = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    *left = true;
    change(&Ask { dark: None, ..a.clone() })
}
static LEFT: Mutex<bool> = Mutex::new(false);
/// One at a time, and nothing once we have left.
fn turn<T>(left: &Mutex<bool>, f: impl FnOnce() -> T) -> Option<T> {
    let left = left.lock().unwrap_or_else(|e| e.into_inner());
    (!*left).then(f)
}

fn change(a: &Ask) -> Result<Wall> {
    let note = a.dir.join("wallpaper.toml");
    if a.dark.is_none() && !note.exists() { return Ok(Wall::Fine) }
    let d = open()?;
    let kept: Kept = store::load(&note);
    let mut now = now(&d)?;
    if let Some(dark) = a.dark {
        if kept.old.is_empty() && moving(&d, &now) { return Ok(Wall::Moving) }
        let file = a.dir.join(&a.files[dark as usize]);
        let there = std::fs::metadata(&file).map_or(0, |m| m.len());
        let save = |bytes: &[u8]| store::save_bytes(&file, bytes).map_err(|e| Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()));
        match &a.picture {
            Picture::Files { whole, .. } => if there != whole[dark as usize].len() as u64 { save(whole[dark as usize])? },
            // Only whole files ever get their name, so one that is there is finished.
            p => if there == 0 { save(&crate::picture::jpeg(&crate::picture::of_theme(p, dark, SIZE).unwrap_or_default(), SIZE)?)? },
        }
    }
    // The folder is asked for its whole path, as a file may be gone while it is still on the desktop.
    let home = PathBuf::from(seen(&a.dir));
    let path = |n: &String| home.join(n).display().to_string();
    let ours: Vec<String> = a.all.iter().map(path).collect();
    // The user may have deleted the file since choosing it. Windows still has a copy, so keep that.
    for o in now.iter_mut().filter(|o| kept.old.is_empty() && !o.path.is_empty() && !Path::new(&o.path).exists()) {
        let (Some(from), to) = (copy(), a.dir.join(YOURS)) else { continue };
        if std::fs::copy(from, &to).is_ok() { o.path = seen(&to) }
    }
    let position = unsafe { d.GetPosition()?.0 };
    let (set, keep, theirs) = plan(&now, &kept, position, &ours, a.dark.map(|k| path(&a.files[k as usize])).as_deref());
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
    // Pictures of a theme that was shown before would only take up space.
    if a.dark.is_some() && !theirs {
        let shown = in_use(&a.dir);
        for n in a.all.iter().filter(|n| !a.files.contains(n) && !shown.iter().any(|s| s.eq_ignore_ascii_case(n))) { let _ = std::fs::remove_file(a.dir.join(n)); }
    }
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
    fn nothing_changes_the_wallpaper_after_leaving() {
        let left = std::sync::Mutex::new(false);
        assert_eq!(super::turn(&left, || 1), Some(1));
        *left.lock().unwrap() = true;
        assert_eq!(super::turn(&left, || 1), None);
    }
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
