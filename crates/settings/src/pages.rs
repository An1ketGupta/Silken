//! What each page says, and what its controls do. Nothing here draws.
use platform::startup::Startup;
use shell_core::settings::{Edge, Engine, Mode, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { General, Dock, Bar, Launcher, Appearance, About }
pub const PAGES: [(Page, &str, &str); 6] = [
    (Page::General, "General", "\u{E713}"), (Page::Dock, "Dock", "\u{E75B}"), (Page::Bar, "Top bar", "\u{E737}"),
    (Page::Launcher, "Launcher", "\u{E721}"), (Page::Appearance, "Appearance", "\u{E790}"), (Page::About, "About", "\u{E946}"),
];

/// Questions asked the first time. `STEPS` is how many there are.
pub const STEPS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(Page), Dock, Bar, Launcher, ControlCenter, Overview, Edge(Edge), Size(f32), Magnify, AutoHide, Previews, AllMonitors, Playing, Mode(Mode), Accent(Option<&'static str>), Taskbar(bool),
    Files, Engine(Engine), Record, Forget, Startup, StartupApps, Setup, Exit, Next, Back, Skip,
}

pub enum Item {
    Title(&'static str),
    Text(String),
    /// Something the user needs to notice.
    Warning(String),
    Switch { label: &'static str, help: String, on: bool, disabled: bool, act: Act },
    Choice { label: &'static str, options: Vec<(&'static str, Act)>, chosen: usize },
    /// Like a choice, but shown as colours. The first one follows Windows.
    Colours { label: &'static str, options: Vec<(&'static str, Option<&'static str>)>, chosen: Option<usize> },
    Slider { label: &'static str, now: f32, min: f32, max: f32, step: f32 },
    Shortcut { label: &'static str, now: String, recording: bool },
    Buttons(Vec<(&'static str, Act)>),
}

pub const ACCENTS: [(&str, Option<&str>); 9] = [
    ("Same as Windows", None), ("Teal", Some("#0B7A75")), ("Blue", Some("#2563EB")), ("Violet", Some("#7C3AED")), ("Pink", Some("#DB2777")),
    ("Red", Some("#DC2626")), ("Orange", Some("#EA580C")), ("Green", Some("#15803D")), ("Grey", Some("#64748B")),
];

/// Everything the pages depend on.
pub struct Facts<'a> { pub set: &'a Settings, pub startup: Option<Startup>, pub recording: bool, pub problem: &'a str }

fn switch(label: &'static str, help: &str, on: bool, act: Act) -> Item { Item::Switch { label, help: help.into(), on, disabled: false, act } }
fn choice<T: PartialEq>(label: &'static str, now: T, all: Vec<(&'static str, T, Act)>) -> Item {
    Item::Choice { label, chosen: all.iter().position(|a| a.1 == now).unwrap_or(0), options: all.into_iter().map(|a| (a.0, a.2)).collect() }
}

impl Facts<'_> {
    fn pieces(&self) -> Vec<Item> {
        vec![
            switch("Dock", "Your apps, at an edge of the screen", self.set.dock.enabled, Act::Dock),
            switch("Top bar", "The app in front, what's playing, and status", self.set.bar.enabled, Act::Bar),
            switch("Launcher", "Search for apps and files, and calculate", self.set.launcher.enabled, Act::Launcher),
            switch("Control Center", "Wi-Fi, Bluetooth, brightness, volume and media", self.set.control_center.enabled, Act::ControlCenter),
            switch("Window overview", "All open windows at once. Press Ctrl+Alt+W", self.set.overview.enabled, Act::Overview),
        ]
    }
    fn startup(&self) -> Item {
        let blocked = self.startup == Some(Startup::Blocked);
        let help = if blocked { "Turned off in Windows Settings. You can turn it back on there, under Startup apps." } else { "Open when you sign in to this PC" };
        Item::Switch { label: "Start with Windows", help: help.into(), on: self.startup == Some(Startup::On), disabled: blocked || self.startup.is_none(), act: Act::Startup }
    }
    fn shortcut(&self) -> Vec<Item> {
        let mut v = vec![Item::Shortcut { label: "Shortcut to open it", now: self.set.launcher.shortcut.clone(), recording: self.recording }];
        if !self.problem.is_empty() { v.push(Item::Warning(self.problem.into())) }
        v
    }

    pub fn page(&self, p: Page) -> Vec<Item> {
        let (s, mut v) = (self.set, vec![]);
        match p {
            Page::General => {
                v.push(Item::Title("General"));
                v.extend(self.pieces());
                v.push(switch("Auto-hide the Windows taskbar", "Exiting puts it back the way it was", s.hide_taskbar, Act::Taskbar(!s.hide_taskbar)));
                v.push(self.startup());
                v.push(Item::Buttons(vec![("Startup apps in Windows", Act::StartupApps)]));
            }
            Page::Dock => {
                let d = &s.dock;
                v.push(Item::Title("Dock"));
                v.push(choice("Position", d.edge, vec![("Left", Edge::Left, Act::Edge(Edge::Left)), ("Bottom", Edge::Bottom, Act::Edge(Edge::Bottom)), ("Right", Edge::Right, Act::Edge(Edge::Right))]));
                v.push(Item::Slider { label: "Icon size", now: d.size, min: 32., max: 72., step: 4. });
                v.push(switch("Magnification", "Icons grow under the pointer", d.magnify, Act::Magnify));
                v.push(switch("Hide automatically", "Slides away until the pointer reaches the edge", d.auto_hide, Act::AutoHide));
                v.push(switch("Window previews", "Shown while the pointer rests on an icon", d.previews, Act::Previews));
                v.push(Item::Text("Press Ctrl+Alt+D to use the dock from the keyboard.".into()));
            }
            Page::Bar => {
                v.push(Item::Title("Top bar"));
                v.push(switch("Show what's playing", "Click it to pause or play", s.bar.now_playing, Act::Playing));
                v.push(switch("Show on all monitors", "Otherwise only on the main one", s.bar.all_monitors, Act::AllMonitors));
                v.push(Item::Text("Press Ctrl+Alt+B to use the bar from the keyboard.".into()));
                if s.control_center.enabled { v.push(Item::Text("Click the network, volume or battery for the Control Center, or press Ctrl+Alt+C.".into())) }
            }
            Page::Launcher => {
                v.push(Item::Title("Launcher"));
                v.extend(self.shortcut());
                v.push(switch("Find files", "Uses the Windows search index on this PC", s.launcher.files, Act::Files));
                v.push(choice("Search the web with", s.launcher.engine, vec![("Google", Engine::Google, Act::Engine(Engine::Google)), ("Bing", Engine::Bing, Act::Engine(Engine::Bing)), ("DuckDuckGo", Engine::DuckDuckGo, Act::Engine(Engine::DuckDuckGo))]));
                v.push(Item::Text("Nothing you type is sent anywhere until you choose a web search. The launcher remembers what you open, only on this PC, to put favourites first.".into()));
                v.push(Item::Buttons(vec![("Clear what it remembers", Act::Forget)]));
            }
            Page::Appearance => {
                v.push(Item::Title("Appearance"));
                v.push(choice("Colours", s.mode, vec![("Same as Windows", Mode::Auto, Act::Mode(Mode::Auto)), ("Light", Mode::Light, Act::Mode(Mode::Light)), ("Dark", Mode::Dark, Act::Mode(Mode::Dark))]));
                v.push(Item::Colours { label: "Accent", options: ACCENTS.to_vec(), chosen: ACCENTS.iter().position(|a| a.1.map(str::to_lowercase) == s.accent.as_deref().map(str::to_lowercase)) });
                v.push(Item::Text("Transparency, animations and contrast follow your choices in Windows.".into()));
            }
            Page::About => {
                v.push(Item::Title("About"));
                v.push(Item::Text(format!("Shell Layer {}", env!("CARGO_PKG_VERSION"))));
                v.push(Item::Text("Runs on top of Windows and replaces none of its files. Exiting removes everything from the screen and restores the taskbar.".into()));
                v.push(Item::Buttons(vec![("Run setup again", Act::Setup), ("Exit Shell Layer", Act::Exit)]));
            }
        }
        v
    }

    pub fn step(&self, n: usize) -> Vec<Item> {
        let mut v = match n {
            0 => vec![Item::Title("Welcome"), Item::Text("The dock and the top bar are already on your screen. Try them now if you like.".into()), Item::Text("Four short questions follow. You can skip them, and change everything later in Settings.".into())],
            1 => { let mut v = vec![Item::Title("What would you like to use?")]; v.extend(self.pieces()); v }
            2 => vec![
                Item::Title("Set the Windows taskbar to auto-hide?"),
                Item::Text("It then leaves the screen edge free and slides in when the pointer touches that edge. Exiting Shell Layer puts it back the way it was.".into()),
                choice("Taskbar", self.set.hide_taskbar, vec![("Yes, auto-hide it", true, Act::Taskbar(true)), ("Keep it visible", false, Act::Taskbar(false))]),
            ],
            3 => { let mut v = vec![Item::Title("Open the launcher with a shortcut"), Item::Text("Choose the box, then press the keys you want.".into())]; v.extend(self.shortcut()); v }
            _ => vec![Item::Title("Start with Windows?"), self.startup(), Item::Text("That's everything. Settings is in the menu at the left of the top bar, and in the dock's own menu.".into())],
        };
        v.push(Item::Buttons(match n { 0 => vec![("Skip", Act::Skip), ("Start", Act::Next)], n if n + 1 == STEPS => vec![("Back", Act::Back), ("Done", Act::Next)], _ => vec![("Skip", Act::Skip), ("Back", Act::Back), ("Next", Act::Next)] }));
        v
    }
}

/// Makes the change, if this act is about a setting. Returns whether it was.
pub fn apply(s: &mut Settings, a: Act) -> bool {
    match a {
        Act::Dock => s.dock.enabled ^= true,
        Act::Bar => s.bar.enabled ^= true,
        Act::Launcher => s.launcher.enabled ^= true,
        Act::ControlCenter => s.control_center.enabled ^= true,
        Act::Overview => s.overview.enabled ^= true,
        Act::Edge(e) => s.dock.edge = e,
        Act::Size(n) => s.dock.size = n,
        Act::Magnify => s.dock.magnify ^= true,
        Act::AutoHide => s.dock.auto_hide ^= true,
        Act::Previews => s.dock.previews ^= true,
        Act::AllMonitors => s.bar.all_monitors ^= true,
        Act::Playing => s.bar.now_playing ^= true,
        Act::Mode(m) => s.mode = m,
        Act::Accent(c) => s.accent = c.map(Into::into),
        Act::Taskbar(on) => s.hide_taskbar = on,
        Act::Files => s.launcher.files ^= true,
        Act::Engine(e) => s.launcher.engine = e,
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::settings::parse_color;
    fn acts(v: &[Item]) -> Vec<Act> {
        v.iter().flat_map(|i| match i {
            Item::Switch { act, .. } => vec![*act],
            Item::Choice { options, .. } | Item::Buttons(options) => options.iter().map(|o| o.1).collect(),
            Item::Colours { options, .. } => options.iter().map(|o| Act::Accent(o.1)).collect(),
            Item::Shortcut { .. } => vec![Act::Record],
            _ => vec![],
        }).collect()
    }
    #[test]
    fn every_control_changes_something() {
        let mut base = Settings { accent: Some("#010203".into()), ..Settings::default() };
        // A choice that is already made changes nothing, so start from other values.
        (base.dock.edge, base.mode, base.launcher.engine) = (Edge::Left, Mode::Light, Engine::Bing);
        let f = Facts { set: &base, startup: Some(Startup::Off), recording: false, problem: "" };
        let chosen = [Act::Edge(Edge::Left), Act::Mode(Mode::Light), Act::Engine(Engine::Bing), Act::Taskbar(false)];
        for v in PAGES.iter().map(|p| f.page(p.0)).chain((0..STEPS).map(|n| f.step(n))) {
            assert!(matches!(v[0], Item::Title(_)));
            for a in acts(&v) {
                let mut s = base.clone();
                if apply(&mut s, a) { assert_eq!(s != base, !chosen.contains(&a), "{a:?}") }
            }
        }
    }
    #[test]
    fn setup_can_always_be_left_and_asks_before_touching_the_taskbar() {
        let s = Settings::default();
        let f = Facts { set: &s, startup: None, recording: false, problem: "" };
        for n in 0..STEPS { let a = acts(&f.step(n)); assert!(a.contains(&Act::Next) && (a.contains(&Act::Skip) || n + 1 == STEPS)) }
        assert!(!s.hide_taskbar && matches!(&f.step(2)[2], Item::Choice { chosen: 1, .. }));
    }
    #[test]
    fn accents_are_real_colours() { for a in &ACCENTS[1..] { assert!(parse_color(a.1.unwrap()).is_some()) } }
}
