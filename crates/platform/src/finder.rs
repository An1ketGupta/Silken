//! Installed apps, files and result pictures, for the launcher.
//! Two threads, so a slow search never holds up pictures. Both end when the last `Finder` goes.
use crate::events::{Event, post};
use crate::{apps, changes, drives::{self, Drives}, wide};
use shell_core::{apps::App, options::{Offer, Options}, search::{Found, Kind, Look}, start::File};
use std::path::{Path, PathBuf};
use std::mem::{ManuallyDrop, offset_of};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::{Sender, channel}};
use windows::Win32::System::{Com::*, Search::*};
use windows::Win32::UI::Shell::*;
use windows::core::*;

enum Ask { Picture(App, u32), Thumb(String, u32), Show(String) }

enum Want { Look(Look), Wake, Rest, /** Knows every file on this PC and keeps their names in this folder, or forgets them. */ Everywhere(PathBuf, bool), /** We changed something in this folder. */ Again(String) }

#[derive(Clone)]
pub struct Finder { quick: Sender<Ask>, files: Sender<Want>, peeks: Sender<(String, (u32, u32))> }

impl Finder {
    pub fn start() -> Self {
        let ((quick, asks), (files, wants), (peeks, looks)) = (channel(), channel::<Want>(), channel::<(String, (u32, u32))>());
        std::thread::Builder::new().name("finder".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            for a in asks {
                match a {
                    Ask::Picture(app, size) => if let Some(pixels) = apps::icon(&app, size) { post(Event::Picture { key: app.key, size, pixels }) },
                    Ask::Thumb(path, size) => if let Some((size, pixels)) = apps::thumb(&path, size) { post(Event::Thumb { path, size, pixels }) },
                    Ask::Show(path) => show(&path),
                }
            }
        }).expect("start finder thread");
        std::thread::Builder::new().name("files".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut index, mut all): (Option<Index>, Option<Drives>) = (None, None);
            while let Ok(first) = wants.recv() {
                // Only what was typed last still matters.
                let mut look = None;
                for w in std::iter::once(first).chain(wants.try_iter()) {
                    match w {
                        Want::Look(l) => look = Some(l),
                        Want::Wake => if let Some(d) = &mut all { d.wake() },
                        Want::Rest => { look = None; if let Some(d) = &mut all { d.rest() } }
                        // Looks at once, so that the first search is as quick as the rest.
                        Want::Everywhere(dir, true) => if all.is_none() { let mut d = Drives::new(&dir); d.wake(); d.rest(); all = Some(d) },
                        Want::Again(folder) => if let Some(d) = &mut all { d.again(&folder) },
                        Want::Everywhere(dir, false) => match all.take() { Some(d) => d.forget(), None => drives::forget(&dir) },
                    }
                }
                let Some(look) = look else { continue };
                let known = if look.kind == Kind::Inside { None } else { all.as_mut().and_then(|d| d.search(&look, MOST)) };
                let files = known.unwrap_or_else(|| {
                    if index.is_none() { index = Index::open().ok() }
                    let found = index.as_ref().and_then(|i| if look.kind == Kind::Inside { i.inside(&look.text) } else { i.find(&look) }.ok());
                    // The search service may have restarted, so connect again next time.
                    if found.is_none() { index = None }
                    found.unwrap_or_default()
                });
                post(Event::Found { look, files });
            }
        }).expect("start files thread");
        // Of its own, because Windows can take a second for the picture of a large file.
        std::thread::Builder::new().name("peek".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            while let Ok(first) = looks.recv() {
                // Someone going down the list only needs the last one.
                let (path, most) = looks.try_iter().last().unwrap_or(first);
                post(Event::Peek(changes::peek(&path, most)));
            }
        }).expect("start peek thread");
        Self { quick, files, peeks }
    }
    /// Answers with [`Event::Apps`]. Windows takes 1 to 11 seconds, so this gets a thread to itself,
    /// and callers should keep the last answer.
    pub fn apps(&self) {
        static BUSY: AtomicBool = AtomicBool::new(false);
        if BUSY.swap(true, Ordering::Relaxed) { return }
        let _ = std::thread::Builder::new().name("apps".into()).spawn(|| {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            let all = installed();
            BUSY.store(false, Ordering::Relaxed);
            // An empty list means Windows wasn't ready.
            if !all.is_empty() { post(Event::Apps(all)) }
        });
    }
    /// Answers with [`Event::Recent`]. Reads at most `most` links that still lead somewhere.
    pub fn recent(&self, most: usize) {
        static BUSY: AtomicBool = AtomicBool::new(false);
        aside("recent", &BUSY, move || post(Event::Recent(recent(most))));
    }
    /// Answers with [`Event::Missing`] if some of these files are gone. A drive may take seconds to answer.
    pub fn missing(&self, files: Vec<String>) {
        static BUSY: AtomicBool = AtomicBool::new(false);
        aside("missing", &BUSY, move || {
            // A drive that isn't there now may be back later, so its files count as there.
            let gone: Vec<String> = files.into_iter().filter(|f| here(f) && std::path::Path::new(f).ancestors().last().is_some_and(|d| d.exists()) && std::fs::metadata(f).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)).collect();
            if !gone.is_empty() { post(Event::Missing(gone)) }
        });
    }
    /// Answers with [`Event::Options`], with at most `most` files that were opened in the app lately. Takes about 0.1 s.
    pub fn options(&self, a: App, most: usize) {
        alone("options", move || { let (verbs, recent) = (apps::verbs(&a), apps::recent(&a, most)); post(Event::Options(Options { key: a.key, verbs, recent })) });
    }
    /// Does what the user chose. `win` is our window that they chose it in. If Windows asks them first, it has to stay
    /// open until [`Event::Elevated`], or the question would wait unseen behind other windows.
    pub fn take_up(&self, win: crate::WinId, o: Offer) {
        // Windows' question can stay open for minutes, so nothing else may wait for this.
        alone("offer", move || { let done = apps::take_up(win, &o); if o.asks() { post(Event::Elevated(done)) } });
    }
    /// Answers with [`Event::Person`].
    pub fn person(&self) {
        static BUSY: AtomicBool = AtomicBool::new(false);
        aside("person", &BUSY, || if let Some(n) = crate::system::person() { post(Event::Person(n)) });
    }
    /// Answers with [`Event::Picture`], if there is one. For a file, use an app whose `exe` is its path.
    pub fn picture(&self, a: App, size: u32) { let _ = self.quick.send(Ask::Picture(a, size)); }
    /// Answers with [`Event::Thumb`]: what is in the file, or its icon, at most `size` wide and high.
    pub fn thumb(&self, path: &str, size: u32) { let _ = self.quick.send(Ask::Thumb(path.into(), size)); }
    /// Opens the folder a file is in, with the file selected.
    pub fn show(&self, path: &str) { let _ = self.quick.send(Ask::Show(path.into())); }
    /// Answers with [`Event::Peek`], unless something else is asked for before that. Pictures are at most `most` pixels wide and high.
    pub fn peek(&self, path: &str, most: (u32, u32)) { let _ = self.peeks.send((path.into(), most)); }
    /// Gives a file or folder another name, and answers with [`Event::Renamed`].
    pub fn rename(&self, path: String, name: String) {
        let me = self.clone();
        alone("rename", move || { let to = changes::rename(&path, &name); me.again(&path); post(Event::Renamed { path, to }) });
    }
    /// Moves a file or folder to the Recycle Bin, and answers with [`Event::Recycled`]. If Windows has to ask something, it
    /// does so in front of `win`, which should stay open until then.
    pub fn recycle(&self, win: crate::WinId, path: String) {
        let me = self.clone();
        alone("recycle", move || { let done = changes::recycle(win, &path); me.again(&path); post(Event::Recycled { path, done }) });
    }
    /// Packs files into a new archive beside the first of them, and answers with [`Event::Packed`].
    pub fn pack(&self, paths: Vec<String>) {
        let me = self.clone();
        alone("pack", move || { let to = crate::pack::pack(&paths).ok(); if let Some(p) = &to { me.again(p) } post(Event::Packed(to)) });
    }
    /// Has the folder of this file read again.
    fn again(&self, path: &str) { if let Some(f) = shell_core::peek::parent(path) { let _ = self.files.send(Want::Again(f.into())); } }
    /// Answers with [`Event::Found`], unless something else is asked for before that.
    pub fn files(&self, look: &Look) { let _ = self.files.send(Want::Look(look.clone())); }
    /// Finds out what changed on the drives. Call when searching may begin.
    pub fn wake(&self) { let _ = self.files.send(Want::Wake); }
    /// Lets go of memory. Call when searching is over.
    pub fn rest(&self) { let _ = self.files.send(Want::Rest); }
    /// Finds files on all drives, and keeps their names in this folder. Otherwise it forgets them, and finds only what
    /// Windows has in its index.
    pub fn everywhere(&self, dir: &Path, on: bool) { let _ = self.files.send(Want::Everywhere(dir.into(), on)); }
}

