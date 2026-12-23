//! Finding, naming, drawing, starting and switching between apps.
use crate::shell::from;
use crate::{text, wide};
use shell_core::apps::{App, Handle, Window};
use shell_core::fullscreen::{Rect, is_fullscreen};
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Storage::{EnhancedStorage::*, Packaging::Appx::GetApplicationUserModelId};
use windows::Win32::System::{Com::CoTaskMemFree, Threading::*};
use windows::Win32::UI::{Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*};
use windows::core::*;

fn hwnd(h: Handle) -> HWND { HWND(h as _) }
pub fn foreground() -> Handle { unsafe { GetForegroundWindow().0 as _ } }
pub fn is_ours(h: Handle) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)); pid == GetCurrentProcessId() }
}
pub fn title(h: Handle) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}

pub fn focus(h: Handle) {
    unsafe {
        if IsIconic(hwnd(h)).as_bool() { let _ = ShowWindowAsync(hwnd(h), SW_RESTORE); }
        let _ = SetForegroundWindow(hwnd(h));
    }
}
pub fn minimize(h: Handle) { unsafe { let _ = ShowWindowAsync(hwnd(h), SW_MINIMIZE); } }
pub fn close(h: Handle) { unsafe { let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as _), LPARAM(0)); } }

/// Whether the app in front covers all of `monitor`.
pub fn fullscreen_on(monitor: Rect) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || h == GetShellWindow() || is_ours(h.0 as _) { return false }
        let class = class(h);
        if ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow"].contains(&class.as_str()) { return false }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() { return false }
        let caption = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        is_fullscreen(from(r), monitor, IsZoomed(h).as_bool(), caption)
    }
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
fn cloaked(h: HWND) -> bool {
    let mut c = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4).is_ok() && c != 0 }
}
/// The windows Alt+Tab would show.
fn is_app_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || cloaked(h) { return false }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if ex.contains(WS_EX_APPWINDOW) { return true }
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        !owned && !ex.contains(WS_EX_TOOLWINDOW) && !ex.contains(WS_EX_NOACTIVATE) && GetWindowTextLengthW(h) > 0 && h != GetShellWindow()
    }
}

/// Remembers which app each window belongs to, as looking that up is slow.
#[derive(Default)]
pub struct Known(HashMap<Handle, (u32, App)>);

impl Known {
    pub fn list(&mut self) -> Vec<Window> {
        extern "system" fn each(h: HWND, out: LPARAM) -> BOOL { unsafe { (*(out.0 as *mut Vec<HWND>)).push(h) } true.into() }
        let mut all: Vec<HWND> = vec![];
        unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
        all.retain(|h| is_app_window(*h) && !is_ours(h.0 as _));
        self.0.retain(|k, _| all.iter().any(|h| h.0 as Handle == *k));
        all.into_iter().filter_map(|h| {
            let handle = h.0 as Handle;
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
            if self.0.get(&handle).is_none_or(|k| k.0 != pid) { self.0.insert(handle, (pid, identify(h, pid)?)); }
            Some(Window { handle, title: title(handle), app: self.0[&handle].1.clone(), minimized: unsafe { IsIconic(h).as_bool() } })
        }).collect()
    }
}

fn identify(h: HWND, pid: u32) -> Option<App> {
    let (mut exe, mut aumid) = (None, None);
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let (mut b, mut n) = ([0u16; 1024], 1024);
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { exe = Some(text(&b)) }
            let mut n = 512;
            if GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS { aumid = Some(text(&b)) }
            let _ = CloseHandle(p);
        }
        // An id set on the window itself wins. Store apps and web apps rely on this.
        if let Ok(s) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) && let Ok(v) = s.GetValue(&PKEY_AppUserModel_ID) {
            let v = v.to_string();
            if !v.is_empty() { aumid = Some(v) }
        }
    }
    let exe_name = exe.as_deref().unwrap_or("").rsplit('\\').next().unwrap_or("").to_lowercase();
    if exe_name == "explorer.exe" { return Some(App::new("File Explorer", None, exe.as_deref())) }
    if exe_name == "applicationframehost.exe" { exe = None; aumid.as_ref()?; }
    let named = aumid.as_deref().and_then(|a| item(&format!("shell:AppsFolder\\{a}"))).and_then(|i| display(&i));
    let name = named.or_else(|| exe.as_deref().and_then(describe)).unwrap_or_else(|| title(h.0 as _));
    Some(App::new(&name, aumid.as_deref(), exe.as_deref()))
}

