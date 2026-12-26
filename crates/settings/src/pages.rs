//! What each page says, and what its controls do. Nothing here draws.
use platform::startup::Startup;
use shell_core::edit::Line;
use shell_core::licence::{Stand, View};
use shell_core::product::{self, NAME, PRICE};
use shell_core::settings::{Edge, Engine, Hide, Mode, Settings, WALL_ACCENT, WINDOWS_ACCENT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { General, Dock, Bar, Launcher, Appearance, Licence, Privacy, About }
pub const PAGES: [(Page, &str, &str); 8] = [
    (Page::General, "General", "\u{E713}"), (Page::Dock, "Dock", "\u{E75B}"), (Page::Bar, "Top bar", "\u{E737}"),
    (Page::Launcher, "Launcher", "\u{E721}"), (Page::Appearance, "Appearance", "\u{E790}"),
    (Page::Licence, "Licence", "\u{E8D7}"), (Page::Privacy, "Privacy", "\u{E72E}"), (Page::About, "About", "\u{E946}"),
];

/// Questions asked the first time. `STEPS` is how many there are.
pub const STEPS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(Page), Dock, Bar, Launcher, ControlCenter, Notifications, Overview, StartPanel, StartFiles, Recent, Edge(Edge), Size(f32), Magnify, Hide(Hide), Previews, Tiles, Wallpaper, AllMonitors, Playing, Mode(Mode), Accent(Option<&'static str>), Taskbar(bool),
    Files, Engine(Engine), Record, Forget, Startup, StartupApps, TaskbarPage, /** Leaves safe mode. */ Normal, Setup, Exit, Next, Back, Skip,
    Field, Activate, Deactivate, CopyKey, Buy, CrashReports, EmailReport, CopyReport, DeleteReport, Licences, /** Opens a page of the website. */ Site(&'static str),
}

pub enum Item {
    Title(&'static str),
    Text(String),
    /// Something the user needs to notice.
    Warning(String),
    Switch { label: &'static str, help: String, on: bool, disabled: bool, act: Act },
    /// The look in light, in dark and as Windows does, as small pictures.
    Looks { label: &'static str, options: Vec<(&'static str, Act)>, chosen: usize },
    Choice { label: &'static str, options: Vec<(&'static str, Act)>, chosen: usize },
    /// Like a choice, but shown as colours. Those without a colour of their own are shown as words.
    Colours { label: &'static str, options: Vec<(&'static str, Option<&'static str>)>, chosen: Option<usize> },
    Slider { label: &'static str, now: f32, min: f32, max: f32, step: f32 },
    Shortcut { label: &'static str, now: String, recording: bool },
    Buttons(Vec<(&'static str, Act)>),
    /// A line to type in, with the button that uses it.
    Field { label: &'static str, hint: &'static str, line: Line, button: &'static str, act: Act },
    /// Something that changed by itself, so it is read out.
    News(&'static str),
    /// Text with its own line breaks.
    Report(String),
}

pub const ACCENTS: [(&str, Option<&str>); 11] = [
    ("Theme", None), ("Windows", Some(WINDOWS_ACCENT)), ("Wallpaper", Some(WALL_ACCENT)), ("Teal", Some("#0B7A75")), ("Blue", Some("#2563EB")), ("Violet", Some("#7C3AED")), ("Pink", Some("#DB2777")),
    ("Red", Some("#DC2626")), ("Orange", Some("#EA580C")), ("Green", Some("#15803D")), ("Grey", Some("#64748B")),
];

/// What the app knows and Settings only shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    /// Why the launcher's shortcut doesn't work, if it doesn't.
    pub problem: String,
    pub licence: View,
    /// Why the wallpaper can't be changed, if it can't.
    pub wall: Option<&'static str>,
    /// The Windows taskbar isn't at the bottom, the only place where it can hide.
    pub aside: bool,
    /// Windows brings its hidden taskbar up while an app flashes.
    pub flashes: bool,
    /// The key above Tab, which switches windows while Alt is held.
    pub above_tab: Option<char>,
    /// The app kept crashing, so nothing but Settings is running.
    pub safe: bool,
    /// What was noted at the last crash, if the user wants reports.
    pub report: Option<String>,
}

/// Everything the pages depend on.
pub struct Facts<'a> { pub set: &'a Settings, pub startup: Option<Startup>, pub recording: bool, pub known: &'a Known, pub line: &'a Line }

const ASIDE: &str = "Windows can only do this while its taskbar is at the bottom";
fn switch(label: &'static str, help: &str, on: bool, act: Act) -> Item { Item::Switch { label, help: help.into(), on, disabled: false, act } }
fn choice<T: PartialEq>(label: &'static str, now: T, all: Vec<(&'static str, T, Act)>) -> Item {
    Item::Choice { label, chosen: all.iter().position(|a| a.1 == now).unwrap_or(0), options: all.into_iter().map(|a| (a.0, a.2)).collect() }
}

impl Facts<'_> {
    fn pieces(&self) -> Vec<Item> {
        vec![
            switch("Dock", "Your apps, at an edge of the screen", self.set.dock.enabled, Act::Dock),
            switch("Top bar", "The app in front, what's playing, and status", self.set.bar.enabled, Act::Bar),
            switch("Start", if self.set.hide_taskbar { "All your apps. Open it with its button in the dock or with the Windows key" } else { "All your apps. Open it with its button in the dock" }, self.set.start.enabled, Act::StartPanel),
            switch("Launcher", "Search for apps and files, and calculate", self.set.launcher.enabled, Act::Launcher),
            switch("Control Center", "Wi-Fi, Bluetooth, sound, music and the calendar", self.set.control_center.enabled, Act::ControlCenter),
            switch("Window overview", &format!("All open windows at once. Press Ctrl+Alt+W{}", self.known.above_tab.map_or(String::new(), |k| format!(", or hold Alt and press {k}, the key above Tab"))), self.set.overview.enabled, Act::Overview),
        ]
    }
    fn look(&self) -> Item {
        let modes = [("Light", Mode::Light), ("Dark", Mode::Dark), ("Same as Windows", Mode::Auto)];
        Item::Looks { label: "Colours", chosen: modes.iter().position(|m| m.1 == self.set.mode).unwrap_or(2), options: modes.map(|m| (m.0, Act::Mode(m.1))).to_vec() }
    }
    fn accent(&self) -> Item { Item::Colours { label: "Accent", options: ACCENTS.to_vec(), chosen: ACCENTS.iter().position(|a| a.1.map(str::to_lowercase) == self.set.accent.as_deref().map(str::to_lowercase)) } }
    fn wallpaper(&self) -> Item {
        let (on, blocked) = (self.set.wallpaper, self.known.wall.filter(|_| !self.set.wallpaper));
        Item::Switch { label: "Use our wallpaper", help: blocked.unwrap_or("Yours is kept, and comes back when you turn this off or exit").into(), on, disabled: blocked.is_some(), act: Act::Wallpaper }
    }
    fn startup(&self) -> Item {
        let blocked = self.startup == Some(Startup::Blocked);
        let help = if blocked { "Turned off in Windows Settings. You can turn it back on there, under Startup apps." } else { "Open when you sign in to this PC" };
        Item::Switch { label: "Start with Windows", help: help.into(), on: self.startup == Some(Startup::On), disabled: blocked || self.startup.is_none(), act: Act::Startup }
    }
    fn shortcut(&self) -> Vec<Item> {
        let mut v = vec![Item::Shortcut { label: "Shortcut to open it", now: self.set.launcher.shortcut.clone(), recording: self.recording }];
        if !self.known.problem.is_empty() { v.push(Item::Warning(self.known.problem.clone())) }
        v
    }

    pub fn page(&self, p: Page) -> Vec<Item> {
        let (s, mut v) = (self.set, vec![]);
        match p {
            Page::General => {
                v.push(Item::Title("General"));
                if self.known.safe {
                    v.push(Item::Warning(format!("{NAME} stopped working three times in a row, so only Settings is open. Turn off what you suspect, then start it again.")));
                    v.push(Item::Buttons(vec![("Start normally", Act::Normal)]));
                }
                v.extend(self.pieces());
                let blocked = self.known.aside && !s.hide_taskbar;
                let help = if self.known.aside { ASIDE } else { "\"Show Windows taskbar\", in the menu of the Start button or of the top bar, brings it up. Exiting puts it back the way it was" };
                v.push(Item::Switch { label: "Hide the Windows taskbar", help: help.into(), on: s.hide_taskbar, disabled: blocked, act: Act::Taskbar(!s.hide_taskbar) });
                v.push(self.startup());
                let mut b = vec![("Startup apps in Windows", Act::StartupApps)];
                // Windows has no supported way for us to change this.
                if s.hide_taskbar && !self.known.aside && self.known.flashes {
                    v.push(Item::Text(format!("The hidden taskbar still comes up while an app wants attention.{} To keep it down, open the taskbar page, then Taskbar behaviours, and turn off \"Show flashing on taskbar apps\".", if s.dock.enabled { " The dock marks that app too." } else { "" })));
                    b.insert(0, ("Taskbar page in Windows", Act::TaskbarPage));
                }
                v.push(Item::Buttons(b));
            }
            Page::Dock => {
                let d = &s.dock;
                v.push(Item::Title("Dock"));
                v.push(choice("Position", d.edge, vec![("Left", Edge::Left, Act::Edge(Edge::Left)), ("Bottom", Edge::Bottom, Act::Edge(Edge::Bottom)), ("Right", Edge::Right, Act::Edge(Edge::Right))]));
                v.push(Item::Slider { label: "Icon size", now: d.size, min: 32., max: 72., step: 4. });
                v.push(switch("Magnification", "Icons grow under the pointer", d.magnify, Act::Magnify));
                v.push(choice("Hide the dock", d.hide, vec![("Never", Hide::Never, Act::Hide(Hide::Never)), ("When covered", Hide::Covered, Act::Hide(Hide::Covered)), ("Always", Hide::Always, Act::Hide(Hide::Always))]));
                v.push(switch("Window previews", "Shown while the pointer rests on an icon", d.previews, Act::Previews));
                v.push(Item::Text("Press Ctrl+Alt+D to use the dock from the keyboard.".into()));
            }
            Page::Bar => {
                v.push(Item::Title("Top bar"));
                v.push(switch("Show what's playing", "Click it for the music card", s.bar.now_playing, Act::Playing));
                v.push(switch("Show on all monitors", "Otherwise only on the main one", s.bar.all_monitors, Act::AllMonitors));
                if s.control_center.enabled { v.push(switch("Show notifications", "On the bar and below the clock. Windows asks you first. They are never stored or sent", s.control_center.notifications, Act::Notifications)) }
                v.push(Item::Text("Press Ctrl+Alt+B to use the bar from the keyboard.".into()));
                if s.control_center.enabled { v.push(Item::Text("Click the network, volume or battery for the Control Center, or press Ctrl+Alt+C. The clock opens the calendar.".into())) }
            }
            Page::Launcher => {
                v.push(Item::Title("Launcher"));
                v.extend(self.shortcut());
                v.push(switch("Find files", "Uses the Windows search index on this PC", s.launcher.files, Act::Files));
                v.push(switch("Show what you opened lately", "Before you type anything. Press Delete to take something off the list", s.launcher.recent, Act::Recent));
                if s.start.enabled { v.push(switch("Recent files in Start", "The ones Windows remembers. They stay on this PC", s.start.files, Act::StartFiles)) }
                v.push(choice("Search the web with", s.launcher.engine, vec![("Google", Engine::Google, Act::Engine(Engine::Google)), ("Bing", Engine::Bing, Act::Engine(Engine::Bing)), ("DuckDuckGo", Engine::DuckDuckGo, Act::Engine(Engine::DuckDuckGo))]));
                v.push(Item::Text("Nothing you type is sent anywhere until you choose a web search. The launcher remembers what you open, only on this PC, to list it and to put favourites first.".into()));
                v.push(Item::Buttons(vec![("Clear what it remembers", Act::Forget)]));
            }
            Page::Appearance => {
                v.push(Item::Title("Appearance"));
                v.extend([self.look(), self.accent(), self.wallpaper()]);
                v.push(switch("Matching icon tiles", "Puts every app icon in the dock on the same rounded tile", s.dock.tiles, Act::Tiles));
                v.push(Item::Text("Transparency, animations and contrast follow your choices in Windows.".into()));
            }
            Page::Licence => {
                v.push(Item::Title("Licence"));
                match self.known.licence.stand {
                    Stand::Test => v.push(Item::Text("This is a free test version. It has no time limit, and there is nothing to buy yet.".into())),
                    Stand::Paid => {
                        v.push(Item::Text(format!("This PC has a licence. Thank you! The key ends in {}", self.known.licence.key)));
                        v.push(Item::Text("To move it to another PC, copy the key, deactivate it here, and enter it there.".into()));
                        if self.known.licence.busy { v.push(Item::News(ASKING)) } else { v.push(Item::Buttons(vec![("Copy the key", Act::CopyKey), ("Deactivate on this PC", Act::Deactivate)])) }
                        self.message(&mut v);
                    }
                    stand => {
                        if let Stand::Trial(n) = stand { v.push(Item::Text(match n { 1 => "Today is the last day of your free trial.".into(), n => format!("Your free trial has {n} days left. Everything works until then.") })) }
                        v.push(Item::Text(offer()));
                        v.push(Item::Buttons(vec![("Buy a licence", Act::Buy)]));
                        self.key(&mut v);
                    }
                }
            }
            Page::Privacy => {
                v.push(Item::Title("Privacy"));
                v.push(Item::Text(format!("{NAME} doesn't record how you use it. It goes online only for your licence and for the web searches you choose. When it activates or checks a licence, the shop gets your key and a random name for this PC.")));
                v.push(switch("Crash reports", "After a crash, prepare a report for you to read. Nothing is sent unless you send it", s.crash_reports, Act::CrashReports));
                if let Some(r) = &self.known.report {
                    v.push(Item::Text("This was noted at the last crash:".into()));
                    v.push(Item::Report(r.clone()));
                    let mut b = vec![("Copy", Act::CopyReport), ("Delete", Act::DeleteReport)];
                    if product::support().is_some() { b.insert(0, ("Send by email", Act::EmailReport)) }
                    v.push(Item::Buttons(b));
                }
                if product::page("").is_some() { v.push(Item::Buttons(vec![("Privacy policy", Act::Site("privacy.html"))])) }
            }
            Page::About => {
                v.push(Item::Title("About"));
                v.push(Item::Text(format!("{NAME} {}", product::VERSION)));
                v.push(Item::Text("Runs on top of Windows and replaces none of its files. Exiting removes everything from the screen and restores the taskbar.".into()));
                v.push(Item::Buttons(vec![("Run setup again", Act::Setup), ("Exit", Act::Exit)]));
                let mut more = vec![("Open-source licences", Act::Licences)];
                if product::page("").is_some() { more.insert(0, ("Help", Act::Site("help.html"))) }
                v.push(Item::Buttons(more));
            }
        }
        v
    }

    /// Where a key is entered.
    fn key(&self, v: &mut Vec<Item>) {
        v.push(Item::Field { label: "Licence key", hint: "Paste the key from your email", line: self.line.clone(), button: "Activate", act: Act::Activate });
        if self.known.licence.busy { v.push(Item::News(ASKING)) }
        self.message(v);
    }
    fn message(&self, v: &mut Vec<Item>) { if !self.known.licence.message.is_empty() { v.push(Item::Warning(self.known.licence.message.clone())) } }

    /// The only window left once the trial is over.
    pub fn ended(&self) -> Vec<Item> {
        let refunded = self.known.licence.stand == Stand::Withdrawn;
        let mut v = vec![Item::Title(if refunded { "Your licence has ended" } else { "Your free trial is over" })];
        let why = if refunded { "The shop says that this licence was refunded or turned off. If that is wrong, write to support." } else { "Thank you for trying it." };
        v.push(Item::Text(format!("{why} {NAME} has left the screen and your taskbar is back as it was. Your settings are kept.")));
        v.push(Item::Text(offer()));
        self.key(&mut v);
        v.push(Item::Buttons(vec![("Quit", Act::Exit), ("Buy a licence", Act::Buy)]));
        v
    }

    pub fn step(&self, n: usize) -> Vec<Item> {
        let mut v = match n {
            0 => vec![Item::Title("Welcome"), Item::Text("The dock and the top bar are already on your screen. Try them now if you like.".into()), Item::Text("Five short questions follow. You can skip them, and change everything later in Settings.".into())],
            1 => vec![Item::Title("Choose your look"), Item::Text("You can change it at any time in Settings.".into()), self.look(), self.accent(), self.wallpaper()],
            2 => { let mut v = vec![Item::Title("What would you like to use?")]; v.extend(self.pieces()); v }
            3 => vec![
                Item::Title("Hide the Windows taskbar?"),
                Item::Text(format!("It no longer slides in at the screen edge.{} To see the taskbar, choose \"Show Windows taskbar\" in the menu of the Start button or of the top bar. Exiting puts it back the way it was.", if self.set.start.enabled { " The Windows key opens our Start instead of Windows' own." } else { "" })),
                choice("Taskbar", self.set.hide_taskbar, vec![("Yes, hide it", true, Act::Taskbar(true)), ("Keep it visible", false, Act::Taskbar(false))]),
            ],
            4 => { let mut v = vec![Item::Title("Open the launcher with a shortcut"), Item::Text("Choose the box, then press the keys you want.".into())]; v.extend(self.shortcut()); v }
            _ => vec![Item::Title("Start with Windows?"), self.startup(), Item::Text("That's everything. Settings is in the menu at the left of the top bar, and in the dock's own menu.".into())],
        };
        v.push(Item::Buttons(match n { 0 => vec![("Skip", Act::Skip), ("Start", Act::Next)], n if n + 1 == STEPS => vec![("Back", Act::Back), ("Done", Act::Next)], _ => vec![("Skip", Act::Skip), ("Back", Act::Back), ("Next", Act::Next)] }));
        v
    }
}

fn offer() -> String { format!("A licence costs {PRICE} once, for one PC, and includes all future updates.") }
pub const ASKING: &str = "Asking the shop…";

/// Makes the change, if this act is about a setting. Returns whether it was.
pub fn apply(s: &mut Settings, a: Act) -> bool {
    match a {
        Act::Dock => s.dock.enabled ^= true,
        Act::Bar => s.bar.enabled ^= true,
        Act::Launcher => s.launcher.enabled ^= true,
        Act::ControlCenter => s.control_center.enabled ^= true,
        Act::Notifications => s.control_center.notifications ^= true,
        Act::StartPanel => s.start.enabled ^= true,
        Act::StartFiles => s.start.files ^= true,
        Act::Recent => s.launcher.recent ^= true,
        Act::Overview => s.overview.enabled ^= true,
        Act::Edge(e) => s.dock.edge = e,
        Act::Size(n) => s.dock.size = n,
        Act::Magnify => s.dock.magnify ^= true,
        Act::Hide(h) => s.dock.hide = h,
        Act::Tiles => s.dock.tiles ^= true,
        Act::Wallpaper => s.wallpaper ^= true,
        Act::Previews => s.dock.previews ^= true,
        Act::AllMonitors => s.bar.all_monitors ^= true,
        Act::Playing => s.bar.now_playing ^= true,
        Act::Mode(m) => s.mode = m,
        Act::Accent(c) => s.accent = c.map(Into::into),
        Act::Taskbar(on) => s.hide_taskbar = on,
        Act::CrashReports => s.crash_reports ^= true,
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
            Item::Choice { options, .. } | Item::Looks { options, .. } | Item::Buttons(options) => options.iter().map(|o| o.1).collect(),
            Item::Colours { options, .. } => options.iter().map(|o| Act::Accent(o.1)).collect(),
            Item::Shortcut { .. } => vec![Act::Record],
            Item::Field { act, .. } => vec![Act::Field, *act],
            _ => vec![],
        }).collect()
    }
    #[test]
    fn every_control_changes_something() {
        let mut base = Settings { accent: Some("#010203".into()), ..Settings::default() };
        // A choice that is already made changes nothing, so start from other values.
        (base.dock.edge, base.mode, base.launcher.engine) = (Edge::Left, Mode::Light, Engine::Bing);
        let (known, line) = (Known::default(), Line::default());
        let f = Facts { set: &base, startup: Some(Startup::Off), recording: false, known: &known, line: &line };
        let chosen = [Act::Edge(Edge::Left), Act::Mode(Mode::Light), Act::Engine(Engine::Bing), Act::Taskbar(false), Act::Hide(Hide::Never)];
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
        let (known, line) = (Known::default(), Line::default());
        let f = Facts { set: &s, startup: None, recording: false, known: &known, line: &line };
        for n in 0..STEPS { let a = acts(&f.step(n)); assert!(a.contains(&Act::Next) && (a.contains(&Act::Skip) || n + 1 == STEPS)) }
        assert!(!s.hide_taskbar && matches!(&f.step(3)[2], Item::Choice { chosen: 1, .. }));
    }
    #[test]
    fn each_state_of_the_licence_offers_what_makes_sense() {
        let (s, line) = (Settings::default(), Line::default());
        let page = |stand, busy, message: &str| {
            let known = Known { licence: View { stand, busy, message: message.into(), key: "…c38f43".into() }, ..Known::default() };
            let f = Facts { set: &s, startup: None, recording: false, known: &known, line: &line };
            if stand.ended() { acts(&f.ended()) } else { acts(&f.page(Page::Licence)) }
        };
        assert_eq!(page(Stand::Test, false, ""), []);
        assert_eq!(page(Stand::Trial(3), false, ""), [Act::Buy, Act::Field, Act::Activate]);
        assert_eq!(page(Stand::Paid, false, ""), [Act::CopyKey, Act::Deactivate]);
        // Nothing can be pressed twice while the shop is thinking.
        assert_eq!(page(Stand::Paid, true, ""), []);
        for over in [Stand::TrialOver, Stand::Withdrawn] { assert_eq!(page(over, false, "No"), [Act::Field, Act::Activate, Act::Exit, Act::Buy]) }
    }
    #[test]
    fn safe_mode_offers_a_way_out() {
        let (s, line) = (Settings::default(), Line::default());
        let offers = |safe| { let known = Known { safe, ..Known::default() }; acts(&Facts { set: &s, startup: None, recording: false, known: &known, line: &line }.page(Page::General)).contains(&Act::Normal) };
        assert!(offers(true) && !offers(false));
    }
    #[test]
    fn a_report_is_shown_before_it_can_be_sent() {
        let (s, line) = (Settings::default(), Line::default());
        let known = Known { report: Some("Version 1\nfault".into()), ..Known::default() };
        let v = Facts { set: &s, startup: None, recording: false, known: &known, line: &line }.page(Page::Privacy);
        assert!(v.iter().any(|i| matches!(i, Item::Report(r) if r == "Version 1\nfault")) && acts(&v).contains(&Act::DeleteReport));
    }
    #[test]
    fn accents_are_real_colours() { for a in &ACCENTS[3..] { assert!(parse_color(a.1.unwrap()).is_some()) } }
}
