//! The notifications in Windows' own list, with the user's permission. They are kept in memory only while shown.
use crate::events::{Event, post};
use crate::status::Cover;
use crate::toasts::{self, Changes, Known};
use shell_core::{apps::App, code, toast::{Button, Offer}};
use std::collections::HashMap;
use std::sync::{Arc, mpsc::{Sender, channel}};
use windows::Foundation::{Size, TypedEventHandler};
use windows::UI::Notifications::{KnownNotificationBindings, Management::*, NotificationKinds, UserNotification};
use windows::Win32::System::{Com::*, WinRT::CreateStreamOverRandomAccessStream};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note { pub id: u32, /** The app it came from, which a click opens. */ pub app: App, pub icon: Option<Arc<Cover>>, pub title: String, pub text: String, /** Seconds since 1970. */ pub at: i64, /** A sign-in code found in the text. */ pub code: Option<String>, /** Its buttons, and a box for an answer. */ pub offer: Arc<Offer> }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Notes {
    /// The user hasn't turned them on.
    #[default] Off,
    /// Windows doesn't let us read them.
    Denied,
    /// The newest first.
    On(Vec<Note>),
}

enum Ask { Watch(bool), Look, /** Windows wrote to the file with its list. */ Written, Minute, /** What the shortcuts in Start say. */ Ears(HashMap<String, GUID>), Remove(Vec<u32>), /** A button of one of them, and what was written. */ Press(u32, App, Button, Vec<(String, String)>) }

#[derive(Clone)]
pub struct Listener(Sender<Ask>);

/// Longer texts don't fit anyway.
const MOST: usize = 400;
/// Enough for icons at 200% scaling.
const ICON: u32 = 64;
/// Only one that came within this many seconds is new.
const NEW: i64 = 90;

fn read(n: &UserNotification, icons: &mut HashMap<String, Option<Arc<Cover>>>) -> Result<Note> {
    let info = n.AppInfo()?;
    let show = info.DisplayInfo()?;
    let id = info.AppUserModelId()?.to_string();
    let icon = icons.entry(id.clone()).or_insert_with(|| {
        let get = || -> Result<Vec<u8>> { let s = show.GetLogo(Size { Width: ICON as f32, Height: ICON as f32 })?.OpenReadAsync()?.join()?; crate::picture::decode(&unsafe { CreateStreamOverRandomAccessStream::<_, IStream>(&s)? }, (ICON, ICON)) };
        get().ok().map(|pixels| Arc::new(Cover { size: (ICON, ICON), pixels }))
    }).clone();
    let clean = |s: HSTRING| s.to_string().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MOST).collect::<String>();
    let mut words = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok()).map(clean).filter(|t| !t.is_empty());
    let title = words.next().unwrap_or_default();
    let text = words.collect::<Vec<_>>().join(" ");
    let code = code::find(&format!("{title} {text}"));
    // Windows counts in tenths of a microsecond since 1601.
    let at = n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600;
    Ok(Note { id: n.Id()?, app: App::new(&show.DisplayName()?.to_string(), Some(&id), None), icon, title, text, at, code, offer: Arc::default() })
}

/// The latest one that wasn't there before. What was there when we started to look isn't new.
fn newest<'a>(old: &Notes, new: &'a Notes, now: i64) -> Option<&'a Note> {
    let (Notes::On(old), Notes::On(new)) = (old, new) else { return None };
    new.iter().find(|n| now - n.at < NEW && !old.iter().any(|o| o.id == n.id))
}

/// The list without these, which the user has just removed. None if that changes nothing.
fn without(all: &Notes, ids: &[u32]) -> Option<Notes> {
    let Notes::On(v) = all else { return None };
    let left: Vec<Note> = v.iter().filter(|n| !ids.contains(&n.id)).cloned().collect();
    (left.len() < v.len()).then_some(Notes::On(left))
}

/// What the user did goes before everything else that waits, however much that is.
fn sort(asked: &mut [Ask]) { asked.sort_by_key(|a| !matches!(a, Ask::Remove(_) | Ask::Press(..))) }

