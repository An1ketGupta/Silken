//! Lists the names of all files on the drives of this PC, and follows what changes. Needs no administrator rights, so it
//! sees what the user may see.
//!
//! A drive is walked once. After that, Windows' journal says in which folders something changed, and only those are read
//! again. Without administrator rights it leaves the names out, but the folders are enough.
use crate::events::{Event, post};
use crate::wide;
use shell_core::index::{Builder, Changes, Entry, Mark, View};
use shell_core::search::{Found, Look};
use std::collections::HashSet;
use std::ffi::c_void;
use std::io::{BufWriter, Write};
use std::os::windows::{fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::{IO::DeviceIoControl, Ioctl::*, Memory::*, Threading::*};
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::core::{Error, PCWSTR, Result};

/// Minutes since 1970.
fn minutes() -> u32 { (crate::system::now() / 60) as u32 }
/// The same, from Windows' own count of 100 ns since 1601.
fn stamp(t: i64) -> u32 { (t / 600_000_000 - 194_074_560).clamp(0, i32::MAX as i64) as u32 }

/// Drives inside this PC, such as `C:`. Not those of other computers, nor sticks.
fn fixed() -> Vec<String> {
    let there = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| there & (1 << i) != 0).map(|i| format!("{}:", (b'A' + i) as char)).filter(|d| unsafe { GetDriveTypeW(PCWSTR(wide(&format!("{d}\\")).as_ptr())) } == DRIVE_FIXED).collect()
}

fn open(path: &str, access: u32) -> Result<OwnedHandle> {
    unsafe {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        CreateFileW(PCWSTR(wide(&format!("\\\\?\\{path}")).as_ptr()), access, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).map(|h| OwnedHandle::from_raw_handle(h.0))
    }
}
fn raw(h: &OwnedHandle) -> HANDLE { HANDLE(h.as_raw_handle()) }

/// Space for what Windows says about a folder. Numbers of eight bytes, because the answer has to be aligned like them.
type Room = Vec<u64>;
fn room() -> Room { vec![0; 8192] }

/// What is in a folder, or nothing if it is gone or not for this user.
fn read(path: &str, room: &mut Room) -> Option<Vec<Entry>> {
    const HEAD: usize = std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
    let h = open(path, FILE_LIST_DIRECTORY.0).ok()?;
    let (size, mut out) = (room.len() * 8, vec![]);
    loop {
        if let Err(e) = unsafe { GetFileInformationByHandleEx(raw(&h), FileIdBothDirectoryInfo, room.as_mut_ptr() as *mut c_void, size as u32) } {
            // Half a list would make the rest look deleted.
            return (e.code() == ERROR_NO_MORE_FILES.to_hresult()).then_some(out);
        }
        let mut at = 0;
        while at + HEAD <= size {
            let i = unsafe { &*((room.as_ptr() as *const u8).add(at) as *const FILE_ID_BOTH_DIR_INFO) };
            let long = (i.FileNameLength as usize).min(size - at - HEAD) / 2;
            let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts((room.as_ptr() as *const u8).add(at + HEAD) as *const u16, long) });
            if name != "." && name != ".." { out.extend(entry(i, name)) }
            if i.NextEntryOffset == 0 { break }
            at += i.NextEntryOffset as usize;
        }
    }
}
/// The names in a folder, and whether each is a folder too. Without the files that Windows hides from everyone.
pub(crate) fn names(path: &str) -> Option<Vec<(String, bool)>> { Some(read(path, &mut room())?.into_iter().map(|e| (e.name, e.folder)).collect()) }
/// The number that Windows knows a folder by.
fn number(h: &OwnedHandle) -> Option<u64> {
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(raw(h), &mut i) }.ok()?;
    Some((i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64)
}
fn entry(i: &FILE_ID_BOTH_DIR_INFO, name: String) -> Option<Entry> {
    let is = |a: FILE_FLAGS_AND_ATTRIBUTES| i.FileAttributes & a.0 != 0;
    // Windows hides its own files twice.
    if is(FILE_ATTRIBUTE_HIDDEN) && is(FILE_ATTRIBUTE_SYSTEM) { return None }
    let folder = is(FILE_ATTRIBUTE_DIRECTORY);
    // For such an entry this holds the kind of link. One bit says that it leads somewhere else, where we may be already.
    let link = is(FILE_ATTRIBUTE_REPARSE_POINT) && i.EaSize & 0x2000_0000 != 0;
    // Looking into a folder that is only in the cloud would make its program ask the internet.
    let cloud = is(FILE_ATTRIBUTE_RECALL_ON_OPEN) || is(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS);
    Some(Entry { name, id: i.FileId as u64, folder, enter: folder && !link && !cloud, hidden: is(FILE_ATTRIBUTE_HIDDEN), at: stamp(i.LastWriteTime) })
}

