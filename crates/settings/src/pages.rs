//! What each page says, and what its controls do. Nothing here draws.
use platform::startup::Startup;
use shell_core::agents::{Agent, Link, Links};
use shell_core::ambient as rules;
use shell_core::product::{self, NAME};
use shell_core::toast::Pop;
use shell_core::settings::{Ambient, Edge, Engine, Friend, Hide, Layout, Mode, Settings, WALL_ACCENT, WINDOWS_ACCENT};
use ui::friend::FRIENDS;
use ui::themes::{LOOKS, find};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { General, Dock, Bar, Notch, Launcher, Ambient, Companion, Appearance, Privacy, About }
pub const PAGES: [(Page, &str, &str); 10] = [
    (Page::General, "General", "\u{E713}"), (Page::Dock, "Dock", "\u{E75B}"), (Page::Bar, "Top bar", "\u{E737}"), (Page::Notch, "Notch", "\u{E90E}"),
    (Page::Launcher, "Launcher", "\u{E721}"), (Page::Ambient, "Ambient mode", "\u{E7F4}"), (Page::Companion, "Companion", "\u{E76E}"), (Page::Appearance, "Appearance", "\u{E790}"),
    (Page::Privacy, "Privacy", "\u{E72E}"), (Page::About, "About", "\u{E946}"),
];

/// Questions asked the first time. `STEPS` is how many there are.
pub const STEPS: usize = 8;
/// The one about the dock and the top bar, which is left out if neither is used.
pub const PIECES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Go(Page), Dock, Bar, Launcher, ControlCenter, Notifications, Pop(Pop), Overview, StartPanel, StartFiles, Recent, Notch, NotchClips, NotchAgents, NotchCodex, NotchLimits, NotchSound, NotchShots, NotchDownloads, NotchShape(bool), NotchHover, NotchNews, NotchPrivate, Edge(Edge), Size(f32), Magnify, Hide(Hide), Previews, Tiles, BackgroundButton, Wallpaper, AllMonitors, BarHides, Playing, /** By its `id`. */ Theme(&'static str), Mode(Mode), Accent(Option<&'static str>), Taskbar(bool),
    Files, Everywhere, Engine(Engine), Record, Forget, Startup, StartupApps, TaskbarPage, /** Leaves safe mode. */ Normal, Setup, Exit, Next, Back, Skip,
    Ambient, AmbientAfter(u32), AmbientLayout(Layout), AmbientNight, AmbientPlugged, AmbientAwake, /** One of [`WIDGETS`]. */ Widget(usize), /** Shows the ambient screen. */ AmbientNow, /** The page in Windows that says when screens turn off. */ ScreenTimes,
    Companion, Who(Friend), Speaks, Stand(Option<f32>),
    CrashReports, EmailReport, CopyReport, DeleteReport, Licences, /** Opens the source code. */ Source, /** Opens a form on GitHub. */ Form(&'static str), /** Opens a page about the app. */ Read(&'static str), /** Opens the page with new versions. */ Releases, /** Puts everything back before Windows removes us. */ Uninstall,
}

/// What the ambient screen can show, besides the time.
pub const WIDGETS: [(&str, &str); 6] = [
    ("Battery", "How full it is and how long that lasts. The Board shows headphones and mice too"), ("Music", "What's playing"), ("Tasks", "The next ones on your list in the notch"),
    ("Calendar", "The month, on the Board"), ("Timer", "The focus timer or the stopwatch, while one runs"), ("Agents", "Whether Claude Code or Codex works, or waits for you. Turn them on under Notch"),
];
fn widget(a: &mut Ambient, n: usize) -> &mut bool { match n { 0 => &mut a.battery, 1 => &mut a.music, 2 => &mut a.tasks, 3 => &mut a.calendar, 4 => &mut a.timer, _ => &mut a.agents } }
/// Where the companion can be put without a mouse.
const PLACES: [(&str, Option<f32>); 4] = [("Left", Some(0.08)), ("Middle", Some(0.5)), ("Near the dock", None), ("Right", Some(0.92))];