/// Does something slow on a thread of its own.
fn alone(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name(name.into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
        f();
    }).is_ok()
}
/// Does something slow once on a thread of its own, unless it is being done already.
fn aside(name: &str, busy: &'static AtomicBool, f: impl FnOnce() + Send + 'static) {
    if busy.swap(true, Ordering::Relaxed) { return }
    if !alone(name, move || { f(); busy.store(false, Ordering::Relaxed) }) { busy.store(false, Ordering::Relaxed) }
}
/// Whether a path is on a drive. Other computers can take long to answer, and may be off.
fn here(path: &str) -> bool { !path.starts_with(r"\\") }

/// Windows keeps a link to every file that an app opened, unless the user turned that off.
fn recent(most: usize) -> Vec<File> {
    let Some(dir) = (unsafe { SHGetKnownFolderPath(&FOLDERID_Recent, KF_FLAG_DEFAULT, None) }).ok().and_then(apps::take) else { return vec![] };
    let Ok(all) = std::fs::read_dir(dir) else { return vec![] };
    let mut links: Vec<_> = all.flatten().filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
        .filter_map(|f| { let t = f.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?; Some((t.as_secs(), f.path())) }).collect();
    links.sort_by(|a, b| b.cmp(a));
    let mut out: Vec<File> = vec![];
    // Folders and files that are gone are left out, so look at a few more.
    for (at, link) in links.into_iter().take(most * 8) {
        let Some(path) = target(&link.to_string_lossy()).filter(|p| here(p) && !out.iter().any(|o| o.path.eq_ignore_ascii_case(p))) else { continue };
        if !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) { continue }
        let Some(name) = path.rsplit('\\').next().map(str::to_string) else { continue };
        out.push(File { path, name, at });
        if out.len() == most { break }
    }
    out
}
/// What a link leads to, without looking for it if it moved.
fn target(link: &str) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(link).as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(crate::text(&b)).filter(|p| !p.is_empty())
    }
}