impl Listener {
    /// Start this once. The thread sleeps until something is asked.
    pub fn start() -> Self {
        let (tx, rx) = channel();
        let own = tx.clone();
        std::thread::Builder::new().name("notes".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut open, mut last): (Option<(UserNotificationListener, Option<i64>)>, _) = (None, Notes::Off);
            let (mut icons, mut known) = (HashMap::new(), Known::default());
            // Outside a package Windows doesn't tell us about new ones, but the file with its list changes. It also does
            // whenever we ask for the list, so `mark` says what was in it the last time.
            let (mut changes, mut mark): (Option<Changes>, _) = (None, None);
            // Removed by the user. Should Windows still list one for a moment, it isn't new.
            let mut removed: Vec<u32> = vec![];
            while let Ok(first) = rx.recv() {
                // One look answers all that wait for one.
                let mut asked: Vec<Ask> = std::iter::once(first).chain(rx.try_iter()).collect();
                sort(&mut asked);
                let mut look = false;
                for a in asked {
                    match a {
                        Ask::Watch(on) => {
                            if let Some((l, Some(token))) = open.take() { let _ = l.RemoveNotificationChanged(token); }
                            (known, changes, mark) = (Known::default(), None, None);
                            icons.clear();
                            if on {
                                let t = own.clone();
                                open = UserNotificationListener::Current().ok().map(|l| { let token = l.NotificationChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Ask::Look); Ok(()) })).ok(); (l, token) });
                                if open.is_some() { changes = Changes::watch(own.clone(), || Ask::Written) }
                            }
                            look = true;
                        }
                        Ask::Look => look = true,
                        // If it can't be read, the clock has us look.
                        Ask::Written => look |= { let now = toasts::mark(); now.is_some() && now != mark },
                        // Only if nothing else tells us.
                        Ask::Minute => look |= open.as_ref().is_some_and(|o| o.1.is_none()) && (changes.is_none() || mark.is_none()),
                        Ask::Ears(links) => look |= known.found(links),
                        Ask::Remove(ids) => if let Some(o) = &open {
                            // They leave the screen at once. If Windows keeps one, the look brings it back.
                            if let Some(left) = without(&last, &ids) { post(Event::Notes(left.clone())); last = left }
                            // One that is gone already must not keep the others.
                            for id in &ids { let _ = o.0.RemoveNotification(*id); }
                            removed.extend(ids);
                            look = true;
                        },
                        Ask::Press(id, app, button, given) => {
                            let Some(aumid) = app.aumid else { post(Event::Told(id, false)); continue };
                            let ear = known.ear(&aumid);
                            // Windows may have to start the app first.
                            let done = std::thread::Builder::new().name("press".into()).spawn(move || {
                                unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                                post(Event::Told(id, toasts::tell(ear, &aumid, &button, &given)));
                            });
                            if done.is_err() { post(Event::Told(id, false)) }
                        }
                    }
                }
                if !look { continue }
                // Before the look, so nothing that comes during it is missed.
                if changes.is_some() { mark = toasts::mark() }
                let now = match &open {
                    None => Notes::Off,
                    Some((l, _)) if l.GetAccessStatus() != Ok(UserNotificationListenerAccessStatus::Allowed) => Notes::Denied,
                    Some((l, _)) => match l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|r| r.join()) {
                        Ok(all) => {
                            let mut v: Vec<Note> = all.into_iter().filter_map(|n| read(&n, &mut icons).ok()).collect();
                            if known.learn(&v.iter().filter_map(|n| Some((n.id, n.app.aumid.clone()?))).collect::<Vec<_>>()) { known.seek(own.clone(), Ask::Ears) }
                            for n in &mut v { n.offer = known.offer(n.id) }
                            v.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
                            Notes::On(v)
                        }
                        Err(_) => Notes::Denied,
                    },
                };
                #[cfg(test)]
                LOOKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                removed.retain(|id| matches!(&now, Notes::On(v) if v.iter().any(|n| n.id == *id)));
                if now == last { continue }
                let new = newest(&last, &now, crate::system::now_ms() / 1000).filter(|n| !removed.contains(&n.id) && n.app.aumid.as_ref().is_none_or(|a| known.may_pop(a))).cloned();
                post(Event::Notes(now.clone()));
                if let Some(n) = new && toasts::room() { post(Event::Arrived(n, !toasts::quiet())) }
                last = now;
            }
        }).expect("start notes thread");
        Self(tx)
    }
    /// Starts or stops reading them, with the permission there is.
    pub fn watch(&self, on: bool) { let _ = self.0.send(Ask::Watch(on)); }
    /// Asks the user for permission if Windows wants that, then starts. Windows shows its question only from the UI thread.
    pub fn ask(&self) {
        let t = self.0.clone();
        let asked = UserNotificationListener::Current().and_then(|l| l.RequestAccessAsync()).and_then(|r| r.when(move |_| { let _ = t.send(Ask::Watch(true)); }));
        if asked.is_err() { self.watch(true) }
    }
    pub fn look(&self) { let _ = self.0.send(Ask::Look); }
    /// Call once a minute, with the clock.
    pub fn minute(&self) { let _ = self.0.send(Ask::Minute); }
    /// Also takes them out of Windows' own list. To clear it, name them all: `ClearNotifications` left them there, and would
    /// also remove one that came in unseen.
    pub fn remove(&self, ids: Vec<u32>) { let _ = self.0.send(Ask::Remove(ids)); }
    /// Hands a press, and what is in the boxes, to the app that sent the notification. [`Event::Told`] says how that went.
    pub fn press(&self, n: &Note, b: &Button, given: Vec<(String, String)>) {
        // The user has just clicked here, so whoever answers may come to the front.
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
        let _ = self.0.send(Ask::Press(n.id, n.app.clone(), b.clone(), given));
    }
}

