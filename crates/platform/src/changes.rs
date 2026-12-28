//! Looks into files for a preview, renames them, and moves them to the Recycle Bin.
use crate::{WinId, apps, drives, wide};
use shell_core::peek::{Inside, Peek, Refused, holds, parent, plain, text};
use std::cell::Cell;
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::Shell::*;
use windows::core::*;

/// Names that a preview of a folder has room for.
const NAMES: usize = 12;
/// How much of a text file is read.
const START: u64 = 16 * 1024;

/// What is in a file or folder. Pictures are at most `most` pixels wide and high.
pub(crate) fn peek(path: &str, most: (u32, u32)) -> Peek {
    let mut p = Peek::new(path);
    if path.starts_with(r"\\") { p.inside = Inside::Far; return p }
    let Ok(m) = std::fs::metadata(path) else { p.inside = Inside::Gone; return p };
    (p.folder, p.size) = (m.is_dir(), m.len());
    p.at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
    let is = |a: FILE_FLAGS_AND_ATTRIBUTES| m.file_attributes() & a.0 != 0;
    if is(FILE_ATTRIBUTE_RECALL_ON_OPEN) || is(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) || is(FILE_ATTRIBUTE_OFFLINE) { p.inside = Inside::Cloud; return p }
    p.inside = if p.folder { names(path) } else { lines(path).or_else(|| shown(path, most)) }.unwrap_or(Inside::Icon((0, 0), vec![]));
    p
}
fn names(path: &str) -> Option<Inside> {
    let mut all = drives::names(path)?;
    all.sort_by_cached_key(|e| (!e.1, e.0.to_lowercase()));
    let n = all.len();
    all.truncate(NAMES);
    Some(Inside::Names(all, n))
}
fn lines(path: &str) -> Option<Inside> {
    if !plain(path) { return None }
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(START).read_to_end(&mut b).ok()?;
    text(&b).map(Inside::Text)
}
fn shown(path: &str, most: (u32, u32)) -> Option<Inside> {
    let icon = (most.0.min(most.1) / 2).min(256);
    apps::shown(path, most, SIIGBF_THUMBNAILONLY).map(|(s, p)| Inside::Picture(s, p)).or_else(|| apps::shown(path, (icon, icon), SIIGBF_ICONONLY).map(|(s, p)| Inside::Icon(s, p)))
}

fn refused(e: &Error) -> Refused {
    let is = |all: &[WIN32_ERROR]| all.iter().any(|x| x.to_hresult() == e.code());
    if is(&[ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS]) { Refused::Exists }
    else if is(&[ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION]) { Refused::InUse }
    else if is(&[ERROR_ACCESS_DENIED]) { Refused::Denied }
    else if is(&[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]) { Refused::Gone }
    else { Refused::Other }
}

/// Whether Windows or apps expect this folder, or one inside it, where it is.
fn needed(path: &str) -> bool {
    const ALL: [GUID; 17] = [
        FOLDERID_Profile, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos, FOLDERID_RoamingAppData, FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow,
        FOLDERID_SkyDrive, FOLDERID_StartMenu, FOLDERID_Public, FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Windows,
    ];
    parent(path).is_none() || ALL.iter().filter_map(|id| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok().and_then(apps::take)).any(|k| holds(path, &k))
}