fn show(path: &str) {
    unsafe {
        let id = ILCreateFromPathW(PCWSTR(wide(path).as_ptr()));
        if !id.is_null() { let _ = SHOpenFolderAndSelectItems(id, None, 0); ILFree(Some(id)) }
    }
}

/// Everything in the Start menu's app list.
pub fn installed() -> Vec<App> {
    let list = || -> Result<Vec<App>> {
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let (mut one, mut n) = ([None], 0);
                if all.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break }
                let Some(i) = one[0].take() else { break };
                let text = |kind| i.GetDisplayName(kind).ok().and_then(apps::take);
                let (Some(name), Some(id)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) else { continue };
                // Installers also add links to web pages and their own removal here.
                let low = name.to_lowercase();
                if id.starts_with("http") || low.starts_with("uninstall ") || low.ends_with(" uninstall") { continue }
                out.push(App::new(&name, Some(&id), None));
            }
            Ok(out)
        }
    };
    list().unwrap_or_default()
}

/// A connection to the Windows Search index.
pub struct Index(IDBCreateCommand);

#[repr(C)]
struct Row { path_ok: u32, name_ok: u32, kind_ok: u32, date_ok: u32, date: f64, path: [u16; 1024], name: [u16; 300], kind: [u16; 64] }

const MOST: usize = 40;
/// DBGUID_DEFAULT: the provider's own language, which is SQL.
const SQL: GUID = GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d);

