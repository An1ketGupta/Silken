//! Starts the enabled pieces, passes events to them, and puts the desktop back on exit.
//!
//!   shell-layer                run, or show the settings of the copy that is already running
//!   shell-layer --quit         ask the running copy to exit
//!   shell-layer --data <dir>   keep settings somewhere else, for testing
//!   shell-layer --split        treat the screen as two monitors with different scaling, for testing
//!   shell-layer --look <list>  pretend Windows uses `contrast` and/or `still` (no animations), for testing
//!   shell-layer --no-setup     skip the first-run questions, for testing
//!   shell-layer --only <text>  show only windows whose title starts with this in the overview, for testing
//!   shell-layer --timing       log how long each step of starting took
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use bar::Bar;
use control_center::{ControlCenter, Place};
use dock::Dock;
use launcher::Launcher;
use overview::Overview;
use platform::shell::{Monitor, Watcher, here, taskbar};
use platform::status::Watch;
use platform::window::{ask_for_settings, ask_to_quit, drop_hotkey, hotkey, start, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Rect, Result, WinId, gfx::Gfx};
use serde::{Deserialize, Serialize};
use shell_core::{apps::{App, Handle}, search::History, settings::Settings, shortcut::Shortcut, store};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use ui::Theme;

/// These work with Ctrl+Alt.
const FIXED: [(i32, char); 4] = [(dock::HOTKEY, 'D'), (bar::HOTKEY, 'B'), (control_center::HOTKEY, 'C'), (overview::HOTKEY, 'W')];
const TIMER_WINDOWS: usize = 1;
const TIMER_REBUILD: usize = 2;
const TIMER_RESERVE: usize = 3;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pins { pins: Vec<App>, chosen: bool }

/// The last list of installed apps, because Windows can take ten seconds to make one.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Installed { apps: Vec<App> }

/// The taskbar state to return to. On disk, so a crash can't lose it.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Original { auto_hide: Option<bool> }

struct Taskbar { file: PathBuf, original: Original }
impl Taskbar {
    fn new(dir: &Path) -> Self { let file = dir.join("restore.toml"); Self { original: store::load(&file), file } }
    fn hide(&mut self, on: bool) {
        if !on { return self.restore() }
        if self.original.auto_hide.is_none() {
            self.original.auto_hide = Some(taskbar::auto_hides());
            // Without a saved state we couldn't undo the change later, so leave the taskbar alone.
            if store::save(&self.file, &self.original).is_err() { self.original.auto_hide = None; return }
        }
        taskbar::set_auto_hide(true);
    }
    fn restore(&mut self) {
        if let Some(was) = self.original.auto_hide.take() { taskbar::set_auto_hide(was); let _ = std::fs::remove_file(&self.file); }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--quit") { std::process::exit(!ask_to_quit() as i32) }
    let dir = args.iter().position(|a| a == "--data").and_then(|i| args.get(i + 1)).map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("ShellLayer"))).unwrap_or_else(|| PathBuf::from("."));
    let log = dir.join("logs").join("shell.log");
    let note = { let log = log.clone(); move |s: &str| {
        let _ = std::fs::create_dir_all(log.parent().unwrap());
        if std::fs::metadata(&log).is_ok_and(|m| m.len() > 1_000_000) { let _ = std::fs::rename(&log, log.with_extension("old")); }
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&log).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{s}\n").as_bytes()));
    } };
    { let note = note.clone(); std::panic::set_hook(Box::new(move |p| note(&format!("crash: {p}")))); }
    if let Err(e) = run(&dir, &note) { note(&format!("stopped: {e}")); std::process::exit(1) }
}

/// What the user chose in Windows, plus anything `--look` asks for.
fn look() -> platform::theme::System {
    let mut s = platform::theme::read();
    let asked = std::env::args().skip_while(|a| a != "--look").nth(1).unwrap_or_default();
    if asked.contains("contrast") { s.contrast = Some([[0, 0, 0], [255, 255, 255], [26, 235, 255], [0, 0, 0]]) }
    if asked.contains("still") { s.animations = false }
    s
}

