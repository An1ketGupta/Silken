//! The buttons of notifications, and pressing them.
//!
//! Windows' listener gives other programs only the text. The whole notification, as its app wrote it, is in the list that
//! Windows keeps in the user's own folder. That file isn't documented and we only read it: without it, notifications have
//! no buttons here, and nothing else breaks. A press goes to the app over the documented `INotificationActivationCallback`,
//! which is also how Windows tells it.
use crate::{apps, text, wide};
use shell_core::toast::{Action, Button, Input, Offer, Way, offer};
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::{Arc, mpsc::Sender};
use std::time::{Duration, Instant};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotificationManager, ToastNotificationMode};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::{FileSystem::*, Packaging::Appx::*};
use windows::Win32::System::{Com::*, Registry::*, Threading::*};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};
use windows::Win32::UI::Shell::{QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::core::*;

// SQLite, as it comes with Windows.
#[link(name = "winsqlite3", kind = "raw-dylib")]
unsafe extern "system" {
    fn sqlite3_open_v2(file: *const c_char, db: *mut *mut c_void, flags: i32, vfs: *const c_char) -> i32;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: i32) -> i32;
    fn sqlite3_prepare_v2(db: *mut c_void, ask: *const c_char, n: i32, s: *mut *mut c_void, rest: *mut *const c_char) -> i32;
    fn sqlite3_step(s: *mut c_void) -> i32;
    fn sqlite3_column_blob(s: *mut c_void, i: i32) -> *const u8;
    fn sqlite3_column_bytes(s: *mut c_void, i: i32) -> i32;
    fn sqlite3_column_int64(s: *mut c_void, i: i32) -> i64;
    fn sqlite3_finalize(s: *mut c_void) -> i32;
    fn sqlite3_close(db: *mut c_void) -> i32;
}
const READ_ONLY: i32 = 1;
const ROW: i32 = 100;
const DONE: i32 = 101;
/// How often the shortcuts in Start are read at most.
const AGAIN: Duration = Duration::from_secs(600);

fn folder() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications")) }

/// Asks Windows' list something, and calls `row` for every row of the answer. False if it can't be read to its end.
fn ask(what: &str, mut row: impl FnMut(*mut c_void)) -> bool {
    let Some(file) = folder().map(|f| f.join("wpndatabase.db")).filter(|f| f.is_file()).and_then(|f| CString::new(f.to_string_lossy().as_bytes()).ok()) else { return false };
    let Ok(ask) = CString::new(what) else { return false };
    let mut done = false;
    unsafe {
        let (mut db, mut s) = (std::ptr::null_mut(), std::ptr::null_mut());
        if sqlite3_open_v2(file.as_ptr(), &mut db, READ_ONLY, std::ptr::null()) == 0 {
            // Windows may be writing at this moment.
            sqlite3_busy_timeout(db, 250);
            if sqlite3_prepare_v2(db, ask.as_ptr(), -1, &mut s, std::ptr::null_mut()) == 0 {
                done = loop { match sqlite3_step(s) { ROW => row(s), end => break end == DONE } };
            }
            sqlite3_finalize(s);
        }
        sqlite3_close(db);
    }
    done
}

/// What was written into these notifications, by their number and with the app's id in lower case.
fn written(ids: &[u32]) -> HashMap<(u32, String), String> {
    let mut out = HashMap::new();
    let ids = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    ask(&format!("select n.Id, h.PrimaryId, n.Payload from Notification n join NotificationHandler h on h.RecordId = n.HandlerId where n.Type = 'toast' and n.Id in ({ids})"), |s| {
        let get = |i| unsafe {
            // In this order, as the length belongs to what was asked for before.
            let (p, n) = (sqlite3_column_blob(s, i), sqlite3_column_bytes(s, i));
            if p.is_null() || n <= 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned() }
        };
        out.insert((unsafe { sqlite3_column_int64(s, 0) } as u32, get(1).to_lowercase()), get(2));
    });
    out
}

/// Which notifications there are: their numbers, when they came and how long they are. Windows writes to the file whenever
/// someone only asks for its list, us included, so this says whether anything is different. None if it can't be read.
pub(crate) fn mark() -> Option<Vec<[i64; 3]>> {
    let mut all = vec![];
    ask("select Id, ArrivalTime, length(Payload) from Notification where Type = 'toast' order by Id", |s| all.push([0, 1, 2].map(|i| unsafe { sqlite3_column_int64(s, i) }))).then_some(all)
}

