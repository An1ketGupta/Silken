//! Starts the enabled pieces, passes events to them, and puts the desktop back on exit.
//!
//!   shell-layer                run
//!   shell-layer --quit         ask the running copy to exit
//!   shell-layer --data <dir>   keep settings somewhere else, for testing
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use dock::{Dock, Request};
use platform::shell::{Watcher, monitors, taskbar};
use platform::window::{ask_to_quit, hotkey, start, timer};
use platform::worker::{Job, Worker};
use platform::{Event, Result, gfx::Gfx};
use serde::{Deserialize, Serialize};
use shell_core::{apps::App, settings::Settings, store};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use ui::Theme;

const TIMER_WINDOWS: usize = 1;
const TIMER_REBUILD: usize = 2;
const HOTKEY_DOCK: i32 = 1;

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

fn run(dir: &Path, note: &dyn Fn(&str)) -> Result<()> {
    let Some(session) = start()? else { return Ok(()) };
    let (settings_file, pins_file) = (dir.join("settings.toml"), dir.join("pins.toml"));
    let mut set = store::load::<Settings>(&settings_file).tidy();
    let mut pins: Pins = store::load(&pins_file);
    if !pins.chosen { pins = Pins { pins: platform::apps::default_pins(), chosen: true }; let _ = store::save(&pins_file, &pins); }

    let bar = Rc::new(RefCell::new(Taskbar::new(dir)));
    bar.borrow_mut().hide(set.hide_taskbar);
    { let bar = bar.clone(); session.on_end(move || bar.borrow_mut().restore()); }

    let g = Rc::new(Gfx::new()?);
    let worker = Worker::start();
    let _watch = Watcher::new();
    let mut system = platform::theme::read();
    let mut screens = monitors();
    let Some(main) = screens.first().copied() else { return Ok(()) };
    let mut dock = if set.dock.enabled { Some(Dock::new(g.clone(), worker.clone(), session.id(), Theme::new(&system, &set), set.clone(), main, pins.pins.clone())?) } else { None };
    if dock.is_some() && !hotkey(HOTKEY_DOCK, 'D') { note("Ctrl+Alt+D is taken by another app") }
    worker.send(Job::ListWindows);

    platform::run(|e| {
        let mut rebuild = false;
        match &e {
            Event::Quit => return false,
            // Windows sends these in bursts. Wait for them to settle.
            Event::WindowsChanged => timer(session.id(), TIMER_WINDOWS, 80),
            Event::Timer(TIMER_WINDOWS) => worker.send(Job::ListWindows),
            Event::Theme | Event::Displays => timer(session.id(), TIMER_REBUILD, 250),
            Event::Timer(TIMER_REBUILD) => {
                let (now, seen) = (platform::theme::read(), monitors());
                let moved = seen.len() != screens.len() || seen.iter().zip(&screens).any(|(a, b)| (a.rect, a.scale, a.primary) != (b.rect, b.scale, b.primary));
                rebuild = now != system || moved;
                (system, screens) = (now, seen);
            }
            Event::ExplorerRestarted => {
                bar.borrow_mut().hide(set.hide_taskbar);
                if let Some(d) = &mut dock { d.reserve() }
            }
            _ => {}
        }
        if let Some(d) = &mut dock {
            if let Err(x) = d.handle(&e) { note(&format!("dock: {x}")) }
            for r in d.requests() {
                match r {
                    Request::Exit => return false,
                    Request::Pins(p) => { pins.pins = p; if let Err(x) = store::save(&pins_file, &pins) { note(&format!("saving pins: {x}")) } }
                    Request::Settings(s) => {
                        if s.hide_taskbar != set.hide_taskbar { bar.borrow_mut().hide(s.hide_taskbar) }
                        set = s;
                        rebuild = true;
                        if let Err(x) = store::save(&settings_file, &set) { note(&format!("saving settings: {x}")) }
                    }
                }
            }
            if rebuild && let Some(m) = screens.first() && let Err(x) = d.update(Theme::new(&system, &set), set.clone(), *m) { note(&format!("dock: {x}")) }
        }
        true
    });
    drop(dock);
    bar.borrow_mut().restore();
    Ok(())
}