fn monitors() -> Vec<Monitor> {
    let all = platform::shell::monitors();
    if !std::env::args().any(|a| a == "--split") { return all }
    all.into_iter().take(1).flat_map(|m| {
        let half = m.rect.left + m.rect.width() / 2;
        let part = |l, r, scale, primary| Monitor { rect: Rect::new(l, m.rect.top, r, m.rect.bottom), work: Rect::new(l, m.work.top, r, m.work.bottom), scale, primary };
        [part(m.rect.left, half, m.scale, true), part(half, m.rect.right, m.scale * 1.4, false)]
    }).collect()
}

/// Everything on screen, and what is needed to build it.
struct Shell<'a> {
    g: Rc<Gfx>,
    worker: Worker,
    watch: Watch,
    control: WinId,
    system: platform::theme::System,
    screens: Vec<Monitor>,
    set: Settings,
    pins: Pins,
    dock: Option<Dock>,
    bar: Option<Bar>,
    panel: Option<ControlCenter>,
    overview: Option<Overview>,
    launcher: Option<Launcher>,
    window: Option<settings::Window>,
    dir: PathBuf,
    /// Why the launcher's shortcut doesn't work, if it doesn't.
    problem: String,
    note: &'a dyn Fn(&str),
}

impl Shell<'_> {
    /// Creates, updates or removes each piece to match the settings.
    fn build(&mut self) -> Result<()> {
        let theme = Theme::new(&self.system, &self.set);
        let Some(main) = self.screens.first().copied() else { return Ok(()) };
        match (&mut self.bar, self.set.bar.enabled) {
            (Some(b), true) => b.update(theme.clone(), self.set.clone(), &self.screens)?,
            (None, true) => self.bar = Some(Bar::new(self.g.clone(), self.worker.clone(), self.watch.clone(), self.control, theme.clone(), self.set.clone(), &self.screens)?),
            (_, false) => self.bar = None,
        }
        match (&mut self.dock, self.set.dock.enabled) {
            (Some(d), true) => d.update(theme, self.set.clone(), main)?,
            (None, true) => self.dock = Some(Dock::new(self.g.clone(), self.worker.clone(), self.control, theme, self.set.clone(), main, self.pins.pins.clone())?),
            (_, false) => self.dock = None,
        }
        match (&mut self.panel, self.set.control_center.enabled) {
            (Some(p), true) => p.update(Theme::new(&self.system, &self.set), &self.screens),
            (_, false) => self.panel = None,
            // Added once the rest is on screen, like the launcher.
            (None, true) => {}
        }
        match (&mut self.overview, self.set.overview.enabled) {
            (Some(o), true) => o.update(Theme::new(&self.system, &self.set), &self.screens),
            (_, false) => self.overview = None,
            (None, true) => {}
        }
        match (&mut self.launcher, self.set.launcher.enabled) {
            (Some(l), true) => l.update(Theme::new(&self.system, &self.set), self.set.clone(), &self.screens)?,
            (_, false) => self.launcher = None,
            // Added once the rest is on screen.
            (None, true) => {}
        }
        if let Some(w) = &mut self.window { w.update(Theme::new(&self.system, &self.set), self.set.clone(), self.problem.clone())? }
        self.worker.send(Job::ListWindows);
        timer(self.control, TIMER_RESERVE, 30);
        Ok(())
    }
    /// The parts that can wait until the dock and bar are visible.
    fn finish(&mut self) -> Result<()> {
        self.reserve();
        if self.set.control_center.enabled && self.panel.is_none() {
            self.panel = Some(ControlCenter::new(self.g.clone(), self.worker.clone(), self.watch.clone(), self.control, Theme::new(&self.system, &self.set)));
        }
        if self.set.overview.enabled && self.overview.is_none() {
            self.overview = Some(Overview::new(self.g.clone(), self.worker.clone(), self.control, Theme::new(&self.system, &self.set), &self.screens));
        }
        if self.set.launcher.enabled && self.launcher.is_none() {
            let (apps, history) = (store::load::<Installed>(&self.dir.join("apps.toml")).apps, store::load::<History>(&self.dir.join("history.toml")));
            self.launcher = Some(Launcher::new(self.g.clone(), self.worker.clone(), Theme::new(&self.system, &self.set), self.set.clone(), &self.screens, apps, history)?);
        }
        Ok(())
    }
    fn open_settings(&mut self, setup: bool) -> Result<()> {
        if let Some(w) = &self.window { w.show(); return Ok(()) }
        let (x, y) = here();
        // Look again, because the space for the dock and bar has changed since starting.
        let screens = monitors();
        let Some(m) = screens.iter().find(|m| m.rect.contains(x, y)).or(screens.first()).copied() else { return Ok(()) };
        self.window = Some(settings::Window::open(self.g.clone(), self.control, Theme::new(&self.system, &self.set), self.set.clone(), m, setup, self.problem.clone())?);
        self.worker.send(Job::Startup(None, testing()));
        Ok(())
    }
    /// Asks for the launcher's shortcut. If another app has it, goes back to `old`.
    fn take_shortcut(&mut self, old: Option<&str>) {
        self.problem.clear();
        if !self.set.launcher.enabled { return drop_hotkey(launcher::HOTKEY) }
        let ask = |s: &str| Shortcut::parse(s).is_some_and(|s| hotkey(launcher::HOTKEY, s));
        let new = self.set.launcher.shortcut.clone();
        if ask(&new) { return }
        self.problem = match old.filter(|o| *o != new && ask(o)) {
            Some(o) => { self.set.launcher.shortcut = o.into(); format!("{new} is already in use, so {o} still opens the launcher.") }
            None => format!("{new} is already in use. Choose different keys."),
        };
    }
    fn save<T: Serialize>(&self, name: &str, value: &T) { if let Err(e) = store::save(&self.dir.join(name), value) { (self.note)(&format!("saving {name}: {e}")) } }
    fn reserve(&mut self) {
        // The bar goes first, so a dock on the left or right starts below it.
        if let Some(b) = &mut self.bar { b.reserve() }
        if let Some(d) = &mut self.dock { d.reserve() }
    }
    /// Opens the Control Center below the bar, or closes it.
    fn toggle_panel(&mut self, monitor: Monitor, keyboard: bool, back: Handle) {
        let top = if self.bar.is_some() { bar::BELOW } else { 8. };
        if let Some(p) = &mut self.panel { let r = p.toggle(Place { monitor, top, keyboard, back }); self.check("control center", r) }
    }
    /// Shows all open windows, or goes back to the one in front.
    fn toggle_overview(&mut self, keyboard: bool) {
        if let Some(o) = &mut self.overview { let r = o.toggle(here(), platform::apps::front().map_or(0, |f| f.0), keyboard); self.check("overview", r) }
    }
    fn check(&self, what: &str, r: Result<()>) { if let Err(e) = r { (self.note)(&format!("{what}: {e}")) } }
}

