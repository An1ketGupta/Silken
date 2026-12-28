//! Slow work, kept off the UI thread. Answers come back as events.
use crate::{apps, background, icons::{self, Wanted}, events::{Event, post}, startup::{renew, startup}, wallpaper};
use shell_core::{apps::App, fullscreen::Rect, pixels::Dress, scene::Picture};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc::{Sender, channel}};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};

/// A file that is written off the UI thread. Only what was put here last is, so nothing old can come after it.
#[derive(Clone)]
pub struct Saved { path: PathBuf, text: Arc<Mutex<Option<String>>> }
impl Saved {
    pub fn new(path: PathBuf) -> Self { Self { path, text: Arc::default() } }
    pub fn put(&self, text: String) { *self.text.lock().unwrap() = Some(text) }
    /// Writes what is waiting, if anything is.
    pub fn write(&self) {
        let mut text = self.text.lock().unwrap();
        // If it can't be written now, it may be the next time.
        if text.as_ref().is_some_and(|t| shell_core::store::save_bytes(&self.path, t.as_bytes()).is_ok()) { *text = None }
    }
}

pub enum Job { ListWindows, /** Writes a file. */ Save(Saved), /** Finds the apps with an icon beside the clock. */ ListBackground, Icon(App, u32), /** An icon with something around it. */ Dressed(App, u32, Dress), Launch(App), /** Is a window in this area? */ Covered(Rect), /** Shows our wallpaper or the user's own. Nothing means only finding out whether we could. */ Wallpaper(Option<wallpaper::Ask>), /** Minimises everything, or brings it back. */ Desktop, /** Finds the main colour of the wallpaper. */ WallColour, /** Makes small pictures of themes' wallpapers. */ Scenes(Vec<(Scene, Picture)>), /** Finds what the dock needs to know about an app, and has it pinned there. */ PinToDock(App), Open(String), OpenWith(App, Vec<String>), /** Reads or changes starting with Windows. The flag is for tests. */ Startup(Option<bool>, bool), /** Brings what starts us with Windows up to date. */ RenewStartup }

/// Which small picture: the theme, whether it is dark, and the size.
pub type Scene = (&'static str, bool, (u32, u32));

#[derive(Clone)]
pub struct Worker { jobs: Sender<Job>, icons: Sender<Wanted> }

impl Worker {
    /// `dir` is where finished icons are kept.
    pub fn start(dir: &Path) -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("worker".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            let (mut known, mut wall) = (apps::Known::default(), wallpaper::Seen::default());
            let mut waiting = VecDeque::new();
            while let Some(job) = waiting.pop_front().or_else(|| rx.recv().ok()) {
                match job {
                    Job::Save(f) => f.write(),
                    Job::ListWindows => post(Event::WindowList(known.list())),
                    Job::ListBackground => post(Event::Background(background::list())),
                    Job::Icon(app, size) => if let Some(pixels) = apps::icon(&app, size) { post(Event::Icon { app, size, pixels, dressed: None }) },
                    Job::Dressed(..) => {} // See `send`.
                    Job::Covered(r) => post(Event::Covered(apps::covered(r))),
                    Job::Wallpaper(None) => post(Event::Wallpaper(wallpaper::look())),
                    Job::Wallpaper(Some(a)) => {
                        // Someone looking through the themes only needs the last one.
                        waiting.extend(rx.try_iter());
                        if !waiting.iter().any(|j| matches!(j, Job::Wallpaper(Some(_)))) { post(Event::Wallpaper(wallpaper::show(&a).unwrap_or(wallpaper::Wall::Moving))) }
                    }
                    Job::Scenes(all) => post(Event::Scenes(all.into_iter().filter_map(|(k, p)| Some((k, crate::picture::of_theme(&p, k.1, k.2)?))).collect())),
                    Job::WallColour => post(Event::WallColour(wall.colour())),
                    Job::Desktop => apps::toggle_desktop(),
                    Job::Launch(app) => { apps::launch(&app); }
                    Job::PinToDock(app) => post(Event::PinToDock(apps::whole(app))),
                    Job::OpenWith(app, files) => { apps::open_with(&app, &files); }
                    Job::RenewStartup => renew(),
                    Job::Startup(set, test) => post(Event::Startup(startup(set, test))),
                    Job::Open(target) => { apps::open(&target); }
                }
            }
        }).expect("start worker thread");
        Self { jobs: tx, icons: icons::start(dir) }
    }
    pub fn send(&self, j: Job) {
        if let Job::Dressed(app, size, how) = j { let _ = self.icons.send((app, size, how)); } else { let _ = self.jobs.send(j); }
    }
}
