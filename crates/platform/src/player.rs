//! Going to the window that plays something, and in a browser to its tab.
//!
//! Windows says which app plays, but neither its window nor its tab. Both are found by the title of what plays. A tab
//! that isn't in front only shows up through UI Automation, which is asked for the names of the tabs and nothing else.
use crate::apps;
use shell_core::apps::Handle;
use shell_core::source::{fits, shows};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

/// Looking for a tab ends after this long.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How long an app that hangs may keep us, in milliseconds.
const ANSWER: u32 = 700;

/// Brings what plays to the front. `id` and `title` are those of [`crate::status::Media`].
/// On a thread of its own, as other apps have to answer.
pub fn show(id: &str, title: &str) {
    let (id, title) = (id.to_string(), title.to_string());
    let _ = std::thread::Builder::new().name("player".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        go(&id, &title);
        unsafe { CoUninitialize() }
    });
}

fn go(id: &str, title: &str) {
    let known = apps::by_id(id);
    let exe = known.clone().and_then(|a| apps::whole(a).exe);
    // Windows lists the ones in front first, and the sort leaves equal ones in that order.
    let mut all: Vec<_> = apps::reachable().into_iter().filter_map(|w| Some((fits(id, exe.as_deref(), &w.app)?, w))).collect();
    all.sort_by_key(|(fit, w)| (w.elsewhere, std::cmp::Reverse(*fit), w.on_top));
    let all: Vec<_> = all.into_iter().map(|w| w.1).collect();
    if let Some(w) = all.iter().find(|w| shows(&apps::title(w.handle), title)) { return apps::focus(w.handle) }
    if let Some((h, tab)) = Tabs::new().ok().and_then(|t| all.iter().find_map(|w| Some((w.handle, t.find(w.handle, title)?)))) {
        choose(&tab);
        return apps::focus(h);
    }
    // The title may be in no name, as in many players. Without a window, starting the app brings back the one that runs.
    match (all.first(), known) { (Some(w), _) => apps::focus(w.handle), (None, Some(a)) => { apps::launch(&a); } _ => {} }
}

struct Tabs { ui: IUIAutomation, every: IUIAutomationCondition, ask: IUIAutomationCacheRequest, until: Instant }
impl Tabs {
    fn new() -> Result<Self> {
        unsafe {
            let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            ui.SetConnectionTimeout(ANSWER)?;
            ui.SetTransactionTimeout(ANSWER)?;
            // Choosing a tab would first wait up to two seconds for the keyboard. We bring the window to the front ourselves.
            ui.SetAutoSetFocus(false)?;
            let ask = ui.CreateCacheRequest()?;
            ask.AddProperty(UIA_ControlTypePropertyId)?;
            ask.AddProperty(UIA_NamePropertyId)?;
            Ok(Self { every: ui.ControlViewCondition()?, ui: ui.cast()?, ask, until: Instant::now() + PATIENCE })
        }
    }
    /// The tab with this title.
    fn find(&self, h: Handle, title: &str) -> Option<IUIAutomationElement> { self.each(h, |e| unsafe { e.CachedName() }.is_ok_and(|n| shows(&n.to_string(), title))) }
    /// Goes through the tabs of a window until one is right. Never looks inside a page: it may be huge, may have tabs of
    /// its own, and is none of our business.
    fn each(&self, h: Handle, mut right: impl FnMut(&IUIAutomationElement) -> bool) -> Option<IUIAutomationElement> {
        unsafe {
            let mut next = std::collections::VecDeque::from([self.ui.ElementFromHandle(HWND(h as _)).ok()?]);
            while let Some(e) = next.pop_front() {
                if Instant::now() > self.until { return None }
                let Ok(all) = e.FindAllBuildCache(TreeScope_Children, &self.every, &self.ask) else { continue };
                for e in (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()) {
                    let Ok(kind) = e.CachedControlType() else { continue };
                    if kind == UIA_TabItemControlTypeId { if right(&e) { return Some(e) } }
                    else if ![UIA_DocumentControlTypeId, UIA_ButtonControlTypeId, UIA_EditControlTypeId, UIA_TextControlTypeId, UIA_ImageControlTypeId, UIA_MenuItemControlTypeId].contains(&kind) { next.push_back(e) }
                }
            }
        }
        None
    }
}

