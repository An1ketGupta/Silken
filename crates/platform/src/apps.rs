//! Finding, naming, drawing, starting and switching between apps.
use crate::shell::from;
use crate::{text, wide};
use shell_core::apps::{App, Handle, Window};
use shell_core::fullscreen::{Rect, is_fullscreen};
use shell_core::options::{Offer, Recent, Verb, is_program};
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Storage::{EnhancedStorage::*, Packaging::Appx::GetApplicationUserModelId};
use windows::Win32::System::{Com::{CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CoCreateInstance, CoTaskMemFree, IDataObject}, Threading::*};
use windows::Win32::UI::{Input::KeyboardAndMouse::IsWindowEnabled, Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*};
use windows::core::*;

fn hwnd(h: Handle) -> HWND { HWND(h as _) }
pub fn foreground() -> Handle { unsafe { GetForegroundWindow().0 as _ } }
/// The app window in front and whether it is the desktop. None while a Windows panel,
/// such as Quick Settings or Search, or one of our own panels is in front. Whoever gets the keyboard back later must
/// be an app: Windows' Search looks like one, but handing it the keyboard opens it.
pub fn front() -> Option<(Handle, bool)> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || (is_ours(h.0 as _) && !is_app_window(h)) { return None }
        if h == GetShellWindow() || ["Progman", "WorkerW"].contains(&class(h).as_str()) { return Some((h.0 as _, true)) }
        if crate::shell::native_of(h).is_some() { return None }
        owner(h).map(|h| (h.0 as _, false))
    }
}
/// The window Alt+Tab would show for this one, as a dialog belongs to the window that opened it.
fn owner(h: HWND) -> Option<HWND> { [unsafe { GetAncestor(h, GA_ROOTOWNER) }, h].into_iter().find(|h| is_app_window(*h)) }
pub(crate) fn main_window(h: Handle) -> Handle { owner(hwnd(h)).map_or(h, |o| o.0 as _) }
pub fn minimized(h: Handle) -> bool { unsafe { IsIconic(hwnd(h)).as_bool() } }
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
        // If a dialog is open on top of the window, that is what should get the keyboard.
        let _ = SetForegroundWindow(GetLastActivePopup(hwnd(h)));
    }
}
pub fn minimize(h: Handle) { unsafe { let _ = ShowWindowAsync(hwnd(h), SW_MINIMIZE); } }
pub fn close(h: Handle) { unsafe { let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as _), LPARAM(0)); } }

/// Where a window is, or where it returns to if it is minimised.
pub fn place(h: Handle) -> Rect {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if minimized(h) && GetWindowPlacement(hwnd(h), &mut p).is_ok() { return from(p.rcNormalPosition) }
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd(h), &mut r);
        from(r)
    }
}
/// Whether a window waits for an answer in another window of its app, such as "Save changes?".
pub fn asking(h: Handle) -> bool { unsafe { IsWindow(Some(hwnd(h))).as_bool() && !IsWindowEnabled(hwnd(h)).as_bool() } }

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

/// Whether the first app window on `monitor`, counted from the front, is maximised. Its buttons are then in the corner of the screen.
pub fn maximized_on(monitor: Rect) -> bool {
    windows().into_iter().find(|h| unsafe {
        let mut r = RECT::default();
        is_app_window(*h) && !IsIconic(*h).as_bool() && GetWindowRect(*h, &mut r).is_ok() && monitor.contains((r.left + r.right) / 2, (r.top + r.bottom) / 2)
    }).is_some_and(|h| unsafe { IsZoomed(h).as_bool() })
}

/// Whether a window that isn't minimised reaches into this area.
pub fn covered(area: Rect) -> bool {
    windows().into_iter().any(|h| unsafe {
        if !is_app_window(h) || IsIconic(h).as_bool() { return false }
        // Without the invisible border that Windows adds for resizing.
        let mut r = RECT::default();
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok() && r.left < area.right && r.right > area.left && r.top < area.bottom && r.bottom > area.top
    })
}
pub(crate) fn windows() -> Vec<HWND> {
    extern "system" fn each(h: HWND, out: LPARAM) -> BOOL { unsafe { (*(out.0 as *mut Vec<HWND>)).push(h) } true.into() }
    let mut all: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
    all
}

pub(crate) fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Why Windows doesn't show a window that calls itself visible. 0 if it does.
fn cloak(h: HWND) -> u32 {
    let mut c = 0u32;
    if unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4) }.is_ok() { c } else { 0 }
}
/// The windows Alt+Tab would show.
fn is_app_window(h: HWND) -> bool { cloak(h) == 0 && like_app_window(h) }
/// The same, wherever they are.
fn like_app_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() { return false }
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
        let mut all = windows();
        all.retain(|h| is_app_window(*h));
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

