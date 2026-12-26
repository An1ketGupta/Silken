//! Which apps are in the dock, and what clicking one does.
use serde::{Deserialize, Serialize};

/// Window handle as a plain number, so this crate stays independent of Windows.
pub type Handle = isize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// Stable identity used for grouping: the AppUserModelID, or else the executable path, in lower case.
    pub key: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
}

impl App {
    pub fn new(name: &str, aumid: Option<&str>, exe: Option<&str>) -> Self {
        Self { key: aumid.or(exe).unwrap_or(name).to_lowercase(), name: name.into(), aumid: aumid.map(Into::into), exe: exe.map(Into::into) }
    }
    /// Whether both are the same app, though one may be known only by its path.
    pub fn is(&self, o: &App) -> bool {
        self.key == o.key || matches!((&self.exe, &o.exe), (Some(a), Some(b)) if (self.aumid.is_none() || o.aumid.is_none()) && a.eq_ignore_ascii_case(b))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window { pub handle: Handle, pub title: String, pub app: App, pub minimized: bool }

/// An app with an icon beside the clock, which may run without a window. Parts of Windows can't be quit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Background { pub app: App, pub quits: bool }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item { pub app: App, pub pinned: bool, pub windows: Vec<Handle> }

/// Pinned apps in their order, then running apps in the order they appeared.
pub fn items(pins: &[App], windows: &[Window], previous: &[Item]) -> Vec<Item> {
    let mut out: Vec<Item> = pins.iter().map(|p| Item { app: p.clone(), pinned: true, windows: vec![] }).collect();
    // Keep unpinned apps where they were, so icons don't jump when focus changes.
    out.extend(previous.iter().filter(|i| !i.pinned && !pins.iter().any(|p| p.is(&i.app))).map(|i| Item { windows: vec![], ..i.clone() }));
    for w in windows {
        match out.iter_mut().find(|i| i.app.is(&w.app)) {
            Some(i) => i.windows.push(w.handle),
            None => out.push(Item { app: w.app.clone(), pinned: false, windows: vec![w.handle] }),
        }
    }
    out.retain(|i| i.pinned || !i.windows.is_empty());
    for i in &mut out { i.windows.sort() }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click { Launch, Focus(Handle), Minimize(Handle), Choose }

pub fn click(item: &Item, foreground: Handle) -> Click {
    match item.windows[..] {
        [] => Click::Launch,
        [w] if w == foreground => Click::Minimize(w),
        [w] => Click::Focus(w),
        _ => Click::Choose,
    }
}

/// Moves or adds `app` so it is pinned at `to`, counted among the other pins.
pub fn pin_at(pins: &mut Vec<App>, app: App, to: usize) {
    pins.retain(|p| p.key != app.key);
    let to = to.min(pins.len());
    pins.insert(to, app);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn exe(n: &str) -> App { App::new(n, None, Some(&format!("C:\\{n}.exe"))) }
    fn win(h: Handle, a: App) -> Window { Window { handle: h, title: String::new(), app: a, minimized: false } }

    #[test]
    fn groups_windows_under_their_app() {
        let r = items(&[exe("a"), exe("b")], &[win(3, exe("c")), win(2, exe("a")), win(1, exe("a"))], &[]);
        assert_eq!(r.iter().map(|i| (i.app.name.as_str(), i.pinned, i.windows.clone())).collect::<Vec<_>>(),
            [("a", true, vec![1, 2]), ("b", true, vec![]), ("c", false, vec![3])]);
    }
    #[test]
    fn unpinned_order_is_stable_when_focus_changes() {
        let a = items(&[], &[win(1, exe("a")), win(2, exe("b"))], &[]);
        let b = items(&[], &[win(2, exe("b")), win(1, exe("a"))], &a);
        assert_eq!(a, b);
    }
    #[test]
    fn closed_apps_leave_unless_pinned() {
        let a = items(&[exe("p")], &[win(1, exe("a"))], &[]);
        assert_eq!(items(&[exe("p")], &[], &a).len(), 1);
    }
    #[test]
    fn matches_pin_by_exe_when_one_side_has_no_id() {
        let pin = App::new("Chrome", None, Some("C:\\Chrome.exe"));
        let running = App::new("Chrome", Some("Chrome"), Some("c:\\chrome.exe"));
        assert_eq!(items(&[pin], &[win(1, running)], &[]).len(), 1);
    }
    #[test]
    fn web_apps_from_one_browser_stay_separate() {
        let a = App::new("Mail", Some("Chrome.mail"), Some("C:\\chrome.exe"));
        let b = App::new("Chat", Some("Chrome.chat"), Some("C:\\chrome.exe"));
        assert_eq!(items(&[], &[win(1, a), win(2, b)], &[]).len(), 2);
    }
    #[test]
    fn click_rules() {
        let mut i = Item { app: exe("a"), pinned: true, windows: vec![] };
        assert_eq!(click(&i, 9), Click::Launch);
        i.windows = vec![9];
        assert_eq!(click(&i, 9), Click::Minimize(9));
        assert_eq!(click(&i, 1), Click::Focus(9));
        i.windows = vec![8, 9];
        assert_eq!(click(&i, 9), Click::Choose);
    }
    #[test]
    fn pinning_moves_without_duplicates() {
        let mut p = vec![exe("a"), exe("b"), exe("c")];
        pin_at(&mut p, exe("a"), 2);
        assert_eq!(p.iter().map(|x| x.name.as_str()).collect::<String>(), "bca");
        pin_at(&mut p, exe("d"), 99);
        assert_eq!(p.len(), 4);
    }
}
