//! Starts the enabled pieces, passes events to them, and puts the desktop back on exit.
//!
//!   shell-layer                run
//!   shell-layer --quit         ask the running copy to exit
//!   shell-layer --data <dir>   keep settings somewhere else, for testing
//!   shell-layer --split        treat the screen as two monitors with different scaling, for testing
//!   shell-layer --look <list>  pretend Windows uses `contrast` and/or `still` (no animations), for testing
//!   shell-layer --timing       log how long each step of starting took
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use bar::Bar;
use control_center::{ControlCenter, Place};
use dock::Dock;
use platform::shell::{Monitor, Watcher, taskbar};
use platform::status::Watch;
use platform::window::{ask_to_quit, hotkey, start, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Rect, Result, WinId, gfx::Gfx};
use serde::{Deserialize, Serialize};
use shell_core::{apps::{App, Handle}, settings::Settings, store};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use ui::Theme;

const TIMER_WINDOWS: usize = 1;
const TIMER_REBUILD: usize = 2;
const TIMER_RESERVE: usize = 3;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pins { pins: Vec<App>, chosen: bool }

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
    note: &'a dyn Fn(&str),
}

impl Shell<'_> {
    /// Creates, updates or removes each piece to match the settings.
    fn build(&mut self) -> Result<()> {
        let theme = Theme::new(&self.system, &self.set);
        let panel_theme = theme.clone();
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
            (Some(p), true) => p.update(panel_theme),
            (None, true) => self.panel = Some(ControlCenter::new(self.g.clone(), self.worker.clone(), self.watch.clone(), self.control, panel_theme)),
            (_, false) => self.panel = None,
        }
        self.worker.send(Job::ListWindows);
        timer(self.control, TIMER_RESERVE, 30);
        Ok(())
    }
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
    fn check(&self, what: &str, r: Result<()>) { if let Err(e) = r { (self.note)(&format!("{what}: {e}")) } }
}

fn run(dir: &Path, note: &dyn Fn(&str)) -> Result<()> {
    let timing = std::env::args().any(|a| a == "--timing");
    let step = |s: &str| if timing { note(&format!("{:>5} ms {s}", platform::system::age())) };
    step("main");
    let Some(session) = start()? else { return Ok(()) };
    let (settings_file, pins_file) = (dir.join("settings.toml"), dir.join("pins.toml"));
    let set = store::load::<Settings>(&settings_file).tidy();
    let mut pins: Pins = store::load(&pins_file);
    if !pins.chosen { pins = Pins { pins: platform::apps::default_pins(), chosen: true }; let _ = store::save(&pins_file, &pins); }

    let taskbar = Rc::new(RefCell::new(Taskbar::new(dir)));
    taskbar.borrow_mut().hide(set.hide_taskbar);
    { let t = taskbar.clone(); session.on_end(move || t.borrow_mut().restore()); }

    step("settings read");
    let g = Rc::new(Gfx::new()?);
    step("graphics ready");
    let mut s = Shell { g, worker: Worker::start(), watch: Watch::start(), control: session.id(), system: look(), screens: monitors(), set, pins, dock: None, bar: None, panel: None, note };
    s.build()?;
    step("on screen");
    let _windows = Watcher::new();
    for (id, key) in [(dock::HOTKEY, 'D'), (bar::HOTKEY, 'B'), (control_center::HOTKEY, 'C')] { if !hotkey(id, key) { note(&format!("Ctrl+Alt+{key} is taken by another app")) } }

    platform::run(|e| {
        let mut rebuild = false;
        match &e {
            Event::Quit => return false,
            // Windows sends these in bursts. Wait for them to settle.
            Event::WindowsChanged => timer(session.id(), TIMER_WINDOWS, 80),
            Event::Timer(TIMER_WINDOWS) => s.worker.send(Job::ListWindows),
            Event::Timer(TIMER_RESERVE) => { s.reserve(); step("space asked for") }
            Event::Theme | Event::Displays => timer(session.id(), TIMER_REBUILD, 250),
            Event::Timer(TIMER_REBUILD) => {
                let (now, seen) = (look(), monitors());
                let moved = seen.len() != s.screens.len() || seen.iter().zip(&s.screens).any(|(a, b)| (a.rect, a.scale, a.primary) != (b.rect, b.scale, b.primary));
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
        let (mut wanted, mut panel) = (None, None);
        if let Some(b) = &mut s.bar {
            let done = b.handle(&e);
            for r in b.requests() { match r { bar::Request::Exit => return false, bar::Request::Settings(n) => wanted = Some(n), bar::Request::ControlCenter { monitor, keyboard, back } => panel = Some((monitor, keyboard, back)) } }
            s.check("bar", done);
        }
        if let Some(d) = &mut s.dock {
            let done = d.handle(&e);
            for r in d.requests() {
                match r {
                    dock::Request::Exit => return false,
                    dock::Request::Pins(p) => { s.pins.pins = p; if let Err(x) = store::save(&pins_file, &s.pins) { note(&format!("saving pins: {x}")) } }
                    dock::Request::Settings(n) => wanted = Some(n),
                }
            }
            s.check("dock", done);
        }
        if let Some((monitor, keyboard, back)) = panel { s.toggle_panel(monitor, keyboard, back) }
        if let Some(n) = wanted {
            let n = n.tidy();
            if n.hide_taskbar != s.set.hide_taskbar { taskbar.borrow_mut().hide(n.hide_taskbar) }
            s.set = n;
            rebuild = true;
            if let Err(x) = store::save(&settings_file, &s.set) { note(&format!("saving settings: {x}")) }
        }
        if rebuild { step("rebuilding"); let r = s.build(); s.check("rebuild", r); step("rebuilt") }
        true
    });
    drop(s);
    taskbar.borrow_mut().restore();
    Ok(())
}