/// Windows' note of what happens on a drive.
struct Journal { h: OwnedHandle, now: USN_JOURNAL_DATA_V0 }
impl Journal {
    /// Not every drive has one. Windows' own does.
    fn open(root: &str) -> Option<Self> {
        let h = open(&format!("{root}\\"), FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0).ok()?;
        let (mut now, mut n) = (USN_JOURNAL_DATA_V0::default(), 0);
        unsafe { DeviceIoControl(raw(&h), FSCTL_QUERY_USN_JOURNAL, None, 0, Some(&mut now as *mut _ as _), size_of_val(&now) as u32, Some(&mut n), None) }.ok()?;
        Some(Self { h, now })
    }
    fn mark(&self) -> Mark { Mark { journal: self.now.UsnJournalID, next: self.now.NextUsn, walked: minutes() } }
    /// The folders in which something came, went, changed or got another name, and where to go on next time. Nothing if the
    /// journal no longer reaches back that far.
    fn since(&self, m: &Mark, from: i64) -> Option<(HashSet<u64>, i64)> {
        if m.journal != self.now.UsnJournalID || from < self.now.FirstUsn { return None }
        let what = USN_REASON_DATA_EXTEND | USN_REASON_DATA_OVERWRITE | USN_REASON_DATA_TRUNCATION | USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME | USN_REASON_HARD_LINK_CHANGE;
        let mut ask = READ_USN_JOURNAL_DATA_V0 { StartUsn: from, ReasonMask: what, UsnJournalID: self.now.UsnJournalID, ..Default::default() };
        let (mut room, mut n, mut out) = (room(), 0u32, HashSet::new());
        while ask.StartUsn < self.now.NextUsn {
            unsafe { DeviceIoControl(raw(&self.h), FSCTL_READ_UNPRIVILEGED_USN_JOURNAL, Some(&ask as *const _ as _), size_of_val(&ask) as u32, Some(room.as_mut_ptr() as _), (room.len() * 8) as u32, Some(&mut n), None) }.ok()?;
            let (n, next) = ((n as usize).min(room.len() * 8), room[0] as i64);
            let mut at = 8;
            while at + size_of::<USN_RECORD_V2>() <= n {
                let r = unsafe { &*((room.as_ptr() as *const u8).add(at) as *const USN_RECORD_V2) };
                if r.MajorVersion == 2 { out.insert(r.ParentFileReferenceNumber); }
                if r.RecordLength == 0 { break }
                at += r.RecordLength as usize;
            }
            if next <= ask.StartUsn { break }
            ask.StartUsn = next;
        }
        Some((out, ask.StartUsn))
    }
}

/// A file whose bytes Windows brings into memory as they are needed, and takes out again by itself.
struct Map { at: MEMORY_MAPPED_VIEW_ADDRESS, size: usize }
// Only ever read, and nobody can write to the file meanwhile.
unsafe impl Send for Map {}
impl Map {
    fn open(file: &Path) -> Result<Self> {
        let f = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(file)?;
        let size = f.metadata()?.len() as usize;
        unsafe {
            let map = CreateFileMappingW(HANDLE(f.as_raw_handle()), None, PAGE_READONLY, 0, 0, None)?;
            let at = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
            let failed = Error::from_thread();
            let _ = CloseHandle(map);
            if at.Value.is_null() { Err(failed) } else { Ok(Self { at, size }) }
        }
    }
    fn view(&self) -> Option<View<'_>> { View::new(unsafe { std::slice::from_raw_parts(self.at.Value as *const u8, self.size) }) }
}
impl Drop for Map { fn drop(&mut self) { unsafe { let _ = UnmapViewOfFile(self.at); } } }