/// Reads what a notification offers. `app` is whether its app can be told about a press.
fn parse(xml: &str, app: bool) -> Result<Offer> {
    let d = XmlDocument::new()?;
    d.LoadXml(&HSTRING::from(xml))?;
    let all = |name: &HSTRING| -> Result<Vec<_>> { Ok(d.GetElementsByTagName(name)?.into_iter().filter_map(|n| n.cast::<windows::Data::Xml::Dom::XmlElement>().ok()).collect()) };
    let of = |e: &windows::Data::Xml::Dom::XmlElement, name: &str| e.GetAttribute(&HSTRING::from(name)).map(|s| s.to_string()).unwrap_or_default();
    let inputs: Vec<Input> = all(h!("input"))?.iter().map(|i| Input { id: of(i, "id"), text: of(i, "type").eq_ignore_ascii_case("text"), hint: of(i, "placeHolderContent"), value: of(i, "defaultInput") }).collect();
    let actions: Vec<Action> = all(h!("action"))?.iter().map(|a| Action { name: of(a, "content"), tip: of(a, "hint-toolTip"), arguments: of(a, "arguments"), kind: of(a, "activationType"), input: of(a, "hint-inputId"), menu: of(a, "placement").eq_ignore_ascii_case("contextMenu") }).collect();
    let toast = d.DocumentElement()?;
    Ok(offer(&of(&toast, "launch"), &of(&toast, "activationType"), &inputs, &actions, app))
}

fn guid(s: &str) -> Option<GUID> {
    let s = s.trim();
    let s = if s.starts_with('{') { s.to_string() } else { format!("{{{s}}}") };
    unsafe { CLSIDFromString(PCWSTR(wide(&s).as_ptr())) }.ok()
}
fn registry(root: HKEY, key: &str, name: PCWSTR) -> Option<String> {
    let (mut b, mut n) = ([0u16; 256], 512u32);
    (unsafe { RegGetValueW(root, PCWSTR(wide(key).as_ptr()), name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) } == ERROR_SUCCESS).then(|| text(&b))
}
/// The part of a package's manifest that is about one of its apps, and what is named there.
fn named(manifest: &str, app: &str) -> Option<String> {
    let own = manifest.split("<Application ").skip(1).find(|p| p.split('>').next().is_some_and(|tag| tag.contains(&format!("Id=\"{app}\""))))?;
    let own = own.split("</Application>").next()?;
    own.split_once("ToastActivatorCLSID=\"")?.1.split('"').next().map(Into::into)
}
fn packaged(family: &str, app: &str) -> Option<GUID> {
    unsafe {
        let family = wide(family);
        let (mut count, mut size) = (0, 0);
        let _ = GetPackagesByPackageFamily(PCWSTR(family.as_ptr()), &mut count, None, &mut size, None);
        if count == 0 { return None }
        let (mut names, mut room) = (vec![PWSTR::null(); count as usize], vec![0u16; size as usize]);
        if GetPackagesByPackageFamily(PCWSTR(family.as_ptr()), &mut count, Some(names.as_mut_ptr()), &mut size, Some(PWSTR(room.as_mut_ptr()))) != ERROR_SUCCESS { return None }
        names.iter().take(count as usize).find_map(|full| {
            let (mut path, mut n) = ([0u16; 1024], 1024);
            if GetPackagePathByFullName(PCWSTR(full.0), &mut n, Some(PWSTR(path.as_mut_ptr()))) != ERROR_SUCCESS { return None }
            guid(&named(&std::fs::read_to_string(PathBuf::from(text(&path)).join("AppxManifest.xml")).ok()?, app)?)
        })
    }
}
/// What Windows calls when someone presses a button of this app's notifications. None if it can only be told while Windows
/// itself shows them, or not at all.
fn ear(id: &str, link: impl FnOnce() -> Option<GUID>) -> Option<GUID> {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| registry(r, &key, w!("CustomActivator"))).and_then(|s| guid(&s))
        .or_else(|| id.split_once('!').and_then(|(family, app)| packaged(family, app)))
        .or_else(link)
}

