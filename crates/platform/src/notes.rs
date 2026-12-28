//! The notifications in Windows' own list, with the user's permission. They are kept in memory only while shown.
use crate::events::{Event, post};
use crate::status::Cover;
use shell_core::{apps::App, code};
use std::collections::HashMap;
use std::sync::{Arc, mpsc::{Sender, channel}};
use windows::Foundation::{Size, TypedEventHandler};
use windows::UI::Notifications::{KnownNotificationBindings, Management::*, NotificationKinds, UserNotification};
use windows::Win32::System::{Com::*, WinRT::CreateStreamOverRandomAccessStream};
use windows::core::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note { pub id: u32, /** The app it came from, which a click opens. */ pub app: App, pub icon: Option<Arc<Cover>>, pub title: String, pub text: String, /** Seconds since 1970. */ pub at: i64, /** A sign-in code found in the text. */ pub code: Option<String> }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Notes {
    /// The user hasn't turned them on.
    #[default] Off,
    /// Windows doesn't let us read them.
    Denied,
    /// The newest first.
    On(Vec<Note>),
}

enum Ask { Watch(bool), Look, Minute, Remove(Vec<u32>) }

#[derive(Clone)]
pub struct Listener(Sender<Ask>);

/// Longer texts don't fit anyway.
const MOST: usize = 400;
/// Enough for icons at 200% scaling.
const ICON: u32 = 64;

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
    Ok(Note { id: n.Id()?, app: App::new(&show.DisplayName()?.to_string(), Some(&id), None), icon, title, text, at, code })
}

impl Listener {
    /// Start this once. The thread sleeps until something is asked.
    pub fn start() -> Self {
        let (tx, rx) = channel();
        let own = tx.clone();
        std::thread::Builder::new().name("notes".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut open, mut last): (Option<(UserNotificationListener, Option<i64>)>, _) = (None, Notes::Off);
            let mut icons = HashMap::new();
            while let Ok(a) = rx.recv() {
                match a {
                    Ask::Watch(on) => {
                        if let Some((l, Some(token))) = open.take() { let _ = l.RemoveNotificationChanged(token); }
                        icons.clear();
                        if on {
                            let t = own.clone();
                            // Only a packaged app is told about new ones. Otherwise we look once a minute, with the clock.
                            open = UserNotificationListener::Current().ok().map(|l| { let token = l.NotificationChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Ask::Look); Ok(()) })).ok(); (l, token) });
                        }
                    }
                    Ask::Look => {}
                    Ask::Minute => if open.as_ref().is_none_or(|o| o.1.is_some()) { continue },
                    // One that is gone already must not keep the others.
                    Ask::Remove(ids) => if let Some(o) = &open { for id in ids { let _ = o.0.RemoveNotification(id); } },
                }
                let now = match &open {
                    None => Notes::Off,
                    Some((l, _)) if l.GetAccessStatus() != Ok(UserNotificationListenerAccessStatus::Allowed) => Notes::Denied,
                    Some((l, _)) => match l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|r| r.join()) {
                        Ok(all) => { let mut v: Vec<Note> = all.into_iter().filter_map(|n| read(&n, &mut icons).ok()).collect(); v.sort_by_key(|n| std::cmp::Reverse((n.at, n.id))); Notes::On(v) }
                        Err(_) => Notes::Denied,
                    },
                };
                if now != last { post(Event::Notes(now.clone())); last = now }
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
    /// Sends three silent notifications and removes them at once, as "Clear all" does. Leaves all others alone.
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
        // One that doesn't exist comes first.
        ids.insert(0, u32::MAX);
        l.remove(ids);
        let left = next(|v| Some((ours(v).len(), v.len())));
        println!("{others} before, {} after", left.1);
        assert_eq!(left, (0, others - 3));
    }
}