/// A window that the user can be taken to.
pub(crate) struct Reachable { pub handle: Handle, pub app: App, /** On another virtual desktop. */ pub elsewhere: bool, /** Stays in front of others, like a small video. */ pub on_top: bool }
/// All of them, on every virtual desktop, the ones in front first.
pub(crate) fn reachable() -> Vec<Reachable> {
    windows().into_iter().filter(|h| [0, DWM_CLOAKED_SHELL].contains(&cloak(*h)) && like_app_window(*h) && !is_ours(h.0 as _)).filter_map(|h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
        let ex = WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32);
        Some(Reachable { handle: h.0 as _, app: identify(h, pid)?, elsewhere: cloak(h) != 0, on_top: ex.contains(WS_EX_TOPMOST) })
    }).collect()
}

/// The program a process runs, and its id if it is a packaged app.
pub(crate) fn program(pid: u32) -> (Option<String>, Option<String>) {
    let (mut exe, mut aumid) = (None, None);
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let (mut b, mut n) = ([0u16; 1024], 1024);
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { exe = Some(text(&b)) }
            let mut n = 512;
            if GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS { aumid = Some(text(&b)) }
            let _ = CloseHandle(p);
        }
    }
    (exe, aumid)
}
/// The file name of the program that a window belongs to, in lower case.
pub(crate) fn program_of(h: HWND) -> String {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    program(pid).0.and_then(|e| e.rsplit('\\').next().map(str::to_lowercase)).unwrap_or_default()
}
/// An app that is installed under this id.
pub(crate) fn by_id(id: &str) -> Option<App> { item(&format!("shell:AppsFolder\\{id}")).and_then(|i| display(&i)).map(|n| App::new(&n, Some(id), None)) }
/// The apps that registered a class with their shortcut in Start, to hear about their notifications: their id in lower case, and the class.
pub(crate) fn toast_ears() -> HashMap<String, GUID> {
    fn links(dir: &std::path::Path, deep: u32, out: &mut Vec<std::path::PathBuf>) {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = f.path();
            if f.file_type().is_ok_and(|t| t.is_dir()) { if deep > 0 { links(&path, deep - 1, out) } } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { out.push(path) }
        }
    }
    let mut all = vec![];
    for id in [&FOLDERID_CommonPrograms, &FOLDERID_Programs] { if let Some(dir) = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok().and_then(take) { links(dir.as_ref(), 4, &mut all) } }
    all.iter().filter_map(|path| {
        let link = item(&path.to_string_lossy())?;
        let class = unsafe { link.GetCLSID(&PKEY_AppUserModel_ToastActivatorCLSID) }.ok().filter(|c| *c != GUID::zeroed())?;
        Some((unsafe { link.GetString(&PKEY_AppUserModel_ID) }.ok().and_then(take)?.to_lowercase(), class))
    }).collect()
}
/// The app a process belongs to.
pub(crate) fn of_process(pid: u32) -> Option<App> {
    let (exe, aumid) = program(pid);
    let named = aumid.as_deref().and_then(|a| item(&format!("shell:AppsFolder\\{a}"))).and_then(|i| display(&i));
    let name = named.or_else(|| exe.as_deref().and_then(describe))?;
    Some(App::new(&name, aumid.as_deref(), exe.as_deref()))
}

fn identify(h: HWND, pid: u32) -> Option<App> {
    let (mut exe, mut aumid) = program(pid);
    unsafe {
        // An id set on the window itself wins. Store apps and web apps rely on this.
        if let Ok(s) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) && let Ok(v) = s.GetValue(&PKEY_AppUserModel_ID) {
            let v = v.to_string();
            if !v.is_empty() { aumid = Some(v) }
        }
    }
    if pid == std::process::id() { return Some(App::new(shell_core::product::NAME, None, exe.as_deref())) }
    let exe_name = exe.as_deref().unwrap_or("").rsplit('\\').next().unwrap_or("").to_lowercase();
    if exe_name == "explorer.exe" { return Some(App::new("File Explorer", None, exe.as_deref())) }
    if exe_name == "applicationframehost.exe" { exe = None; aumid.as_ref()?; }
    let named = aumid.as_deref().and_then(|a| item(&format!("shell:AppsFolder\\{a}"))).and_then(|i| display(&i));
    let name = named.or_else(|| exe.as_deref().and_then(describe)).unwrap_or_else(|| title(h.0 as _));
    Some(App::new(&name, aumid.as_deref(), exe.as_deref()))
}