pub enum Item {
    Title(&'static str),
    Text(String),
    /// Something the user needs to notice.
    Warning(String),
    Switch { label: &'static str, help: String, on: bool, disabled: bool, act: Act },
    /// Small pictures: themes, one of them in light, in dark and as Windows does, layouts, or companions.
    Looks { label: &'static str, options: Vec<(&'static str, Act)>, chosen: usize, columns: usize },
    Choice { label: &'static str, options: Vec<(&'static str, Act)>, chosen: usize },
    /// Like a choice, but shown as colours. Those without a colour of their own are shown as words.
    Colours { label: &'static str, options: Vec<(&'static str, Option<&'static str>)>, chosen: Option<usize> },
    Slider { label: &'static str, now: f32, min: f32, max: f32, step: f32 },
    Shortcut { label: &'static str, now: String, recording: bool },
    Buttons(Vec<(&'static str, Act)>),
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
    /// Why the wallpaper can't be changed, if it can't.
    pub wall: Option<&'static str>,
    /// The Windows taskbar isn't at the bottom, the only place where it can hide.
    pub aside: bool,
    /// Windows brings its hidden taskbar up while an app flashes.
    pub flashes: bool,
    /// How things stand with Claude Code and Codex.
    pub agents: Links,
    /// The key above Tab, which switches windows while Alt is held.
    pub above_tab: Option<char>,
    /// This copy is from the Microsoft Store, which updates it. It has no uninstaller of its own.
    pub store: bool,
    /// Windows turns the screens off after so many seconds.
    pub screens_off: Option<u32>, pub on_battery: bool,
    /// The app kept crashing, so nothing but Settings is running.
    pub safe: bool,
    /// What was noted at the last crash, if the user wants reports.
    pub report: Option<String>,
}

/// Everything the pages depend on.
pub struct Facts<'a> { pub set: &'a Settings, pub startup: Option<Startup>, pub recording: bool, pub known: &'a Known }

const ASIDE: &str = "Windows can only do this while its taskbar is at the bottom";
fn switch(label: &'static str, help: &str, on: bool, act: Act) -> Item { Item::Switch { label, help: help.into(), on, disabled: false, act } }
fn choice<T: PartialEq>(label: &'static str, now: T, all: Vec<(&'static str, T, Act)>) -> Item {
    Item::Choice { label, chosen: all.iter().position(|a| a.1 == now).unwrap_or(0), options: all.into_iter().map(|a| (a.0, a.2)).collect() }
}

/// Whether the first run asks this. There is nothing to choose for a dock and a bar that are off.
pub fn asks(s: &Settings, n: usize) -> bool { n != PIECES || s.dock.enabled || s.bar.enabled }

impl Facts<'_> {
    fn pieces(&self) -> Vec<Item> {
        vec![
            switch("Dock", "Your apps, at an edge of the screen", self.set.dock.enabled, Act::Dock),
            switch("Top bar", "The app in front, what's playing, and status", self.set.bar.enabled, Act::Bar),
            switch("Notch", "In the middle of the top edge: what's playing, files at hand, copied texts, a timer and coding agents. Hidden while there is nothing to show", self.set.notch.enabled, Act::Notch),
            switch("Start", if self.set.hide_taskbar { "All your apps. Open it with its button in the dock or with the Windows key" } else { "All your apps. Open it with its button in the dock" }, self.set.start.enabled, Act::StartPanel),
            switch("Launcher", "Search for apps and files, and calculate", self.set.launcher.enabled, Act::Launcher),
            switch("Control Center", "Wi-Fi, Bluetooth, sound, music and the calendar", self.set.control_center.enabled, Act::ControlCenter),
            switch("Window overview", &format!("All open windows at once. Press Ctrl+Alt+W{}", self.known.above_tab.map_or(String::new(), |k| format!(", or hold Alt and press {k}, the key above Tab"))), self.set.overview.enabled, Act::Overview),
        ]
    }
    fn edge(&self, label: &'static str) -> Item { choice(label, self.set.dock.edge, vec![("Left", Edge::Left, Act::Edge(Edge::Left)), ("Bottom", Edge::Bottom, Act::Edge(Edge::Bottom)), ("Right", Edge::Right, Act::Edge(Edge::Right))]) }
    fn hides(&self) -> Item { choice("Hide the dock", self.set.dock.hide, vec![("Never", Hide::Never, Act::Hide(Hide::Never)), ("When covered", Hide::Covered, Act::Hide(Hide::Covered)), ("Always", Hide::Always, Act::Hide(Hide::Always))]) }
    fn ambient(&self) -> Item { switch("Ambient mode", "While nobody uses the PC: a clock, your wallpaper and what you want to see at a glance", self.set.ambient.enabled, Act::Ambient) }
    fn companion(&self) -> Item { switch("Companion", "A small friend at the bottom of the screen that reacts to what you do", self.set.companion.enabled, Act::Companion) }
    fn theme(&self, columns: usize) -> Item {
        let now = find(&self.set.theme).id;
        Item::Looks { label: "Theme", chosen: LOOKS.iter().position(|l| l.id == now).unwrap_or(0), options: LOOKS.iter().map(|l| (l.name, Act::Theme(l.id))).collect(), columns }
    }
    fn look(&self) -> Item {
        let modes = [("Light", Mode::Light), ("Dark", Mode::Dark), ("Same as Windows", Mode::Auto)];
        Item::Looks { label: "Colours", chosen: modes.iter().position(|m| m.1 == self.set.mode).unwrap_or(2), options: modes.map(|m| (m.0, Act::Mode(m.1))).to_vec(), columns: 3 }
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
    /// The second thing that keeps the taskbar down. Windows has no supported way for us to change it, so the user is told how.
    fn flashing(&self) -> Vec<Item> {
        if self.known.aside { return vec![] }
        if !self.known.flashes { return vec![Item::Text("\"Show flashing on taskbar apps\" is off in Windows, so apps that want attention don't bring the hidden taskbar up either.".into())] }
        vec![
            Item::Text("If you hide it, do one more thing in Windows. Otherwise the taskbar still comes up while an app wants attention. Open the taskbar page, then Taskbar behaviours, and turn off \"Show flashing on taskbar apps\". Then come back here.".into()),
            Item::Buttons(vec![("Taskbar page in Windows", Act::TaskbarPage)]),
        ]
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
                v.extend([self.ambient(), self.companion()]);
                let blocked = self.known.aside && !s.hide_taskbar;
                let help = if self.known.aside { ASIDE } else if s.dock.enabled && s.dock.background { "The menu of the arrow in the dock brings it up. Exiting puts it back the way it was" } else { "\"Show Windows taskbar\", in the menu of the Start button or of the top bar, brings it up. Exiting puts it back the way it was" };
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
                v.push(self.edge("Position"));
                v.push(Item::Slider { label: "Icon size", now: d.size, min: 32., max: 72., step: 4. });
                v.push(switch("Magnification", "Icons grow under the pointer", d.magnify, Act::Magnify));
                v.push(self.hides());
                v.push(switch("Window previews", "Shown while the pointer rests on an icon", d.previews, Act::Previews));
                if s.hide_taskbar && !self.known.aside { v.push(switch("Button for background apps", "Lists the apps that have an icon on the hidden taskbar, and quits them", d.background, Act::BackgroundButton)) }
                v.push(Item::Text("Press Ctrl+Alt+D to use the dock from the keyboard.".into()));
            }
            Page::Bar => {
                v.push(Item::Title("Top bar"));
                v.push(switch("Hide it when it isn't used", "Apps get the whole screen. Rest the pointer at the top edge, and the bar slides in", s.bar.hide, Act::BarHides));
                v.push(switch("Show what's playing", if !s.notch.enabled { "Click it for the music card" } else if s.bar.all_monitors { "On the main monitor the notch shows it" } else { "The notch shows it at the moment" }, s.bar.now_playing, Act::Playing));
                v.push(switch("Show on all monitors", "Otherwise only on the main one", s.bar.all_monitors, Act::AllMonitors));
                if s.control_center.enabled { v.push(switch("Show notifications", "On the bar and below the clock. Windows asks you first. They are never stored or sent", s.control_center.notifications, Act::Notifications)) }
                if s.control_center.listens() {
                    v.push(choice("When one comes", s.control_center.pop, vec![("Pop up", Pop::Calm, Act::Pop(Pop::Calm)), ("Always pop up", Pop::Always, Act::Pop(Pop::Always)), ("Only on the bar", Pop::Never, Act::Pop(Pop::Never))]));
                    v.push(Item::Text("New ones pop up below the bar, unless \"Do not disturb\" is on in Windows. Windows shows its own at the bottom right as well. To see only ours, turn on \"Do not disturb\" and choose \"Always pop up\".".into()));
                }
                v.push(Item::Text("Press Ctrl+Alt+B to use the bar from the keyboard.".into()));
                if s.control_center.enabled { v.push(Item::Text("Click the network, volume or battery for the Control Center, or press Ctrl+Alt+C. The clock opens the calendar, and the pencil in the Control Center chooses its tiles.".into())) }
            }
            Page::Notch => {
                let n = &s.notch;
                v.push(Item::Title("Notch"));
                v.push(switch("Show the notch", "On the main monitor, instead of what's playing on the top bar. It is hidden until something plays, a timer runs or there is news", n.enabled, Act::Notch));
                if n.enabled {
                    v.push(choice("Shape", n.floating, vec![("Hanging from the edge", false, Act::NotchShape(false)), ("Floating", true, Act::NotchShape(true))]));
                    v.push(switch("Open under the pointer", "Otherwise it opens with a click", n.hover, Act::NotchHover));
                    v.push(switch("Show new screenshots", "Among its files, so you can drag them where you need them. They stay in your Screenshots folder", n.shots, Act::NotchShots));
                    v.push(switch("Show new downloads", "Among its files, too. They stay in your Downloads folder", n.downloads, Act::NotchDownloads));
                    v.push(switch("Keep what you copy", "The last 50 texts, links, files and pictures, to find, pin and copy again. Only in memory until you exit, and without what apps mark as private", n.clips, Act::NotchClips));
                    for (a, on, act) in [(Agent::Claude, n.agents, Act::NotchAgents), (Agent::Codex, n.codex, Act::NotchCodex)] {
                        let help = match (self.known.agents.of(a), a) {
                            (Link::Missing, Agent::Claude) => "Claude Code wasn't found on this PC. Use it once, then turn this on",
                            (Link::Missing, Agent::Codex) => "Codex wasn't found on this PC. Use it once, then turn this on",
                            (Link::Failed, Agent::Claude) => "Claude Code's settings file can't be changed, or has something in it that isn't expected. It was left as it is",
                            (Link::Failed, Agent::Codex) => "Codex's file for hooks can't be changed, or has something in it that isn't expected. It was left as it is",
                            (_, Agent::Claude) => "And answer it from the notch. Turning this on adds hooks to Claude Code's settings file, and turning it off takes them out",
                            (_, Agent::Codex) => "And answer it from the notch. This adds hooks to Codex's settings, and turning it off takes them out. After turning it on, type /hooks in Codex once and trust them",
                        };
                        v.push(switch(match a { Agent::Claude => "Say when Claude Code waits", Agent::Codex => "Say when Codex waits" }, help, on, act));
                    }
                    if n.agents {
                        let help = match self.known.agents.line {
                            Link::Taken => "Claude Code tells this only to its status line, and you have one of your own. It was left as it is",
                            Link::Missing | Link::Failed => "Claude Code's settings file can't be changed, or has something in it that isn't expected. It was left as it is",
                            _ => "How much of your session and week is used. Claude Code tells this only to its status line, so turning this on adds one to its settings file, and turning it off takes it out",
                        };
                        v.push(switch("Show Claude Code's limits", help, n.limits, Act::NotchLimits));
                    }
                    v.push(switch("Sound when the focus timer ends", "The one that Windows uses for reminders", n.sound, Act::NotchSound));
                    v.push(switch("Say when something changes", "For a few seconds: charging, a low battery, headphones that connect, an app that wants your attention, new screenshots and downloads, and what you copy while the notch keeps it", n.news, Act::NotchNews));
                    v.push(switch("Hide it when sharing the screen", "It also stays out of screenshots and recordings", n.private, Act::NotchPrivate));
                    v.push(Item::Text("Drop files on the notch to keep them at hand, and drag them out where you need them. The files themselves stay where they are. The list is gone when you exit. Tasks and notes are kept, on this PC.".into()));
                    v.push(Item::Text("While it is hidden, click the middle of the top edge or press Ctrl+Alt+N to open it.".into()));
                }
            }
            Page::Launcher => {
                v.push(Item::Title("Launcher"));
                v.extend(self.shortcut());
                v.push(switch("Find files", "By name and by kind, and by the words in documents that Windows has indexed", s.launcher.files, Act::Files));
                if s.launcher.files { v.push(switch("Search the whole PC", "Keeps a list of file names, only on this PC. Otherwise it finds only what Windows has indexed, which leaves out most folders", s.launcher.everywhere, Act::Everywhere)) }
                v.push(switch("Show what you opened lately", "Before you type anything. Press Delete to take something off the list", s.launcher.recent, Act::Recent));
                if s.start.enabled { v.push(switch("Recent files in Start", "The ones Windows remembers. They stay on this PC", s.start.files, Act::StartFiles)) }
                v.push(choice("Search the web with", s.launcher.engine, vec![("Google", Engine::Google, Act::Engine(Engine::Google)), ("Bing", Engine::Bing, Act::Engine(Engine::Bing)), ("DuckDuckGo", Engine::DuckDuckGo, Act::Engine(Engine::DuckDuckGo))]));
                v.push(Item::Text("Nothing you type is sent anywhere until you choose a web search. The launcher remembers what you open, only on this PC, to list it and to put favourites first.".into()));
                v.push(Item::Buttons(vec![("Clear what it remembers", Act::Forget)]));
            }
            Page::Ambient => {
                let a = &s.ambient;
                v.push(Item::Title("Ambient mode"));
                v.push(switch("Show when the PC is idle", "Any key or the mouse brings your desktop back. Never over a video, a call or a full-screen app", a.enabled, Act::Ambient));
                if a.enabled {
                    let layouts = [("Scene", Layout::Scene), ("Board", Layout::Board), ("Night", Layout::Night)];
                    v.push(Item::Looks { label: "Layout", chosen: layouts.iter().position(|l| l.1 == a.layout).unwrap_or(0), options: layouts.map(|l| (l.0, Act::AmbientLayout(l.1))).to_vec(), columns: 3 });
                    v.push(choice("After", a.after, [("1 min", 1), ("3 min", 3), ("5 min", 5), ("10 min", 10), ("30 min", 30)].map(|(t, n)| (t, n, Act::AmbientAfter(n))).to_vec()));
                    if rules::too_late(a, self.known.screens_off) && !(a.awake && !self.known.on_battery) {
                        let n = self.known.screens_off.unwrap_or(0) as f32 / 60.;
                        v.push(Item::Warning(format!("At the moment Windows turns the screen off after {n} minute{}, so you would never see this. Choose a shorter time here, or a longer one in Windows.", if n == 1. { "" } else { "s" })));
                        v.push(Item::Buttons(vec![("Screen times in Windows", Act::ScreenTimes)]));
                    }
                    v.push(switch("Keep the screen on meanwhile", "While the PC is plugged in. Otherwise Windows turns it off as always", a.awake, Act::AmbientAwake));
                    v.push(switch("Night look late in the evening", "From 22:00 to 7:00, nearly black, in place of your theme's wallpaper", a.night, Act::AmbientNight));
                    v.push(switch("Only while plugged in", "On battery the PC then goes dark as always", a.plugged, Act::AmbientPlugged));
                    let on = a.clone();
                    v.extend(WIDGETS.iter().enumerate().map(|(i, (name, help))| switch(name, help, *widget(&mut on.clone(), i), Act::Widget(i))));
                    v.push(Item::Text("The wallpaper and the colours are those of your theme. It isn't a lock screen: Windows locks the PC as you have set it up there, and until then anyone at the keyboard can go on where you were.".into()));
                    v.push(Item::Buttons(vec![("Show it now", Act::AmbientNow)]));
                }
            }
            Page::Companion => {
                let c = &s.companion;
                v.push(Item::Title("Companion"));
                v.push(self.companion());
                if c.enabled {
                    v.push(Item::Looks { label: "Who it is", chosen: FRIENDS.iter().position(|f| f.0 == c.who).unwrap_or(0), options: FRIENDS.iter().map(|f| (f.1, Act::Who(f.0))).collect(), columns: 4 });
                    // Wherever it was dragged to, none of these is chosen then.
                    let label = if c.at.is_none_or(|a| PLACES.iter().any(|p| p.1 == Some(a))) { "Place" } else { "Place (now where you put it)" };
                    v.push(choice(label, c.at, PLACES.iter().map(|p| (p.0, p.1, Act::Stand(p.1))).collect()));
                    v.push(switch("Let it speak", "When Claude Code or Codex waits, when a task or the focus timer is done, and when you click it", c.speaks, Act::Speaks));
                    v.push(Item::Text("Its colour is your theme's, and it is as full as your battery. It looks at the pointer, types when you type, listens when music plays, and sleeps when you are away. You can drag it along the bottom of the screen.".into()));
                    v.push(Item::Text("It notices that something is typed, never what. Some apps don't tell, so it won't type along there.".into()));
                }
            }
            Page::Appearance => {
                v.push(Item::Title("Appearance"));
                v.extend([self.theme(4), self.look(), self.accent(), self.wallpaper()]);
                v.push(switch("Matching icon tiles", "Puts every app icon in the dock on the same rounded tile", s.dock.tiles, Act::Tiles));
                v.push(Item::Text("Transparency, animations and contrast follow your choices in Windows.".into()));
            }
            Page::Privacy => {
                v.push(Item::Title("Privacy"));
                v.push(Item::Text(format!("{NAME} doesn't record how you use it, and sends nothing by itself. A web search you choose opens in your browser.")));
                v.push(switch("Crash reports", "After a crash, prepare a report for you to read. Nothing is sent unless you send it", s.crash_reports, Act::CrashReports));
                if let Some(r) = &self.known.report {
                    v.push(Item::Text("This was noted at the last crash:".into()));
                    v.push(Item::Report(r.clone()));
                    let mut b = vec![("Copy", Act::CopyReport), ("Delete", Act::DeleteReport)];
                    if product::support().is_some() { b.insert(0, ("Send by email", Act::EmailReport)) }
                    v.push(Item::Buttons(b));
                }
                v.push(Item::Buttons(vec![("Privacy policy", Act::Read("PRIVACY.md"))]));
            }
            Page::About => {
                v.push(Item::Title("About"));
                v.push(Item::Text(format!("{NAME} {}", product::VERSION)));
                v.push(Item::Text("Free and open source, under the GNU General Public License, version 3. It comes without any warranty.".into()));
                v.push(Item::Text("Runs on top of Windows and replaces none of its files. Exiting removes everything from the screen and restores the taskbar.".into()));
                if self.known.store {
                    v.push(Item::Text("The Microsoft Store keeps it up to date.".into()));
                    v.push(Item::Buttons(vec![("Help", Act::Read("HELP.md"))]));
                } else {
                    v.push(Item::Text("It never looks for new versions by itself.".into()));
                    v.push(Item::Buttons(vec![("See the latest version", Act::Releases), ("Help", Act::Read("HELP.md"))]));
                }
                v.push(Item::Text("Something doesn't work, or is missing? Both open a form on GitHub in your browser. You need an account there, and everyone can read what you write.".into()));
                v.push(Item::Buttons(vec![("Report a problem", Act::Form(product::PROBLEM)), ("Suggest an idea", Act::Form(product::IDEA))]));
                v.push(Item::Buttons(vec![("Run setup again", Act::Setup), ("Exit", Act::Exit)]));
                v.push(Item::Buttons(vec![("Source code", Act::Source), ("Licence", Act::Read("LICENSE")), ("Licences of its parts", Act::Licences)]));
                if self.known.store {
                    v.push(Item::Text(format!("To uninstall {NAME}, start here. This puts your taskbar and wallpaper back, takes our part out of the settings of Claude Code and Codex, and exits. Then the list of apps in Windows opens, where you choose Uninstall.")));
                    v.push(Item::Buttons(vec![("Uninstall", Act::Uninstall)]));
                }
            }
        }
        v
    }

    pub fn step(&self, n: usize) -> Vec<Item> {
        let mut v = match n {
            0 => vec![Item::Title("Welcome"), Item::Text("The dock is already on your screen. The top bar slides in when you rest the pointer at the top edge. Try them now if you like.".into()), Item::Text("Seven short questions follow. You can skip them, and change everything later in Settings.".into())],
            1 => vec![Item::Title("Choose a theme"), Item::Text("Each has a light and a dark side, which is the next question.".into()), self.theme(6)],
            2 => vec![Item::Title("Choose your look"), Item::Text("You can change it at any time in Settings.".into()), self.look(), self.accent(), self.wallpaper()],
            3 => { let mut v = vec![Item::Title("What would you like to use?")]; v.extend(self.pieces()); v }
            PIECES => {
                let (d, b) = (&self.set.dock, &self.set.bar);
                let mut v = vec![Item::Title(match (d.enabled, b.enabled) { (true, false) => "Set up your dock", (false, true) => "Set up your top bar", _ => "Set up your dock and top bar" }), Item::Text("What you choose shows on your screen at once.".into())];
                if d.enabled { v.extend([self.edge("Dock position"), Item::Slider { label: "Icon size", now: d.size, min: 32., max: 72., step: 4. }, switch("Magnification", "Icons in the dock grow under the pointer", d.magnify, Act::Magnify), self.hides()]) }
                if b.enabled { v.extend([switch("Hide the top bar when it isn't used", "Rest the pointer at the top edge, and it slides in", b.hide, Act::BarHides), switch("Top bar on all monitors", "Otherwise only on the main one", b.all_monitors, Act::AllMonitors)]) }
                v
            }
            5 => { let mut v = vec![
                Item::Title("Hide the Windows taskbar?"),
                Item::Text(format!("It no longer slides in at the screen edge.{} To see the taskbar, or an app that only has an icon there, use the arrow in the dock, or choose \"Show Windows taskbar\" in the menu of the top bar. Exiting puts it back the way it was.", if self.set.start.enabled { " The Windows key opens our Start instead of Windows' own." } else { "" })),
                choice("Taskbar", self.set.hide_taskbar, vec![("Yes, hide it", true, Act::Taskbar(true)), ("Keep it visible", false, Act::Taskbar(false))]),
            ]; v.extend(self.flashing()); v }
            6 => { let mut v = vec![Item::Title("Open the launcher with a shortcut"), Item::Text("Choose the box, then press the keys you want.".into())]; v.extend(self.shortcut()); v }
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
        Act::Notifications => s.control_center.notifications ^= true,
        Act::Pop(p) => s.control_center.pop = p,
        Act::StartPanel => s.start.enabled ^= true,
        Act::StartFiles => s.start.files ^= true,
        Act::Recent => s.launcher.recent ^= true,
        Act::Overview => s.overview.enabled ^= true,
        Act::Notch => s.notch.enabled ^= true,
        Act::NotchClips => s.notch.clips ^= true,
        Act::NotchAgents => s.notch.agents ^= true,
        Act::NotchCodex => s.notch.codex ^= true,
        Act::NotchLimits => s.notch.limits ^= true,
        Act::NotchDownloads => s.notch.downloads ^= true,
        Act::NotchSound => s.notch.sound ^= true,
        Act::NotchShots => s.notch.shots ^= true,
        Act::NotchShape(floating) => s.notch.floating = floating,
        Act::NotchHover => s.notch.hover ^= true,
        Act::NotchNews => s.notch.news ^= true,
        Act::NotchPrivate => s.notch.private ^= true,
        Act::Edge(e) => s.dock.edge = e,
        Act::Size(n) => s.dock.size = n,
        Act::Magnify => s.dock.magnify ^= true,
        Act::Hide(h) => s.dock.hide = h,
        Act::Tiles => s.dock.tiles ^= true,
        Act::BackgroundButton => s.dock.background ^= true,
        Act::Wallpaper => s.wallpaper ^= true,
        Act::Previews => s.dock.previews ^= true,
        Act::BarHides => s.bar.hide ^= true,
        Act::AllMonitors => s.bar.all_monitors ^= true,
        Act::Playing => s.bar.now_playing ^= true,
        Act::Theme(id) => s.theme = id.into(),
        Act::Mode(m) => s.mode = m,
        Act::Accent(c) => s.accent = c.map(Into::into),
        Act::Taskbar(on) => s.hide_taskbar = on,
        Act::Ambient => s.ambient.enabled ^= true,
        Act::AmbientAfter(n) => s.ambient.after = n,
        Act::AmbientLayout(l) => s.ambient.layout = l,
        Act::AmbientNight => s.ambient.night ^= true,
        Act::AmbientPlugged => s.ambient.plugged ^= true,
        Act::AmbientAwake => s.ambient.awake ^= true,
        Act::Widget(n) => *widget(&mut s.ambient, n) ^= true,
        Act::Companion => s.companion.enabled ^= true,
        Act::Who(w) => s.companion.who = w,
        Act::Speaks => s.companion.speaks ^= true,
        Act::Stand(at) => s.companion.at = at,
        Act::CrashReports => s.crash_reports ^= true,
        Act::Files => s.launcher.files ^= true,
        Act::Everywhere => s.launcher.everywhere ^= true,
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
            _ => vec![],
        }).collect()
    }
    #[test]
    fn every_control_changes_something() {
        let mut base = Settings { accent: Some("#010203".into()), ..Settings::default() };
        // A choice that is already made changes nothing, so start from other values.
        (base.dock.edge, base.mode, base.launcher.engine) = (Edge::Left, Mode::Light, Engine::Bing);
        base.theme = "nord".into();
        (base.ambient.enabled, base.companion.enabled) = (true, true);
        let known = Known::default();
        let f = Facts { set: &base, startup: Some(Startup::Off), recording: false, known: &known };
        let chosen = [Act::Edge(Edge::Left), Act::Theme("nord"), Act::Mode(Mode::Light), Act::Engine(Engine::Bing), Act::Taskbar(false), Act::Hide(Hide::Never), Act::NotchShape(false), Act::AmbientAfter(3), Act::AmbientLayout(Layout::Scene), Act::Who(Friend::Drop), Act::Stand(None)];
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
        let known = Known::default();
        let f = Facts { set: &s, startup: None, recording: false, known: &known };
        for n in 0..STEPS { let a = acts(&f.step(n)); assert!(a.contains(&Act::Next) && (a.contains(&Act::Skip) || n + 1 == STEPS)) }
        assert!(!s.hide_taskbar && matches!(&f.step(5)[2], Item::Choice { chosen: 1, .. }));
    }
    #[test]
    fn setup_asks_about_the_dock_and_the_bar_only_if_they_are_used() {
        let known = Known::default();
        let step = |dock, bar| {
            let mut s = Settings::default();
            (s.dock.enabled, s.bar.enabled) = (dock, bar);
            let f = Facts { set: &s, startup: None, recording: false, known: &known };
            let a = acts(&f.step(PIECES));
            (asks(&s, PIECES), a.contains(&Act::Edge(Edge::Left)) && a.contains(&Act::Magnify) && a.contains(&Act::Hide(Hide::Covered)), a.contains(&Act::BarHides) && a.contains(&Act::AllMonitors), (0..STEPS).filter(|n| asks(&s, *n)).count())
        };
        assert_eq!([step(true, true), step(true, false), step(false, true), step(false, false)], [(true, true, true, STEPS), (true, true, false, STEPS), (true, false, true, STEPS), (false, false, false, STEPS - 1)]);
    }
    #[test]
    fn setup_says_how_to_turn_flashing_off_until_it_is() {
        let s = Settings::default();
        let step = |flashes, aside| { let known = Known { flashes, aside, ..Known::default() }; Facts { set: &s, startup: None, recording: false, known: &known }.step(5) };
        let told = |v: &[Item]| v.iter().any(|i| matches!(i, Item::Text(t) if t.contains("Show flashing on taskbar apps")));
        assert!(told(&step(true, false)) && acts(&step(true, false)).contains(&Act::TaskbarPage));
        assert!(told(&step(false, false)) && !acts(&step(false, false)).contains(&Act::TaskbarPage), "it is off already");
        // At another edge Windows can't hide its taskbar.
        assert!(!told(&step(true, true)));
    }
    #[test]
    fn the_button_for_background_apps_is_offered_only_while_the_taskbar_hides() {
        let offers = |hide_taskbar, aside| { let (s, known) = (Settings { hide_taskbar, ..Settings::default() }, Known { aside, ..Known::default() }); acts(&Facts { set: &s, startup: None, recording: false, known: &known }.page(Page::Dock)).contains(&Act::BackgroundButton) };
        assert_eq!([offers(true, false), offers(false, false), offers(true, true)], [true, false, false]);
        let mut s = Settings::default();
        assert!(apply(&mut s, Act::BackgroundButton) && !s.dock.background);
    }
    #[test]
    fn safe_mode_offers_a_way_out() {
        let s = Settings::default();
        let offers = |safe| { let known = Known { safe, ..Known::default() }; acts(&Facts { set: &s, startup: None, recording: false, known: &known }.page(Page::General)).contains(&Act::Normal) };
        assert!(offers(true) && !offers(false));
    }
    #[test]
    fn a_report_is_shown_before_it_can_be_sent() {
        let s = Settings::default();
        let known = Known { report: Some("Version 1\nfault".into()), ..Known::default() };
        let v = Facts { set: &s, startup: None, recording: false, known: &known }.page(Page::Privacy);
        assert!(v.iter().any(|i| matches!(i, Item::Report(r) if r == "Version 1\nfault")) && acts(&v).contains(&Act::DeleteReport));
    }
    #[test]
    fn about_says_that_the_forms_are_public_before_it_offers_them() {
        let v = Facts { set: &Settings::default(), startup: None, recording: false, known: &Known::default() }.page(Page::About);
        let said = v.iter().position(|i| matches!(i, Item::Text(t) if t.contains("everyone can read"))).unwrap();
        let offered = v.iter().position(|i| matches!(i, Item::Buttons(b) if b.iter().any(|b| b.1 == Act::Form(product::PROBLEM)) && b.iter().any(|b| b.1 == Act::Form(product::IDEA)))).unwrap();
        assert_eq!(offered, said + 1);
    }
    #[test]
    fn only_a_copy_from_the_store_brings_a_way_to_uninstall_it() {
        let offers = |store| { let known = Known { store, ..Known::default() }; let a = acts(&Facts { set: &Settings::default(), startup: None, recording: false, known: &known }.page(Page::About)); (a.contains(&Act::Uninstall), a.contains(&Act::Releases)) };
        assert_eq!([offers(true), offers(false)], [(true, false), (false, true)]);
    }
    #[test]
    fn says_when_windows_turns_the_screen_off_first() {
        let mut s = Settings::default();
        s.ambient.enabled = true;
        let warns = |s: &Settings, screens_off, on_battery| { let known = Known { screens_off, on_battery, ..Known::default() }; Facts { set: s, startup: None, recording: false, known: &known }.page(Page::Ambient).iter().any(|i| matches!(i, Item::Warning(_))) };
        assert_eq!([warns(&s, None, false), warns(&s, Some(180), false), warns(&s, Some(600), true)], [false, true, false]);
        s.ambient.awake = true;
        assert_eq!([warns(&s, Some(180), false), warns(&s, Some(180), true)], [false, true]);
    }
    #[test]
    fn an_unknown_theme_counts_as_the_first() {
        for (theme, at) in [("tide", 0), ("nord", 4), ("from a later version", 0), ("", 0)] {
            let (set, known) = (Settings { theme: theme.into(), ..Settings::default() }, Known::default());
            let Item::Looks { chosen, options, .. } = (Facts { set: &set, startup: None, recording: false, known: &known }).theme(4) else { panic!() };
            assert_eq!((chosen, options.len()), (at, LOOKS.len()), "{theme}");
        }
    }
    #[test]
    fn accents_are_real_colours() { for a in &ACCENTS[3..] { assert!(parse_color(a.1.unwrap()).is_some()) } }
}