#[cfg(test)]
pub(crate) fn can_tell(id: &str) -> bool { ear(id, || apps::toast_ears().get(&id.to_lowercase()).copied()).is_some() }

/// Whether the user lets this app's notifications pop up. Windows has a switch for that for every app.
fn may_pop(id: &str) -> bool {
    let key = wide(&format!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{id}"));
    let off = |name| { let (mut v, mut n) = (1u32, 4u32); (unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }) == ERROR_SUCCESS && v == 0 };
    !off(w!("ShowBanner")) && !off(w!("Enabled"))
}
/// Whether "Do not disturb" is on. Also if Windows doesn't say, as staying quiet is the lesser mistake.
pub(crate) fn quiet() -> bool { ToastNotificationManager::GetDefault().and_then(|m| m.NotificationMode()).ok() != Some(ToastNotificationMode::Unrestricted) }
/// Whether there is room for a pop-up: no game, film or presentation fills the screen. Says nothing about "Do not disturb".
pub(crate) fn room() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| ![QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE, QUNS_NOT_PRESENT].contains(&s))
}

/// Remembers which apps can be told, and what the notifications in the list offer.
#[derive(Default)]
pub(crate) struct Known { ears: HashMap<String, Option<GUID>>, /** From the shortcuts in Start. */ links: HashMap<String, GUID>, /** When reading them last began. */ asked: Option<Instant>, offers: HashMap<u32, Arc<Offer>> }
impl Known {
    /// Reads those that weren't there the last time, and forgets those that are gone. Each has a number and its app's id.
    /// True if the shortcuts in Start should be read for one of them, see [`Known::found`].
    pub fn learn(&mut self, all: &[(u32, String)]) -> bool {
        self.offers.retain(|id, _| all.iter().any(|a| a.0 == *id));
        let new: Vec<&(u32, String)> = all.iter().filter(|a| !self.offers.contains_key(&a.0)).collect();
        if new.is_empty() { return false }
        let written = written(&new.iter().map(|a| a.0).collect::<Vec<_>>());
        let mut missing = false;
        for (id, app) in new {
            // One that was missing is looked for again, as its app may have been updated.
            let ear = self.ears.get(app).copied().flatten().or_else(|| ear(app, || self.links.get(&app.to_lowercase()).copied()));
            missing |= ear.is_none();
            self.ears.insert(app.clone(), ear);
            let o = written.get(&(*id, app.to_lowercase())).and_then(|x| parse(x, ear.is_some()).ok()).unwrap_or_default();
            self.offers.insert(*id, Arc::new(o));
        }
        missing && self.asked.is_none_or(|t| t.elapsed() > AGAIN)
    }
    /// Reads the shortcuts in Start, which can take seconds, on a thread of its own.
    pub fn seek<T: Send + 'static>(&mut self, to: Sender<T>, say: fn(HashMap<String, GUID>) -> T) {
        self.asked = Some(Instant::now());
        let _ = std::thread::Builder::new().name("ears".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let _ = to.send(say(apps::toast_ears()));
        });
    }
    /// The shortcuts were read. True if that lets an app be told that couldn't be, so its notifications are read again.
    pub fn found(&mut self, links: HashMap<String, GUID>) -> bool {
        self.links = links;
        let new = self.ears.iter().any(|(app, ear)| ear.is_none() && self.links.contains_key(&app.to_lowercase()));
        if new { self.offers.clear() }
        new
    }
    pub fn offer(&self, id: u32) -> Arc<Offer> { self.offers.get(&id).cloned().unwrap_or_default() }
    pub fn may_pop(&self, app: &str) -> bool { may_pop(app) }
    pub fn ear(&self, app: &str) -> Option<GUID> { self.ears.get(app).copied().flatten() }
}