fn item(path: &str) -> Option<IShellItem2> { unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok() } }
pub(crate) fn take(p: PWSTR) -> Option<String> {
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

/// What the shell answers while a picture isn't ready yet.
const E_PENDING: HRESULT = HRESULT(0x8000000A_u32 as i32);
/// A picture from the shell. While it is busy with another one, it may say that this isn't ready yet, so ask again for up to
/// half a second. Not for the UI thread.
fn image(f: &IShellItemImageFactory, (w, h): (u32, u32), what: SIIGBF) -> Result<HBITMAP> {
    let mut left = 20;
    loop {
        match unsafe { f.GetImage(SIZE { cx: w as i32, cy: h as i32 }, what) } {
            Err(e) if e.code() == E_PENDING && left > 0 => { left -= 1; std::thread::sleep(std::time::Duration::from_millis(25)) }
            done => return done,
        }
    }
}

/// Premultiplied BGRA pixels, `size` x `size`.
pub fn icon(a: &App, size: u32) -> Option<Vec<u8>> {
    unsafe {
        let f: IShellItemImageFactory = shell_item(a)?.1.cast().ok()?;
        let bmp = image(&f, (size, size), SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK | SIIGBF_RESIZETOFIT).ok()?;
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

/// A picture of what is in a file, or else its icon, in its own shape and at most `most` wide and high.
pub(crate) fn thumb(path: &str, most: u32) -> Option<((u32, u32), Vec<u8>)> { shown(path, (most, most), SIIGBF_RESIZETOFIT) }
/// The same with a width, a height and a choice between the two.
pub(crate) fn shown(path: &str, most: (u32, u32), what: SIIGBF) -> Option<((u32, u32), Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
        let bmp = image(&f, most, what).ok()?;
        let mut b = BITMAP::default();
        GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
        let (w, h) = (b.bmWidth.max(0) as u32, b.bmHeight.unsigned_abs());
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, bmp, 0, h, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        premultiply(&mut px);
        (n > 0 && n == h as i32 && w > 0).then_some(((w, h), px))
    }
}

/// The same app with the program its Start menu entry leads to, by which its windows may be recognised.
pub(crate) fn whole(mut a: App) -> App {
    if a.exe.is_none() && let Some((_, i)) = shell_item(&a) { a.exe = unsafe { i.GetString(&PKEY_Link_TargetParsingPath) }.ok().and_then(take).filter(|p| p.to_lowercase().ends_with(".exe")) }
    a
}

/// What Windows' own menu for an app offers, among the things that we show.
pub(crate) fn verbs(a: &App) -> Vec<Verb> {
    // For a file, this would load the menus of every program that adds to it.
    if a.aumid.is_none() { return a.exe.iter().filter(|e| is_program(e)).map(|_| Verb::Admin).collect() }
    let Some((_, i)) = shell_item(a) else { return vec![] };
    unsafe {
        let (Ok(menu), Ok(h)) = (i.BindToHandler::<_, IContextMenu>(None, &BHID_SFUIObject), CreatePopupMenu()) else { return vec![] };
        let mut all = vec![];
        if menu.QueryContextMenu(h, 0, 1, 0x7FFF, CMF_NORMAL).is_ok() {
            for n in 0..GetMenuItemCount(Some(h)) {
                // Lines have the id 0, and submenus the highest number.
                let id = GetMenuItemID(h, n);
                let mut b = [0u16; 128];
                if (1..=0x7FFF).contains(&id) && menu.GetCommandString(id as usize - 1, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), 127).is_ok() { all.push(text(&b)) }
            }
        }
        let _ = DestroyMenu(h);
        Verb::among(&all)
    }
}
/// The files and folders that were opened in an app lately, the latest first. Windows notes them, unless the user turned that off.
pub(crate) fn recent(a: &App, most: usize) -> Vec<Recent> {
    let Some(id) = a.aumid.as_ref().filter(|_| most > 0) else { return vec![] };
    let list = || -> Result<Vec<Recent>> {
        unsafe {
            let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
            lists.SetAppID(PCWSTR(wide(id).as_ptr()))?;
            let all: Common::IObjectArray = lists.GetList(ADLT_RECENT, most as u32)?;
            // Some are web addresses or settings pages rather than files.
            Ok((0..all.GetCount()?).filter_map(|n| {
                let i: IShellItem = all.GetAt(n).ok()?;
                Some(Recent { name: i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take)?, path: i.GetDisplayName(SIGDN_FILESYSPATH).ok().and_then(take)? })
            }).collect())
        }
    };
    list().unwrap_or_default()
}
/// Does what the user chose, and waits while Windows asks them about it.
pub(crate) fn take_up(win: Handle, o: &Offer) -> bool {
    match o {
        Offer::Do(a, v) => shell_item(a).is_some_and(|(p, _)| {
            // Apps have these in their own menu.
            let from_menu = if a.aumid.is_some() { SEE_MASK_INVOKEIDLIST } else { 0 };
            execute(&p, "", Some((v.name(), win, from_menu)))
        }),
        Offer::With(a, path) => open_with(&whole(a.clone()), std::slice::from_ref(path)) || open(path),
    }
}