/// Reads every folder of a drive with a few threads, which let everything else go first.
fn walk(root: &str, stop: &AtomicBool) -> Option<Builder> {
    struct All { b: Builder, next: Vec<(u32, String)>, busy: usize }
    let top = open(&format!("{root}\\"), FILE_READ_ATTRIBUTES.0).ok()?;
    let all = Mutex::new(All { b: Builder::new(root, number(&top)?), next: vec![(0, format!("{root}\\"))], busy: 0 });
    let more = Condvar::new();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 8);
    std::thread::scope(|s| for _ in 0..threads {
        s.spawn(|| {
            unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST); }
            let mut room = room();
            loop {
                let (dir, path) = {
                    let mut a = all.lock().unwrap();
                    loop {
                        if stop.load(Ordering::Relaxed) { return more.notify_all() }
                        if let Some(d) = a.next.pop() { a.busy += 1; break d }
                        if a.busy == 0 { return more.notify_all() }
                        a = more.wait_timeout(a, Duration::from_millis(200)).unwrap().0;
                    }
                };
                let found = read(&path, &mut room).unwrap_or_default();
                let mut a = all.lock().unwrap();
                let into = a.b.add(dir, &found);
                a.next.extend(into.into_iter().map(|(d, i)| (d, below(&path, &found[i].name))));
                a.busy -= 1;
                drop(a);
                more.notify_all();
            }
        });
    });
    // The drive itself can always be read. If not, it is locked, or has a format that can't do this.
    Some(all.into_inner().unwrap().b).filter(|b| !stop.load(Ordering::Relaxed) && !b.is_empty())
}
fn below(path: &str, name: &str) -> String { if path.ends_with('\\') { format!("{path}{name}") } else { format!("{path}\\{name}") } }

fn write(b: &Builder, mark: Mark, file: &Path) -> std::io::Result<()> {
    let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(file)?);
    b.write(mark, &mut w)?;
    w.flush()
}

/// Past this many folders to read again, walking the drive is quicker.
const FOLDERS: usize = 20_000;
/// Past this many changed names in memory, they go into the file.
const KEPT: usize = 40_000;
/// A walk every now and then puts right whatever we may have missed. In minutes.
const WEEK: u32 = 7 * 24 * 60;
/// Drives without a journal are walked again when the launcher opens, but not more often than this. In minutes.
const PAUSE: u32 = 10;