/// Gives a file or folder another name where it is, and says its new path. Never takes the place of something else.
pub(crate) fn rename(path: &str, name: &str) -> std::result::Result<String, Refused> {
    let Some(dir) = parent(path) else { return Err(Refused::Needed) };
    if needed(path) { return Err(Refused::Needed) }
    let to = format!("{dir}\\{name}");
    let long = |p: &str| wide(&if p.starts_with(r"\\") { p.into() } else { format!(r"\\?\{p}") });
    // Without the flag for it, Windows refuses to replace a file, even one that came a moment ago.
    unsafe { MoveFileExW(PCWSTR(long(path).as_ptr()), PCWSTR(long(&to).as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(|e| refused(&e))?;
    Ok(to)
}

/// Stops Windows from deleting for good what the Recycle Bin can't take, and hears how it went.
#[implement(IFileOperationProgressSink)]
struct OnlyBin { no_bin: Rc<Cell<bool>>, done: Rc<Cell<Option<HRESULT>>> }
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for OnlyBin_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 { return Ok(()) }
        self.no_bin.set(true);
        Err(E_ABORT.into())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, done: HRESULT, _: Ref<IShellItem>) -> Result<()> { self.done.set(Some(done)); Ok(()) }
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}

/// Moves a file or folder to the Recycle Bin. If it is too large for that, Windows asks the user in front of `win`.
pub(crate) fn recycle(win: WinId, path: &str) -> std::result::Result<(), Refused> {
    if needed(path) { return Err(Refused::Needed) }
    let (no_bin, done) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(None)));
    let sink: IFileOperationProgressSink = OnlyBin { no_bin: no_bin.clone(), done: done.clone() }.into();
    let go = || -> Result<bool> {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)?;
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            // Explorer can undo it. Windows still warns before it deletes anything for good.
            op.SetOperationFlags(FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD | FOF_WANTNUKEWARNING | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI)?;
            if win != 0 { op.SetOwnerWindow(HWND(win as _))? }
            op.DeleteItem(&item, &sink)?;
            op.PerformOperations()?;
            Ok(op.GetAnyOperationsAborted()?.as_bool())
        }
    };
    let went = go();
    if no_bin.get() { return Err(Refused::NoBin) }
    let stopped = went.map_err(|e| refused(&e))?;
    match done.get() { Some(h) if h.is_err() => Err(refused(&h.into())), _ if stopped => Err(Refused::Stopped), Some(_) => Ok(()), None => Err(Refused::Other) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    fn place(name: &str) -> std::path::PathBuf {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let d = std::env::temp_dir().join(format!("shell-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // Windows may write the folder for temporary files in its short form.
        d
    }
    fn path(d: &std::path::Path, n: &str) -> String { d.join(n).to_string_lossy().into_owned() }

    #[test]
    fn a_new_name_never_replaces_a_file() {
        let d = place("rename");
        for n in ["a.txt", "b.txt"] { std::fs::write(d.join(n), n).unwrap() }
        assert_eq!(rename(&path(&d, "a.txt"), "b.txt"), Err(Refused::Exists));
        assert_eq!(std::fs::read(d.join("b.txt")).unwrap(), b"b.txt");
        assert_eq!(rename(&path(&d, "a.txt"), "c.txt"), Ok(path(&d, "c.txt")));
        assert_eq!(rename(&path(&d, "c.txt"), "C.txt"), Ok(path(&d, "C.txt")), "only other capitals");
        assert_eq!(rename(&path(&d, "a.txt"), "d.txt"), Err(Refused::Gone));
        let open = std::fs::OpenOptions::new().read(true).share_mode_none(d.join("b.txt"));
        assert_eq!(rename(&path(&d, "b.txt"), "e.txt"), Err(Refused::InUse));
        drop(open);
        std::fs::remove_dir_all(d).unwrap();
    }
    trait Alone { fn share_mode_none(&mut self, p: std::path::PathBuf) -> std::fs::File; }
    impl Alone for std::fs::OpenOptions { fn share_mode_none(&mut self, p: std::path::PathBuf) -> std::fs::File { std::os::windows::fs::OpenOptionsExt::share_mode(self, 0).open(p).unwrap() } }
    #[test]
    fn main_folders_stay_where_they_are() {
        for p in [r"C:\", r"C:\Windows", r"C:\Users", &std::env::var("USERPROFILE").unwrap(), &std::env::var("APPDATA").unwrap()] {
            assert!(needed(p), "{p}");
            // Asked before anything is touched.
            assert_eq!(rename(p, "other"), Err(Refused::Needed));
        }
        assert!(!needed(&path(&std::env::temp_dir(), "x")) && !needed(r"C:\Windowsill"));
    }
    #[test]
    fn looks_into_files_and_folders() {
        let d = place("peek");
        std::fs::write(d.join("b.txt"), "Hello\nthere").unwrap();
        std::fs::write(d.join("a.bin"), [0u8; 2000]).unwrap();
        std::fs::create_dir(d.join("z")).unwrap();
        let p = |n: &str| peek(&path(&d, n), (200, 150));
        let t = p("b.txt");
        assert_eq!((t.inside, t.size, t.folder), (Inside::Text(vec!["Hello".into(), "there".into()]), 11, false));
        assert!(crate::system::now().abs_diff(t.at) < 60);
        assert_eq!(peek(&d.to_string_lossy(), (9, 9)).inside, Inside::Names(vec![("z".into(), true), ("a.bin".into(), false), ("b.txt".into(), false)], 3));
        assert!(matches!(p("a.bin").inside, Inside::Icon((w, h), px) if w > 0 && w <= 75 && px.len() == (w * h * 4) as usize));
        assert_eq!((p("no").inside, peek(r"\\nobody\there", (9, 9)).inside), (Inside::Gone, Inside::Far));
        let photo = crate::picture::jpeg(&[200u8; 64 * 32 * 4], (64, 32)).unwrap();
        std::fs::write(d.join("p.jpg"), photo).unwrap();
        let shown = p("p.jpg").inside;
        assert!(matches!(shown, Inside::Picture((w, h), _) if w == 2 * h && w <= 200), "a picture shows itself");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Leaves one tiny file in the Recycle Bin: cargo test -p platform live_bin -- --ignored
    #[test]
    #[ignore = "puts a file into the Recycle Bin"]
    fn live_bin() {
        let d = place("bin");
        std::fs::write(d.join("shell layer test.txt"), "This is from a test and can go.").unwrap();
        let p = path(&d, "shell layer test.txt");
        assert_eq!(recycle(0, &p), Ok(()));
        assert!(!std::path::Path::new(&p).exists());
        assert_eq!(recycle(0, &p), Err(Refused::Gone));
        std::fs::remove_dir_all(d).unwrap();
    }
}