pub fn launch(a: &App) -> bool { shell_item(a).is_some_and(|(p, _)| open(&p)) }

/// Opens a path, folder or settings address the way Explorer would.
pub fn open(target: &str) -> bool { run(target, "") }

/// Opens files in a particular app.
pub fn open_with(a: &App, files: &[String]) -> bool {
    // Store apps can't be started with a path. Ask for them in Windows' "Open with" list,
    // which holds only the apps that handle this type of file.
    if let Some(id) = a.aumid.as_ref().filter(|i| i.contains('!')) && open_with_list(id, files).is_some() { return true }
    a.exe.as_ref().is_some_and(|e| run(e, &arguments(files)))
}
fn open_with_list(id: &str, files: &[String]) -> Option<()> {
    let kind = std::path::Path::new(files.first()?).extension()?.to_string_lossy();
    unsafe {
        let all = SHAssocEnumHandlers(PCWSTR(wide(&format!(".{kind}")).as_ptr()), ASSOC_FILTER_NONE).ok()?;
        loop {
            let (mut one, mut n) = ([None], 0);
            all.Next(&mut one, Some(&mut n)).ok()?;
            let h = one[0].take().filter(|_| n == 1)?;
            let own = h.cast::<IObjectWithAppUserModelID>().and_then(|o| o.GetAppID()).ok().and_then(take);
            if !own.is_some_and(|o| o.eq_ignore_ascii_case(id)) { continue }
            let ids: Vec<_> = files.iter().map(|f| ILCreateFromPathW(PCWSTR(wide(f).as_ptr()))).filter(|i| !i.is_null()).collect();
            let list: Vec<_> = ids.iter().map(|i| *i as *const _).collect();
            let done = SHCreateShellItemArrayFromIDLists(&list).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)).and_then(|d| h.Invoke(&d));
            ids.into_iter().for_each(|i| ILFree(Some(i)));
            return done.ok();
        }
    }
}
/// Each path in quotes. A backslash before a closing quote would escape it.
fn arguments(files: &[String]) -> String {
    files.iter().map(|f| format!("\"{f}{}\"", if f.ends_with('\\') { "\\" } else { "" })).collect::<Vec<_>>().join(" ")
}

/// Minimises everything, or brings it back.
pub(crate) fn toggle_desktop() { unsafe { let _ = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER).and_then(|s| s.ToggleDesktop()); } }

fn run(target: &str, args: &str) -> bool { execute(target, args, None) }
/// `how` is what to do instead of opening it, the window to ask in front of, and more flags.
fn execute(target: &str, args: &str, how: Option<(&str, Handle, u32)>) -> bool {
    let (f, args, verb) = (wide(target), wide(args), how.map(|h| wide(h.0)));
    let (win, flags) = how.map_or((0, 0), |h| (h.1, h.2));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | flags, hwnd: hwnd(win), lpVerb: verb.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())), lpFile: PCWSTR(f.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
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
    use super::{arguments, premultiply};
    /// Where the time goes until the dock has its icons. Run it with: cargo test --profile fast -p platform icons -- --ignored --nocapture
    #[test]
    #[ignore = "measures, and depends on the PC"]
    fn live_icons() {
        use shell_core::{apps::App, pixels::{Dress, dress}};
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let how = Dress { tile: Some([[58, 63, 71], [40, 44, 51]]), shadow: 0.3 };
        for (id, exe) in [(Some("Microsoft.Windows.Explorer"), None), (Some("MSEdge"), None), (Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), None), (None, Some(r"C:\Windows\System32\charmap.exe")), (None, Some(r"C:\Windows\System32\dialer.exe"))] {
            for from in [104, 208] {
                let (a, t) = (App::new("test", id, exe), std::time::Instant::now());
                let px = super::icon(&a, from);
                let got = t.elapsed();
                if let Some(px) = &px { dress(px, from as usize, 104, &how); }
                println!("{from} px, found {}: {:.0?} to fetch, {:.0?} to dress", px.is_some(), got, t.elapsed() - got);
            }
        }
    }
    #[test]
    fn paths_with_spaces_stay_whole() {
        assert_eq!(arguments(&["C:\\My notes.txt".into(), "D:\\".into()]), r#""C:\My notes.txt" "D:\\""#);
    }
    fn done(mut p: Vec<u8>) -> Vec<u8> { premultiply(&mut p); p }
    #[test]
    fn alpha_kinds() {
        assert_eq!(done(vec![200, 100, 0, 128]), [100, 50, 0, 128], "straight alpha");
        assert_eq!(done(vec![100, 50, 0, 128]), [100, 50, 0, 128], "already premultiplied");
        assert_eq!(done(vec![9, 8, 7, 0]), [9, 8, 7, 255], "no alpha");
    }
}