fn item(path: &str) -> Option<IShellItem2> { unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok() } }
fn take(p: PWSTR) -> Option<String> {
    unsafe { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.filter(|s| !s.trim().is_empty()) }
}
fn display(i: &IShellItem2) -> Option<String> { unsafe { i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take) } }
/// The product description stored in an executable, or else its file name.
fn describe(exe: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    let from_file = || unsafe {
        let f = wide(exe);
        let f = PCWSTR(f.as_ptr());
        let mut data = vec![0u8; GetFileVersionInfoSizeW(f, None) as usize];
        if data.is_empty() { return None }
        GetFileVersionInfoW(f, None, data.len() as u32, data.as_mut_ptr() as _).ok()?;
        let query = |q: &str| {
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(data.as_ptr() as _, PCWSTR(wide(q).as_ptr()), &mut p, &mut n).as_bool().then_some((p as *const u16, n as usize)).filter(|x| x.1 > 0)
        };
        let (lang, _) = query("\\VarFileInfo\\Translation")?;
        let (p, n) = query(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *lang, *lang.add(1)))?;
        Some(text(std::slice::from_raw_parts(p, n)).trim().to_string()).filter(|s| !s.is_empty())
    };
    from_file().or_else(|| std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()))
}

fn shell_item(a: &App) -> Option<(String, IShellItem2)> {
    let by_id = a.aumid.as_ref().map(|i| format!("shell:AppsFolder\\{i}"));
    [by_id, a.exe.clone()].into_iter().flatten().find_map(|p| item(&p).map(|i| (p, i)))
}

/// The shell returns either kind of alpha, and none at all for some old icons.
fn premultiply(px: &mut [u8]) {
    let px = px.as_chunks_mut::<4>().0;
    if px.iter().all(|p| p[3] == 0) { px.iter_mut().for_each(|p| p[3] = 255); return }
    if px.iter().any(|[b, g, r, a]| b.max(g).max(r) > a) {
        for [b, g, r, a] in px { for c in [b, g, r] { *c = ((*c as u16 * *a as u16 + 127) / 255) as u8 } }
    }
}

/// Premultiplied BGRA pixels, `size` x `size`.
pub fn icon(a: &App, size: u32) -> Option<Vec<u8>> {
    unsafe {
        let f: IShellItemImageFactory = shell_item(a)?.1.cast().ok()?;
        let bmp = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK | SIIGBF_RESIZETOFIT).ok()?;
        let mut px = vec![0u8; (size * size * 4) as usize];
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: size as i32, biHeight: -(size as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, bmp, 0, size, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        premultiply(&mut px);
        (n == size as i32).then_some(px)
    }
}

pub fn launch(a: &App) -> bool { shell_item(a).is_some_and(|(p, _)| open(&p)) }

/// Opens a path, folder or settings address the way Explorer would.
pub fn open(target: &str) -> bool {
    let f = wide(target);
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC, lpFile: PCWSTR(f.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut i).is_ok() }
}

/// The apps pinned on first run, leaving out any this PC doesn't have.
pub fn default_pins() -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut v = vec![App::new("File Explorer", None, Some(&format!("{windows}\\explorer.exe")))];
    unsafe {
        let (mut b, mut n) = ([0u16; 512], 512);
        if AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), Some(PWSTR(b.as_mut_ptr())), &mut n).is_ok() {
            let exe = text(&b);
            if let Some(name) = describe(&exe) { v.push(App::new(&name, None, Some(&exe))) }
        }
    }
    for id in ["Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"] {
        if let Some(name) = item(&format!("shell:AppsFolder\\{id}")).and_then(|i| display(&i)) { v.push(App::new(&name, Some(id), None)) }
    }
    v
}

pub fn recycle_bin() -> App { App { key: "recycle-bin".into(), name: "Recycle Bin".into(), aumid: None, exe: Some("shell:RecycleBinFolder".into()) } }

#[cfg(test)]
mod tests {
    use super::premultiply;
    fn done(mut p: Vec<u8>) -> Vec<u8> { premultiply(&mut p); p }
    #[test]
    fn alpha_kinds() {
        assert_eq!(done(vec![200, 100, 0, 128]), [100, 50, 0, 128], "straight alpha");
        assert_eq!(done(vec![100, 50, 0, 128]), [100, 50, 0, 128], "already premultiplied");
        assert_eq!(done(vec![9, 8, 7, 0]), [9, 8, 7, 255], "no alpha");
    }
}
