//! Slow work, kept off the UI thread. Answers come back as events.
use crate::{apps, events::{Event, post}, startup::startup};
use shell_core::apps::App;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};

pub enum Job { ListWindows, Icon(App, u32), Launch(App), Open(String), OpenWith(App, Vec<String>), /** Reads or changes starting with Windows. The flag is for tests. */ Startup(Option<bool>, bool) }

#[derive(Clone)]
pub struct Worker(Sender<Job>);

impl Worker {
    pub fn start() -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("worker".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
            let mut known = apps::Known::default();
            while let Ok(job) = rx.recv() {
                match job {
                    Job::ListWindows => post(Event::WindowList(known.list())),
                    Job::Icon(app, size) => if let Some(pixels) = apps::icon(&app, size) { post(Event::Icon { app, size, pixels }) },
                    Job::Launch(app) => { apps::launch(&app); }
                    Job::OpenWith(app, files) => { apps::open_with(&app, &files); }
                    Job::Startup(set, test) => post(Event::Startup(startup(set, test))),
                    Job::Open(target) => { apps::open(&target); }
                }
            }
        }).expect("start worker thread");
        Self(tx)
    }
    pub fn send(&self, j: Job) { let _ = self.0.send(j); }
}
