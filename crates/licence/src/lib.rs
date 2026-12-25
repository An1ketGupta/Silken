//! The trial and the licence: keeps them on disk and asks the shop. The rules are in `shell_core::licence`.
#![forbid(unsafe_code)]
mod shop;
#[cfg(test)]
mod tests;

use platform::{Event, events::post, secret, system};
use shell_core::licence::{Ask, Record, Reply, Stand, View, tail, tidy_key};
use shell_core::{product::Shop, store::save_bytes};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// A question for the shop: the key, and the device name or the activation it is about.
type Question = (Ask, String, String);

pub struct Licence {
    file: PathBuf,
    record: Record,
    sold: bool,
    /// Pretend that this many more days have passed, for testing. It can only shorten a trial.
    ahead: u64,
    questions: Sender<Question>,
    /// What we are waiting for.
    asked: Option<Ask>,
    last_check: u64,
    message: String,
}

impl Licence {
    /// Reads the licence, or starts the trial. `ahead` pretends that days have passed.
    pub fn open(dir: &Path, shop: Option<Shop>, ahead: Option<u64>) -> Self {
        let file = dir.join("licence.bin");
        let record = read(&file);
        let new = record.is_none();
        let (questions, rx) = channel();
        let sold = shop.is_some() || ahead.is_some();
        // Its own thread, because the internet can take half a minute.
        if let Some(shop) = shop { std::thread::Builder::new().name("shop".into()).spawn(move || answer(&shop, rx)).expect("start shop thread"); }
        let mut l = Self { file, record: record.unwrap_or_else(|| Record::new(system::now(), system::random_id())), sold, ahead: ahead.unwrap_or(0) * 86_400, questions, asked: None, last_check: 0, message: String::new() };
        let begun = l.record.begin(system::now(), sold);
        if new || begun { l.save() }
        l
    }

    fn now(&self) -> u64 { system::now() + self.ahead }
    pub fn stand(&self) -> Stand { self.record.stand(self.now(), self.sold) }
    pub fn view(&self) -> View {
        View { stand: self.stand(), busy: matches!(self.asked, Some(Ask::Activate | Ask::Deactivate)), message: self.message.clone(), key: self.record.key.as_ref().map(|k| tail(&k.key)).unwrap_or_default() }
    }
    /// The whole key, for the user to copy.
    pub fn key(&self) -> Option<&str> { self.record.key.as_ref().map(|k| k.key.as_str()) }
    /// Milliseconds until the trial's next day.
    pub fn next(&self) -> Option<u32> { self.record.next(self.now(), self.sold).map(|s| s as u32 * 1000 + 500) }

    /// Whether to show the one reminder now.
    pub fn remind(&mut self) -> bool { let yes = self.record.remind(self.now(), self.sold); if yes { self.save() } yes }
    /// Whether the window about the end of the trial was already seen.
    pub fn told(&self) -> bool { self.record.told }
    pub fn tell(&mut self) { if !self.record.told { self.record.told = true; self.save() } }

    pub fn activate(&mut self, typed: &str) {
        if self.asked.is_some_and(|a| a != Ask::Check) { return }
        match tidy_key(typed) {
            None => self.message = if typed.trim().is_empty() { "Paste the key from your email first." } else { "This doesn't look like a licence key. Copy it from your email again, all of it." }.into(),
            Some(key) => { let device = self.record.device.clone(); self.ask(Ask::Activate, key, device) }
        }
    }
    pub fn deactivate(&mut self) {
        if self.asked.is_some_and(|a| a != Ask::Check) { return }
        if let Some(k) = &self.record.key { let (key, instance) = (k.key.clone(), k.instance.clone()); self.ask(Ask::Deactivate, key, instance) }
    }
    /// Asks whether the key was refunded, if it is time to. Call it at the start and when the PC wakes up.
    pub fn check(&mut self) {
        let now = self.now();
        if self.asked.is_some() || !self.record.due(now, self.last_check) { return }
        self.last_check = now;
        if let Some(k) = &self.record.key { let (key, instance) = (k.key.clone(), k.instance.clone()); self.ask(Ask::Check, key, instance) }
    }
    fn ask(&mut self, what: Ask, key: String, about: String) {
        self.message.clear();
        if self.questions.send((what, key, about)).is_ok() { self.asked = Some(what) } else { self.message = "Licences aren't on sale yet.".into() }
    }

    /// Takes in what the shop answered.
    pub fn answer(&mut self, what: Ask, reply: &Reply) {
        let current = self.asked == Some(what);
        if current { self.asked = None }
        // A check that was overtaken by a new key or a deactivation says nothing about what is there now.
        if what == Ask::Check && !current { return }
        let before = self.record.clone();
        let said = self.record.answer(what, reply.clone(), self.now());
        if what != Ask::Check { self.message = said.unwrap_or_default().into() }
        if self.record != before { self.save() }
    }

    fn save(&mut self) {
        let saved = toml::to_string(&self.record).ok().and_then(|t| secret::lock(t.as_bytes()).ok()).is_some_and(|b| save_bytes(&self.file, &b).is_ok());
        if !saved { self.message = "The licence could not be saved on this PC. Check that the disk isn't full.".into() }
    }
}

/// None if there is no usable record. A damaged one is kept beside it, for support.
fn read(file: &Path) -> Option<Record> {
    let bytes = std::fs::read(file).ok()?;
    let text = secret::unlock(&bytes).ok().and_then(|b| String::from_utf8(b).ok());
    let record = text.and_then(|t| toml::from_str(&t).ok());
    if record.is_none() { let _ = std::fs::rename(file, file.with_extension("bad")); }
    record
}

fn answer(shop: &Shop, questions: Receiver<Question>) {
    for (what, key, about) in questions {
        post(Event::Licence(what, match what { Ask::Activate => shop::activate(shop, &key, &about), Ask::Check => shop::check(shop, &key, &about), Ask::Deactivate => shop::deactivate(shop, &key, &about) }));
    }
}