/// What we know about a drive.
struct Drive { root: String, file: PathBuf, map: Option<Map>, changes: Changes, /** How far we followed the journal. */ next: i64, /** How much the journal holds. */ holds: u64 }
impl Drive {
    fn new(root: String, dir: &Path) -> Self {
        let file = dir.join(format!("{}.names", &root[..1]));
        let (new, mut d) = (file.with_extension("new"), Self { root, file, map: None, changes: Changes::default(), next: -1, holds: 0 });
        // From a walk that nobody took over before the app ended. Without this, the drive would be walked at every start
        // until the launcher is opened.
        if Map::open(&new).is_ok_and(|m| m.view().is_some_and(|v| v.root() == d.root)) { d.adopt(&new) }
        d
    }
    /// Brings everything up to date. False if the drive has to be walked.
    fn follow(&mut self) -> bool {
        if self.map.is_none() { self.map = Map::open(&self.file).ok() }
        let Some(v) = self.map.as_ref().and_then(Map::view).filter(|v| v.root() == self.root) else { return false };
        let age = minutes().saturating_sub(v.mark.walked);
        if age > WEEK { return false }
        let Some(j) = Journal::open(&self.root) else { return age < PAUSE };
        if self.next < 0 { self.next = v.mark.next }
        self.holds = j.now.MaximumSize;
        let Some((dirty, next)) = j.since(&v.mark, self.next) else { return false };
        // Those further up first, as they decide where the others are.
        let mut dirs: Vec<(String, u32)> = dirty.into_iter().filter_map(|id| { let d = self.changes.dir(&v, id)?; Some((self.changes.path(&v, d)?, d)) }).collect();
        dirs.sort_by_key(|d| d.0.matches('\\').count());
        let mut dirs: Vec<u32> = dirs.into_iter().map(|d| d.1).collect();
        let (mut room, mut left, mut again) = (room(), FOLDERS, vec![]);
        for last in [false, true] {
            while !dirs.is_empty() {
                let mut unknown = vec![];
                for d in dirs {
                    left = left.saturating_sub(1);
                    if left == 0 { return false }
                    match self.changes.path(&v, d).and_then(|p| read(&p, &mut room)) {
                        Some(all) => unknown.extend(self.changes.set(&v, d, &all)),
                        // Moved, perhaps into one that is read later.
                        None => if !last { again.push(d) },
                    }
                }
                dirs = unknown;
            }
            dirs = std::mem::take(&mut again);
        }
        self.changes.settle(&v);
        self.next = next;
        true
    }
    /// Reads one folder again, because we changed something in it. Some drives have no journal that would tell.
    fn again(&mut self, folder: &str) -> Option<()> {
        if self.map.is_none() { self.map = Map::open(&self.file).ok() }
        let v = self.map.as_ref()?.view()?;
        let id = number(&open(folder, FILE_READ_ATTRIBUTES.0).ok()?)?;
        let (mut dirs, mut room) = (vec![self.changes.dir(&v, id)?], room());
        while let Some(d) = dirs.pop() {
            if let Some(all) = self.changes.path(&v, d).and_then(|p| read(&p, &mut room)) { dirs.extend(self.changes.set(&v, d, &all)) }
        }
        self.changes.settle(&v);
        Some(())
    }
    /// Lets go of the memory, and writes the changes into the file once there are many or the journal would forget them.
    fn rest(&mut self) {
        let Some(v) = self.map.as_ref().and_then(Map::view) else { return };
        let mark = Mark { next: self.next, ..v.mark };
        let new = self.file.with_extension("tmp");
        let full = self.changes.len() > KEPT || self.next - v.mark.next > (self.holds / 3) as i64 && self.holds > 0;
        let written = full && self.next >= 0 && write(&self.changes.merge(&v), mark, &new).is_ok();
        self.map = None;
        if written { self.adopt(&new) }
    }
    /// Takes a new file in place of the one before.
    fn adopt(&mut self, new: &Path) { self.map = None; if std::fs::rename(new, &self.file).is_ok() { (self.changes, self.next) = (Changes::default(), -1) } }
    fn search(&self, look: &Look, most: usize) -> Option<Vec<(i32, Found)>> { Some(self.changes.search(&self.map.as_ref()?.view()?, look, minutes(), most)) }
}

/// All drives. The files are in a folder of their own, which goes when this is turned off.
pub(crate) struct Drives { dir: PathBuf, all: Vec<Drive>, stop: Arc<AtomicBool>, walking: Arc<AtomicBool>, /** Drives whose walk is done. */ done: Arc<Mutex<Vec<String>>> }

impl Drives {
    pub fn new(dir: &Path) -> Self { let _ = std::fs::create_dir_all(dir); Self { dir: dir.into(), all: vec![], stop: Arc::default(), walking: Arc::default(), done: Arc::default() } }
    /// Forgets everything, also on the disk.
    pub fn forget(mut self) { self.all.clear(); self.stop.store(true, Ordering::Relaxed); forget(&self.dir) }