/// Asks for the shortcuts that can't be changed, and returns the keys that another app has.
fn fixed_shortcuts() -> Vec<char> {
    FIXED.into_iter().filter(|(id, key)| !hotkey(*id, Shortcut { ctrl: true, alt: true, shift: false, win: false, key: *key as u16 })).map(|f| f.1).collect()
}

/// Tests keep their own settings, and must not change what starts with Windows.
fn testing() -> bool { std::env::args().any(|a| a == "--data") }

fn run(dir: &Path, note: &dyn Fn(&str)) -> Result<()> {
    let timing = std::env::args().any(|a| a == "--timing");
    let step = |s: &str| if timing { note(&format!("{:>5} ms {s}", platform::system::age())) };
    step("main");
    let setup = !std::env::args().any(|a| a == "--no-setup");
    let Some(session) = start()? else { if setup { ask_for_settings(); } return Ok(()) };
    let pins_file = dir.join("pins.toml");
    let set = store::load::<Settings>(&dir.join("settings.toml")).tidy();
    let mut pins: Pins = store::load(&pins_file);
    if !pins.chosen { pins = Pins { pins: platform::apps::default_pins(), chosen: true }; let _ = store::save(&pins_file, &pins); }

    let taskbar = Rc::new(RefCell::new(Taskbar::new(dir)));
    taskbar.borrow_mut().hide(set.hide_taskbar);
    { let t = taskbar.clone(); session.on_end(move || t.borrow_mut().restore()); }

    step("settings read");
    let g = Rc::new(Gfx::new()?);
    step("graphics ready");
    let mut s = Shell { g, worker: Worker::start(), watch: Watch::start(), control: session.id(), system: look(), screens: monitors(), set, pins, dock: None, bar: None, panel: None, overview: None, launcher: None, window: None, dir: dir.into(), problem: String::new(), note };
    s.build()?;
    step("on screen");
    let _windows = Watcher::new();
    for key in fixed_shortcuts() { note(&format!("Ctrl+Alt+{key} is taken by another app")) }
    s.take_shortcut(None);
    if !s.problem.is_empty() { note("the launcher's shortcut is taken by another app") }

    let only = std::env::args().skip_while(|a| a != "--only").nth(1);
    let mut ask = setup && !s.set.welcomed;
    platform::run(|e| {
        let mut rebuild = false;
        match &e {
            Event::Quit => return false,
            // Windows sends these in bursts. Wait for them to settle.
            Event::WindowsChanged => timer(session.id(), TIMER_WINDOWS, 80),
            Event::Timer(TIMER_WINDOWS) => s.worker.send(Job::ListWindows),
            Event::Timer(TIMER_RESERVE) => {
                let r = s.finish();
                s.check("launcher", r);
                step("space asked for");
                if std::mem::take(&mut ask) { let r = s.open_settings(true); s.check("setup", r) }
            }
            Event::ShowSettings => { let r = s.open_settings(false); s.check("settings", r) }
            Event::Theme | Event::Displays => timer(session.id(), TIMER_REBUILD, 250),
            Event::Timer(TIMER_REBUILD) => {
                let (now, seen) = (look(), monitors());
                let moved = seen.len() != s.screens.len() || seen.iter().zip(&s.screens).any(|(a, b)| !a.same(b));
                rebuild = now != s.system || moved;
                (s.system, s.screens) = (now, seen);
            }
            Event::ExplorerRestarted => {
                taskbar.borrow_mut().hide(s.set.hide_taskbar);
                s.reserve();
            }
            Event::Hotkey(control_center::HOTKEY) => if let Some(m) = s.screens.first().copied() { s.toggle_panel(m, true, platform::apps::front().map_or(0, |f| f.0)) },
            _ => {}
        }
        if let Some(p) = &mut s.panel { let done = p.handle(&e); s.check("control center", done) }
        if let Some(o) = &mut s.overview {
            let done = match (&e, &only) {
                (Event::WindowList(w), Some(t)) => o.handle(&Event::WindowList(w.iter().filter(|w| w.title.starts_with(t)).cloned().collect())),
                _ => o.handle(&e),
            };
            s.check("overview", done)
        }
        let (mut wanted, mut show, mut search, mut panel, mut all) = (None, false, false, None, None);
        if matches!(e, Event::Hotkey(overview::HOTKEY)) { all = Some(true) }
        if let Some(b) = &mut s.bar {
            let done = b.handle(&e);
            for r in b.requests() {
                match r {
                    bar::Request::Exit => return false,
                    bar::Request::Settings(n) => wanted = Some(n),
                    bar::Request::OpenSettings => show = true,
                    bar::Request::OpenLauncher => search = true,
                    bar::Request::OpenOverview => all = Some(false),
                    bar::Request::ControlCenter { monitor, keyboard, back } => panel = Some((monitor, keyboard, back)),
                }
            }
            s.check("bar", done);
        }
        if let Some(d) = &mut s.dock {
            let done = d.handle(&e);
            for r in d.requests() {
                match r {
                    dock::Request::Exit => return false,
                    dock::Request::Pins(p) => { s.pins.pins = p; if let Err(x) = store::save(&pins_file, &s.pins) { note(&format!("saving pins: {x}")) } }
                    dock::Request::Settings(n) => wanted = Some(n),
                    dock::Request::OpenSettings => show = true,
                    dock::Request::OpenOverview => all = Some(false),
                }
            }
            s.check("dock", done);
        }
        if let Some((monitor, keyboard, back)) = panel { s.toggle_panel(monitor, keyboard, back) }
        if let Some(keyboard) = all {
            let began = std::time::Instant::now();
            s.toggle_overview(keyboard);
            step(&format!("overview toggled in {:.1} ms", began.elapsed().as_secs_f32() * 1000.));
        }
        if let Some(l) = &mut s.launcher {
            let began = std::time::Instant::now();
            let done = if search { l.toggle() } else { l.handle(&e) };
            // Says how long, never what was typed.
            let what = match &e { Event::Hotkey(launcher::HOTKEY) => "launcher toggled", Event::Typed { .. } => "launcher answered", Event::Found { .. } => "launcher added files", _ => "" };
            if !what.is_empty() { step(&format!("{what} in {:.1} ms", began.elapsed().as_secs_f32() * 1000.)) }
            for r in l.requests() { match r { launcher::Request::Apps(apps) => s.save("apps.toml", &Installed { apps }), launcher::Request::History(h) => s.save("history.toml", &h) } }
            s.check("launcher", done);
        }
        if let Some(w) = &mut s.window {
            let done = w.handle(&e);
            for r in w.requests() {
                match r {
                    settings::Request::Settings(n) => wanted = Some(n),
                    settings::Request::Startup(on) => s.worker.send(Job::Startup(Some(on), testing())),
                    settings::Request::StartupApps => s.worker.send(Job::Open("ms-settings:startupapps".into())),
                    // All of ours are let go, or pressing one would do its job instead of being recorded.
                    settings::Request::Recording(true) => { drop_hotkey(launcher::HOTKEY); for (id, _) in FIXED { drop_hotkey(id) } }
                    settings::Request::Recording(false) => { fixed_shortcuts(); s.take_shortcut(None) }
                    settings::Request::Forget => match &mut s.launcher { Some(l) => l.forget(), None => s.save("history.toml", &History::default()) },
                    settings::Request::Welcomed => { s.set.welcomed = true; s.save("settings.toml", &s.set) }
                    settings::Request::Close => s.window = None,
                    settings::Request::Exit => return false,
                }
            }
            s.check("settings", done);
        }
        if show { let r = s.open_settings(false); s.check("settings", r) }
        if let Some(n) = wanted {
            let mut n = n.tidy();
            n.welcomed |= s.set.welcomed;
            if n.hide_taskbar != s.set.hide_taskbar { taskbar.borrow_mut().hide(n.hide_taskbar) }
            // A dock at the side starts below the bar, so both have to ask for space again, in order.
            if n.bar.enabled != s.set.bar.enabled { platform::shell::ask_again() }
            let old = std::mem::replace(&mut s.set, n);
            if (old.launcher.enabled, &old.launcher.shortcut) != (s.set.launcher.enabled, &s.set.launcher.shortcut) { s.take_shortcut(Some(&old.launcher.shortcut)) }
            rebuild = true;
            s.save("settings.toml", &s.set);
        }
        if rebuild { step("rebuilding"); let r = s.build(); s.check("rebuild", r); step("rebuilt") }
        true
    });
    drop(s);
    taskbar.borrow_mut().restore();
    Ok(())
}