/// Brings a tab to the front of its window. Not every browser knows each of these ways.
fn choose(tab: &IUIAutomationElement) -> bool {
    unsafe {
        tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok()
            || tab.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()).is_ok()
            || tab.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.DoDefaultAction()).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::{StationsAndDesktops::*, Threading::*};

    /// Finds and chooses a tab in a browser with a new profile, on a desktop that nobody sees.
    /// Any browser of the Chromium family will do: cargo test -p platform live_tab -- --ignored --nocapture
    #[test]
    #[ignore = "starts a browser out of sight"]
    fn live_tab() {
        let exe = std::env::var("SHELL_BROWSER").unwrap_or(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".into());
        let dir = std::env::temp_dir().join(format!("shell-test-tabs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pages = ["Shell test song", "Shell test other"].map(|t| { let p = dir.join(format!("{t}.html")); std::fs::write(&p, format!("<title>{t} - Site</title><div role=tab>Shell test song</div>")).unwrap(); format!("\"{}\"", p.display()) });
        let args = format!("\"{exe}\" --user-data-dir=\"{}\" --no-first-run --no-default-browser-check --disable-sync --disable-background-networking {}", dir.join("profile").display(), pages.join(" "));
        std::thread::spawn(move || unsafe {
            let mut name = crate::wide(&format!("shell-test-{}", std::process::id()));
            let desk = CreateDesktopW(PCWSTR(name.as_ptr()), None, None, Default::default(), 0x1FF, None).unwrap();
            SetThreadDesktop(desk).unwrap();
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let (mut line, mut p) = (crate::wide(&args), PROCESS_INFORMATION::default());
            let how = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(name.as_mut_ptr()), ..Default::default() };
            CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, Default::default(), None, None, &how, &mut p).unwrap();
            let window = |title: &str| apps::reachable().into_iter().map(|w| w.handle).find(|h| shows(&apps::title(*h), title));
            let wait = |title: &str| { let t = Instant::now(); loop { let w = window(title); if w.is_some() || t.elapsed() > Duration::from_secs(15) { break w } std::thread::sleep(Duration::from_millis(100)) } };
            let done = std::panic::catch_unwind(|| {
                // One of them is in front, and the other is looked for.
                let h = wait("Shell test").expect("no window");
                std::thread::sleep(Duration::from_secs(2));
                let hidden = if shows(&apps::title(h), "Shell test song") { "Shell test other" } else { "Shell test song" };
                for title in [hidden, if hidden.ends_with("song") { "Shell test other" } else { "Shell test song" }] {
                    assert!(window(title).is_none(), "it is in front already");
                    let t = Instant::now();
                    let tabs = Tabs::new().unwrap();
                    let mut n = 0;
                    tabs.each(h, |_| { n += 1; false });
                    assert_eq!(n, 2, "only the browser's own tabs count");
                    let all = t.elapsed();
                    let tab = tabs.find(h, title).expect("no such tab");
                    assert!(choose(&tab));
                    assert!(t.elapsed() < Duration::from_millis(1500), "that took too long after a click");
                    println!("found {n} tabs in {all:.0?}, chosen after {:.0?}", t.elapsed());
                    assert!(wait(title).is_some(), "the tab didn't come to the front");
                }
                assert!(Tabs::new().unwrap().find(h, "Shell test nothing").is_none());
            });
            let _ = std::process::Command::new("taskkill").args(["/PID", &p.dwProcessId.to_string(), "/T", "/F"]).output();
            std::thread::sleep(Duration::from_secs(1));
            let _ = std::fs::remove_dir_all(&dir);
            done.unwrap();
        }).join().unwrap();
    }
}