    /// Call before searching. Walks what it doesn't know yet, and says so with [`Event::Listed`] when that is done.
    pub fn wake(&mut self) {
        self.take();
        let there = fixed();
        self.all.retain(|d| there.contains(&d.root));
        for r in there { if !self.all.iter().any(|d| d.root == r) { self.all.push(Drive::new(r, &self.dir)) } }
        let unknown: Vec<String> = self.all.iter_mut().filter_map(|d| (!d.follow()).then(|| d.root.clone())).collect();
        if unknown.is_empty() || self.walking.swap(true, Ordering::Relaxed) { return }
        let (dir, stop, walking, done) = (self.dir.clone(), self.stop.clone(), self.walking.clone(), self.done.clone());
        let begun = std::thread::Builder::new().name("walk".into()).spawn(move || {
            for r in unknown {
                // What changes during the walk is then read again.
                let mark = Journal::open(&r).map_or(Mark { walked: minutes(), ..Default::default() }, |j| j.mark());
                let Some(b) = walk(&r, &stop) else { continue };
                if !stop.load(Ordering::Relaxed) && write(&b, mark, &dir.join(format!("{}.new", &r[..1]))).is_ok() { done.lock().unwrap().push(r); }
            }
            walking.store(false, Ordering::Relaxed);
            if !stop.load(Ordering::Relaxed) { post(Event::Listed) }
        });
        if begun.is_err() { self.walking.store(false, Ordering::Relaxed) }
    }
    /// Call after changing something in a folder.
    pub fn again(&mut self, folder: &str) {
        let folder = if folder.len() == 2 { format!("{folder}\\") } else { folder.into() };
        if let Some(d) = self.all.iter_mut().find(|d| folder.get(..2).is_some_and(|f| f.eq_ignore_ascii_case(&d.root))) { d.again(&folder); }
    }
    /// Takes over what a walk has found.
    pub fn take(&mut self) {
        for r in std::mem::take(&mut *self.done.lock().unwrap()) {
            let new = self.dir.join(format!("{}.new", &r[..1]));
            if let Some(d) = self.all.iter_mut().find(|d| d.root == r) { d.adopt(&new); d.follow(); }
        }
    }
    pub fn rest(&mut self) { self.take(); for d in &mut self.all { d.rest() } }
    /// The best few, or nothing if no drive is known yet.
    pub fn search(&mut self, look: &Look, most: usize) -> Option<Vec<Found>> {
        self.take();
        for d in &mut self.all { if d.map.is_none() { d.map = Map::open(&d.file).ok() } }
        let each: Vec<_> = self.all.iter().filter_map(|d| d.search(look, most)).collect();
        if each.is_empty() { return None }
        let mut all: Vec<_> = each.into_iter().flatten().collect();
        all.sort_by_key(|x| std::cmp::Reverse(x.0));
        Some(all.into_iter().map(|x| x.1).take(most).collect())
    }
}
impl Drop for Drives { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed) } }
/// Deletes our files in this folder, and the folder if nothing else is in it.
pub(crate) fn forget(dir: &Path) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()) { if f.extension().is_some_and(|e| ["names", "new", "tmp"].iter().any(|x| e == *x)) { let _ = std::fs::remove_file(f); } }
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::search::Kind;
    fn look(t: &str) -> Look { Look { text: t.into(), kind: Kind::All } }

    #[test]
    fn reads_a_folder() {
        let dir = std::env::temp_dir().join(format!("shell-drives-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        // More than fits into the space at once.
        for i in 0..900 { std::fs::write(dir.join(format!("a file with a rather long name, number {i}.txt")), "x").unwrap(); }
        let all = read(&dir.to_string_lossy(), &mut room()).unwrap();
        assert_eq!(all.len(), 901);
        let one = all.iter().find(|e| e.name == "in").unwrap();
        assert!(one.folder && one.enter && one.id != 0 && minutes().abs_diff(one.at) < 3);
        assert!(all.iter().filter(|e| e.name.ends_with(".txt")).all(|e| !e.folder && !e.enter));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(read(&dir.to_string_lossy(), &mut room()).is_none());
    }
    #[test]
    fn only_our_files_are_deleted() {
        let dir = std::env::temp_dir().join(format!("shell-index-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["C.names", "D.new", "C.tmp", "notes.txt"] { std::fs::write(dir.join(f), "x").unwrap(); }
        forget(&dir);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn takes_over_a_walk_from_before_the_app_ended() {
        let dir = std::env::temp_dir().join(format!("shell-walked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (new, names) = (dir.join("Q.new"), dir.join("Q.names"));
        let mut b = Builder::new("Q:", 5);
        b.add(0, &[Entry { name: "found.txt".into(), id: 6, at: 1, folder: false, enter: false, hidden: false }]);
        write(&b, Mark { walked: minutes(), ..Default::default() }, &new).unwrap();
        let whole = std::fs::read(&new).unwrap();
        assert_eq!(Drive::new("Q:".into(), &dir).search(&look("found"), 9).map(|f| f.len()), None, "read before it is needed");
        assert!(names.exists() && !new.exists());
        // One that was still being written, or that belongs to another drive, changes nothing.
        std::fs::write(&new, &whole[..whole.len() - 3]).unwrap();
        Drive::new("Q:".into(), &dir);
        assert_eq!(std::fs::read(&names).unwrap(), whole);
        std::fs::rename(&names, dir.join("R.new")).unwrap();
        Drive::new("R:".into(), &dir);
        assert!(!dir.join("R.names").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Walks this PC and follows a few changes in a folder of its own. Prints only numbers:
    /// cargo test --profile fast -p platform live_drives -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC"]
    fn live_drives() {
        use std::time::Instant;
        let id = std::process::id();
        let index = std::env::temp_dir().join(format!("shell-live-{id}"));
        // Not in the folder for temporary files or for builds, because those are left out.
        let mine = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../scratch/live-{id}"));
        let mut d = Drives::new(&index);
        let t = Instant::now();
        d.wake();
        println!("drives {:?}, answered in {:?}", d.all.iter().map(|d| &d.root).collect::<Vec<_>>(), t.elapsed());
        while d.walking.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(20)) }
        println!("walked in {:?}", t.elapsed());
        let t = Instant::now();
        d.wake();
        println!("caught up in {:?}", t.elapsed());
        for x in &d.all { let v = x.map.as_ref().unwrap().view().unwrap(); println!("{} {} names, {} MB, {} in memory", x.root, v.len(), std::fs::metadata(&x.file).unwrap().len() >> 20, x.changes.len()) }
        for q in ["re", "report", "main rs", "e", "qzxqzxq"] { let t = Instant::now(); let n = d.search(&look(q), 40).unwrap().len(); println!("{} letters: {n} in {:?}", q.len(), t.elapsed()) }
        let say = |what: &str, d: &mut Drives, name: &str, want: usize| {
            let t = Instant::now();
            d.wake();
            let took = t.elapsed();
            let found = d.search(&look(name), 40).unwrap();
            println!("{what}: {} found, followed in {took:?}", found.len());
            assert_eq!(found.len(), want, "{what}");
            assert!(found.iter().all(|f| Path::new(&f.path).exists()), "{what}");
        };
        let (a, b) = (format!("zqa{id}"), format!("zqb{id}"));
        std::fs::create_dir_all(mine.join("one/deep")).unwrap();
        std::fs::write(mine.join(format!("one/deep/{a}.txt")), "x").unwrap();
        say("new", &mut d, &a, 1);
        std::fs::rename(mine.join("one"), mine.join("two")).unwrap();
        say("its folder renamed", &mut d, &a, 1);
        std::fs::rename(mine.join(format!("two/deep/{a}.txt")), mine.join(format!("{b}.txt"))).unwrap();
        say("moved away", &mut d, &a, 0);
        say("and renamed", &mut d, &b, 1);
        // Told by us, without asking the journal.
        std::fs::rename(mine.join(format!("{b}.txt")), mine.join(format!("{b}{b}.txt"))).unwrap();
        let t = Instant::now();
        d.again(&mine.canonicalize().unwrap().to_string_lossy()[4..]);
        println!("read one folder again in {:?}", t.elapsed());
        assert_eq!(d.search(&look(&b), 40).unwrap().iter().map(|f| f.name.clone()).collect::<Vec<_>>(), [format!("{b}{b}.txt")]);
        // As if the program had been closed: from the file and the journal alone.
        d.rest();
        for x in &mut d.all { (x.changes, x.next) = (Changes::default(), -1) }
        say("after starting again", &mut d, &b, 1);
        for x in &mut d.all { x.holds = 1; }
        let t = Instant::now();
        d.rest();
        println!("written as one in {:?}", t.elapsed());
        say("from the new file", &mut d, &b, 1);
        std::fs::remove_dir_all(&mine).unwrap();
        say("deleted", &mut d, &b, 0);
        d.forget();
        assert!(!index.exists());
    }
}