#[cfg(test)]
static LOOKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_the_user_removes_goes_first_and_at_once() {
        let mut asked = vec![Ask::Written, Ask::Look, Ask::Remove(vec![1]), Ask::Written, Ask::Remove(vec![2])];
        sort(&mut asked);
        assert!(matches!(&asked[..], [Ask::Remove(a), Ask::Remove(b), Ask::Written, Ask::Look, Ask::Written] if a == &[1] && b == &[2]));
        let on = |ids: &[u32]| Notes::On(ids.iter().map(|id| Note { id: *id, ..Default::default() }).collect());
        assert_eq!(without(&on(&[1, 2, 3]), &[1, 3, 9]), Some(on(&[2])));
        assert_eq!([without(&on(&[1]), &[2]), without(&Notes::Off, &[1]), without(&Notes::Denied, &[1])], [None, None, None]);
    }
    #[test]
    fn only_a_fresh_one_is_new() {
        let n = |id, at| Note { id, at, ..Default::default() };
        let on = |v: &[(u32, i64)]| Notes::On(v.iter().map(|x| n(x.0, x.1)).collect());
        let ids = |a: &Notes, b: &Notes| newest(a, b, 1000).map(|n| n.id);
        assert_eq!(ids(&on(&[(1, 990)]), &on(&[(3, 999), (2, 998), (1, 990)])), Some(3));
        // One that Windows brings back from last week, one that went away, and the first look.
        assert_eq!([ids(&on(&[]), &on(&[(1, 100)])), ids(&on(&[(1, 990), (2, 995)]), &on(&[(1, 990)])), ids(&Notes::Off, &on(&[(1, 999)]))], [None; 3]);
    }
    /// What the notifications in the list offer. Prints only numbers, and the apps' ids.
    /// cargo test -p platform live_offers -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC's notifications"]
    fn live_offers() {
        let l = Listener::start();
        l.watch(true);
        let t = std::time::Instant::now();
        let mut lists = 0;
        while t.elapsed().as_secs() < 8 {
            while let Some(e) = crate::events::take() {
                let Event::Notes(Notes::On(v)) = e else { continue };
                lists += 1;
                println!("list {lists} after {:?}, {} in it", t.elapsed(), v.len());
                for n in v { println!("  {:?}: reply {}, buttons {}, opens {}", n.app.aumid.as_deref().unwrap_or(""), n.offer.reply.is_some(), n.offer.buttons.len(), n.offer.open.is_some()) }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!("{lists} lists in 8 seconds");
        for id in ["Brave", "Chrome", "MSEdge", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "MSTeams_8wekyb3d8bbwe!MSTeams", "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows", "TelegramMessengerLLP.TelegramDesktop_t4vj0pshhgkwm!Telegram", "Microsoft.VisualStudioCode"] { println!("{id} can be told: {}", crate::toasts::can_tell(id)) }
        println!("do not disturb: {}, room for a pop-up: {}", crate::toasts::quiet(), crate::toasts::room());
    }
    /// Says how many there are, never what is in them. cargo test -p platform live_notes -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC's notifications"]
    fn live_notes() {
        let l = Listener::start();
        l.watch(true);
        let t = std::time::Instant::now();
        while t.elapsed().as_secs() < 5 {
            while let Some(e) = crate::events::take() {
                if let Event::Notes(n) = e { match n { Notes::On(v) => println!("{} after {:?}, {} with an icon, {} with a code", v.len(), t.elapsed(), v.iter().filter(|n| n.icon.is_some()).count(), v.iter().filter(|n| n.code.is_some()).count()), n => println!("{n:?}") } return }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no answer")
    }
    /// Sends three silent notifications, watches them for a while and removes them, as "Clear all" does. Leaves all others alone.
    /// cargo test -p platform live_clear -- --ignored --nocapture
    #[test]
    #[ignore = "sends notifications"]
    fn live_clear() {
        use windows::{Data::Xml::Dom::XmlDocument, UI::Notifications::{ToastNotification, ToastNotificationManager}};
        // The next list for which this gives something.
        fn next<T>(want: impl Fn(&[Note]) -> Option<T>) -> T {
            let t = std::time::Instant::now();
            while t.elapsed().as_secs() < 5 {
                while let Some(e) = crate::events::take() { if let Event::Notes(Notes::On(v)) = e && let Some(x) = want(&v) { return x } }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("no such list")
        }
        let name = format!("Shell clear test {}", std::process::id());
        let ours = |v: &[Note]| v.iter().filter(|n| n.title == name).map(|n| n.id).collect::<Vec<_>>();
        let from = ToastNotificationManager::CreateToastNotifierWithId(h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe")).unwrap();
        for i in 0..3 {
            let xml = XmlDocument::new().unwrap();
            xml.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>{name}</text><text>{i}</text></binding></visual><audio silent=\"true\"/></toast>"))).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        let l = Listener::start();
        l.watch(true);
        let (mut ids, others) = next(|v| Some((ours(v), v.len())));
        assert_eq!(ids.len(), 3);
        // Asking for the list makes Windows write to its file. That must not have us ask again, and again.
        let looks = || LOOKS.load(std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_secs(3));
        let before = looks();
        std::thread::sleep(std::time::Duration::from_secs(5));
        let more = looks() - before;
        // One that doesn't exist comes first.
        ids.insert(0, u32::MAX);
        let began = std::time::Instant::now();
        l.remove(ids.clone());
        let left = next(|v| Some((ours(v).len(), v.len())));
        let shown = began.elapsed();
        // Windows' own list, too.
        let there = || toasts::mark().unwrap().iter().any(|m| ids.contains(&(m[0] as u32)));
        while there() && began.elapsed().as_secs() < 8 { std::thread::sleep(std::time::Duration::from_millis(20)) }
        println!("{others} before, {} after {shown:?}, gone in Windows after {:?}, {more} looks in 5 idle seconds", left.1, began.elapsed());
        assert_eq!(left, (0, others - 3));
        assert!(!there(), "Windows kept them");
        assert!(more <= 1, "it keeps asking");
    }
}