impl Index {
    pub fn open() -> Result<Self> {
        unsafe {
            let make: IDataInitialize = CoCreateInstance(&MSDAINITIALIZE, None, CLSCTX_INPROC_SERVER)?;
            let mut source = None;
            make.GetDataSource(None, CLSCTX_INPROC_SERVER.0, w!("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';"), &IDBInitialize::IID, &mut source)?;
            let source: IDBInitialize = source.ok_or(Error::empty())?.cast()?;
            source.Initialize()?;
            Ok(Self(source.cast::<IDBCreateSession>()?.CreateSession(None, &IDBCreateCommand::IID)?.cast()?))
        }
    }

    /// Files and folders whose names have a word starting with each word that was typed, newest first.
    pub fn find(&self, look: &Look) -> Result<Vec<Found>> {
        let mut all = self.ask("System.FileName", &look.text)?;
        if look.kind != Kind::All { all.retain(|f| if look.kind == Kind::Folders { f.folder } else { !f.folder && f.name.rsplit_once('.').is_some_and(|n| look.kind.has(n.1.as_bytes())) }) }
        Ok(all)
    }
    /// Files that have a word starting with each word of `q` in them, newest first.
    pub fn inside(&self, q: &str) -> Result<Vec<Found>> { self.ask("System.Search.Contents", q) }
    fn ask(&self, column: &str, q: &str) -> Result<Vec<Found>> {
        // Only letters and digits get through, so nothing typed can change the query itself.
        let words: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(8).map(|w| format!("CONTAINS({column}, '\"{w}*\"')")).collect();
        if words.is_empty() { return Ok(vec![]) }
        let sql = format!("SELECT TOP {MOST} System.ItemPathDisplay, System.FileName, System.ItemType, System.DateModified FROM SystemIndex WHERE SCOPE='file:' AND {} ORDER BY System.DateModified DESC", words.join(" AND "));
        unsafe {
            let command: ICommandText = self.0.CreateCommand(None, &ICommandText::IID)?.cast()?;
            command.SetCommandText(&SQL, PCWSTR(wide(&sql).as_ptr()))?;
            let mut rows = None;
            command.Execute(None, &IRowset::IID, None, None, Some(&mut rows))?;
            let rows: IRowset = rows.ok_or(Error::empty())?.cast()?;
            let access: IAccessor = rows.cast()?;
            let bind = |n: usize, value: usize, status: usize, kind: DBTYPEENUM, size: usize| DBBINDING {
                iOrdinal: n, obValue: value, obLength: 0, obStatus: status, pTypeInfo: ManuallyDrop::new(None), pObject: std::ptr::null_mut(), pBindExt: std::ptr::null_mut(),
                dwPart: (DBPART_VALUE.0 | DBPART_STATUS.0) as u32, dwMemOwner: DBMEMOWNER_CLIENTOWNED.0 as u32, eParamIO: DBPARAMIO_NOTPARAM.0 as u32, cbMaxLen: size, dwFlags: 0, wType: kind.0 as u16, bPrecision: 0, bScale: 0,
            };
            let binds = [
                bind(1, offset_of!(Row, path), offset_of!(Row, path_ok), DBTYPE_WSTR, 2048),
                bind(2, offset_of!(Row, name), offset_of!(Row, name_ok), DBTYPE_WSTR, 600),
                bind(3, offset_of!(Row, kind), offset_of!(Row, kind_ok), DBTYPE_WSTR, 128),
                bind(4, offset_of!(Row, date), offset_of!(Row, date_ok), DBTYPE_DATE, 8),
            ];
            let mut how = HACCESSOR::default();
            access.CreateAccessor(DBACCESSOR_ROWDATA.0 as u32, binds.len(), binds.as_ptr(), size_of::<Row>(), &mut how, None)?;
            let mut out = vec![];
            let mut row = Box::new(Row { path_ok: 1, name_ok: 1, kind_ok: 1, date_ok: 1, date: 0., path: [0; 1024], name: [0; 300], kind: [0; 64] });
            loop {
                let (mut handle, mut got) = (0usize, 0usize);
                if rows.GetNextRows(0, 0, &mut got, &mut [&mut handle]).is_err() || got == 0 { break }
                let read = rows.GetData(handle, how, &mut *row as *mut Row as _);
                let _ = rows.ReleaseRows(1, &handle, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut());
                // Status 0 means the whole value fitted.
                if read.is_err() || row.path_ok != 0 || row.name_ok != 0 { continue }
                let kind = if row.kind_ok == 0 { crate::text(&row.kind) } else { String::new() };
                // Start menu shortcuts would repeat the apps.
                if kind.eq_ignore_ascii_case(".lnk") { continue }
                let age = if row.date_ok == 0 { (crate::system::days() - row.date) as f32 } else { 3650. };
                out.push(Found { path: crate::text(&row.path), name: crate::text(&row.name), folder: kind == "Directory", age, far: false });
            }
            let _ = access.ReleaseAccessor(how, None);
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Reads this PC, so it only runs when asked: cargo test -p platform -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_this_pc() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let a = installed();
        println!("{} apps in {:?}, {} without a name", a.len(), t.elapsed(), a.iter().filter(|x| x.name.is_empty()).count());
        assert!(a.len() > 10);
        let t = std::time::Instant::now();
        let r = recent(8);
        println!("{} recent files in {:?}", r.len(), t.elapsed());
        assert!(r.is_sorted_by_key(|f| std::cmp::Reverse(f.at)) && r.iter().all(|f| f.path.ends_with(&f.name)));
        println!("the user has a name: {}", crate::system::person().is_some());
        let t = std::time::Instant::now();
        let whole = a.iter().map(|x| apps::whole(x.clone())).filter(|x| x.exe.is_some()).count();
        println!("{whole} of {} apps lead to a program, {:?}", a.len(), t.elapsed());
        let t = std::time::Instant::now();
        let i = Index::open().unwrap();
        println!("index opened in {:?}", t.elapsed());
        for q in ["a", "re", "read", "report", "main rs", "it's \"%' --", "qzxqzx"] {
            let t = std::time::Instant::now();
            let f = i.find(&Look { text: q.into(), kind: Kind::All }).unwrap();
            let sane = f.iter().all(|x| x.path.to_lowercase().ends_with(&x.name.to_lowercase()) && x.age > -2.);
            println!("{} letters: {} files, {} folders, {:?}, sane={sane}", q.len(), f.len(), f.iter().filter(|x| x.folder).count(), t.elapsed());
            let t = std::time::Instant::now();
            let f = i.inside(q).unwrap();
            println!("  inside: {} files, {:?}", f.len(), t.elapsed());
        }
    }
    /// What the apps on this PC offer besides being opened. Prints no names: cargo test -p platform live_options -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC"]
    fn live_options() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
        let all = installed();
        let (mut slowest, mut counts, mut files) = (std::time::Duration::ZERO, [0; 3], 0);
        for a in &all {
            let t = std::time::Instant::now();
            let (verbs, recent) = (apps::verbs(a), apps::recent(a, 5));
            slowest = slowest.max(t.elapsed());
            for v in verbs { counts[v as usize] += 1 }
            assert!(recent.len() <= 5 && recent.iter().all(|r| !r.name.is_empty() && r.path.contains(':') | r.path.starts_with("\\\\")));
            files += !recent.is_empty() as usize;
        }
        println!("of {} apps, {} can run as administrator, {} open a new window, {} show their place and {files} have recent files. The slowest took {slowest:.0?}", all.len(), counts[0], counts[1], counts[2]);
        assert!(counts[0] > 10 && counts[2] > 10);
        let cmd = all.iter().find(|a| a.aumid.as_deref().is_some_and(|i| i.to_lowercase().ends_with("\\cmd.exe"))).expect("the command prompt");
        assert!(apps::verbs(cmd).contains(&shell_core::options::Verb::Admin));
        assert!(apps::recent(cmd, 0).is_empty());
    }
}