/// Hands a press to its app, and waits until that has taken it. An app that isn't running is started by Windows.
pub(crate) fn tell(ear: Option<GUID>, app: &str, b: &Button, given: &[(String, String)]) -> bool {
    if b.way == Way::Address { return apps::open(&b.arguments) }
    let Some(ear) = ear else { return false };
    let words: Vec<(Vec<u16>, Vec<u16>)> = given.iter().map(|(k, v)| (wide(k), wide(v))).collect();
    let data: Vec<NOTIFICATION_USER_INPUT_DATA> = words.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
    let (app, arguments) = (wide(app), wide(&b.arguments));
    unsafe {
        CoCreateInstance::<_, INotificationActivationCallback>(&ear, None, CLSCTX_LOCAL_SERVER).and_then(|to| {
            // The user has just clicked here, so the app may come to the front.
            let _ = CoAllowSetForegroundWindow(&to, None);
            to.Activate(PCWSTR(app.as_ptr()), PCWSTR(arguments.as_ptr()), &data)
        }).is_ok()
    }
}

/// Says when Windows' list changes, for as long as someone holds it.
pub(crate) struct Changes(Arc<Stop>);
struct Stop(HANDLE);
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}
impl Drop for Stop { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
impl Drop for Changes { fn drop(&mut self) { unsafe { let _ = SetEvent(self.0.0); } } }
impl Changes {
    pub fn watch<T: Send + 'static>(to: Sender<T>, say: fn() -> T) -> Option<Self> {
        let dir = wide(&folder()?.to_string_lossy());
        let stop = Arc::new(Stop(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let changes = Stop(unsafe { FindFirstChangeNotificationW(PCWSTR(dir.as_ptr()), false, FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE) }.ok()?);
        let theirs = stop.clone();
        std::thread::Builder::new().name("toasts".into()).spawn(move || unsafe {
            let changes = std::mem::ManuallyDrop::new(changes);
            while WaitForMultipleObjects(&[theirs.0, changes.0], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
                // Windows writes several times for each notification. One look is enough for them all.
                if WaitForSingleObject(theirs.0, 120) == WAIT_OBJECT_0 || FindNextChangeNotification(changes.0).is_err() || to.send(say()).is_err() { break }
            }
            let _ = FindCloseChangeNotification(changes.0);
        }).ok()?;
        Some(Self(stop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_an_app_wrote() {
        let o = parse(r#"<toast launch="chat=1&amp;from=list"><visual><binding template="ToastGeneric"><text>x</text></binding></visual><actions><input id="t" type="text" placeHolderContent="Reply to &quot;Harbour&quot;"/><action content="Send" arguments="a=reply&amp;id=1" activationType="background" hint-inputId="t"/><action content="Like" arguments="a=like" activationType="background"/><action content="Snooze" arguments="snooze" activationType="system"/></actions></toast>"#, true).unwrap();
        let r = o.reply.unwrap();
        assert_eq!((r.id.as_str(), r.hint.as_str(), r.send.arguments.as_str()), ("t", "Reply to \"Harbour\"", "a=reply&id=1"));
        assert_eq!((o.buttons.len(), o.buttons[0].name.as_str(), o.open.unwrap().arguments), (1, "Like", "chat=1&from=list".to_string()));
        assert!(parse("<toast", true).is_err());
    }
    /// Sends itself one that never pops up, finds its box, and answers it as the user would. Undoes what it registered.
    /// cargo test -p platform live_press -- --ignored --nocapture
    #[test]
    #[ignore = "sends a notification"]
    fn live_press() {
        use crate::{Event, notes::{Listener, Notes}};
        use std::sync::{Mutex, mpsc::channel};
        use windows::UI::Notifications::ToastNotification;
        use windows::Win32::UI::Notifications::INotificationActivationCallback_Impl;
        const ID: GUID = GUID::from_u128(0x5d9a3a0e_6d0b_4e5e_9a51_3f3f1c0a7b22);
        const APP: &str = "ShellLayer.Probe";
        static HEARD: Mutex<Option<Sender<String>>> = Mutex::new(None);
        #[implement(INotificationActivationCallback)]
        struct Hear;
        impl INotificationActivationCallback_Impl for Hear_Impl {
            fn Activate(&self, _: &PCWSTR, arguments: &PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
                unsafe {
                    let boxes: Vec<String> = (0..n as usize).map(|i| { let d = &*data.add(i); format!("{}={}", d.Key.to_string().unwrap(), d.Value.to_string().unwrap()) }).collect();
                    let _ = HEARD.lock().unwrap().as_ref().unwrap().send(format!("{} {}", arguments.to_string()?, boxes.join(",")));
                }
                Ok(())
            }
        }
        #[implement(IClassFactory)]
        struct Make;
        impl IClassFactory_Impl for Make_Impl {
            fn CreateInstance(&self, _: Ref<IUnknown>, id: *const GUID, out: *mut *mut c_void) -> Result<()> { let i: INotificationActivationCallback = Hear.into(); unsafe { i.query(id, out).ok() } }
            fn LockServer(&self, _: BOOL) -> Result<()> { Ok(()) }
        }
        let key = wide(&format!(r"Software\Classes\AppUserModelId\{APP}"));
        let (tx, heard) = channel();
        *HEARD.lock().unwrap() = Some(tx);
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            let factory: IClassFactory = Make.into();
            let cookie = CoRegisterClassObject(&ID, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            for (name, v) in [(w!("DisplayName"), "Shell layer probe".to_string()), (w!("CustomActivator"), format!("{{{ID:?}}}"))] { let v = wide(&v); RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), name, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok().unwrap() }
            let run = || -> Option<(std::time::Duration, bool, String, bool)> {
                let l = Listener::start();
                l.watch(true);
                let next = |want: &mut dyn FnMut(Event) -> bool| { let t = Instant::now(); while t.elapsed().as_secs() < 8 { while let Some(e) = crate::events::take() { if want(e) { return true } } std::thread::sleep(Duration::from_millis(5)) } false };
                if !next(&mut |e| matches!(e, Event::Notes(_))) { return None }
                let xml = XmlDocument::new().ok()?;
                xml.LoadXml(h!("<toast launch=\"open\"><visual><binding template=\"ToastGeneric\"><text>Shell layer probe</text></binding></visual><actions><input id=\"box\" type=\"text\" placeHolderContent=\"Reply\"/><action content=\"Send\" arguments=\"action=reply\" activationType=\"background\" hint-inputId=\"box\"/></actions><audio silent=\"true\"/></toast>")).ok()?;
                let toast = ToastNotification::CreateToastNotification(&xml).ok()?;
                toast.SetSuppressPopup(true).ok()?;
                let began = Instant::now();
                ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP)).ok()?.Show(&toast).ok()?;
                let (mut note, mut arrived) = (None, false);
                next(&mut |e| { match e { Event::Notes(Notes::On(v)) => note = v.into_iter().find(|n| n.app.aumid.as_deref() == Some(APP)).or(note.take()), Event::Arrived(..) => arrived = true, _ => {} } note.is_some() && arrived });
                let (note, took) = (note?, began.elapsed());
                let r = note.offer.reply.clone()?;
                l.press(&note, &r.send, note.offer.given("On my way"));
                let mut fine = false;
                next(&mut |e| if let Event::Told(_, ok) = e { fine = ok; true } else { false });
                l.remove(vec![note.id]);
                Some((took, arrived, heard.recv_timeout(Duration::from_secs(4)).unwrap_or_default(), fine))
            };
            let done = run();
            let _ = ToastNotificationManager::History().and_then(|h| h.ClearWithId(&HSTRING::from(APP)));
            let _ = CoRevokeClassObject(cookie);
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()));
            println!("{done:?}");
            let (_, arrived, heard, fine) = done.unwrap();
            assert!(arrived && fine && heard == "action=reply box=On my way", "{heard}");
        }
    }
    #[test]
    fn finds_the_right_app_in_a_package() {
        let x = r#"<Applications><Application Id="Other" Executable="o.exe"></Application><Application Id="App" Executable="a.exe"><Extensions><desktop:ToastNotificationActivation ToastActivatorCLSID="bebd6a5e-1b14-4a57-a195-c772d28b6d15" /></Extensions></Application></Applications>"#;
        assert_eq!((named(x, "App").as_deref(), named(x, "Other"), named(x, "None")), (Some("bebd6a5e-1b14-4a57-a195-c772d28b6d15"), None, None));
        assert_eq!(guid("bebd6a5e-1b14-4a57-a195-c772d28b6d15"), guid("{BEBD6A5E-1B14-4A57-A195-C772D28B6D15}"));
        assert!(guid("bebd6a5e-1b14-4a57-a195-c772d28b6d15").is_some() && guid("nothing").is_none());
    }
}
