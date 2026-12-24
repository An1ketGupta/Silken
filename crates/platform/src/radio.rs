//! Wi-Fi and Bluetooth switches. Used only on the status thread.
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::{Radio as Device, RadioAccessStatus, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air { Wifi, Bluetooth }

/// What Windows says about one kind of radio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Radio {
    pub on: bool,
    /// We asked for a change that hasn't finished.
    pub changing: bool,
    /// Turned off by a hardware switch or the firmware, so software can't turn it on.
    pub locked: bool,
}

struct Found { kind: Air, device: Device, token: i64 }

pub(crate) struct Radios { found: Vec<Found>, asked: Vec<(Air, bool)>, watcher: Option<DeviceWatcher> }

impl Radios {
    /// `changed` runs when a radio is switched, by anyone; `moved` when one is added or removed.
    pub fn new(changed: impl Fn() + Clone + Send + 'static, moved: impl Fn() + Clone + Send + 'static) -> Self {
        let mut me = Self { found: vec![], asked: vec![], watcher: watch(moved).ok() };
        me.find(changed);
        me
    }

    /// Lists the radios again.
    pub fn find(&mut self, changed: impl Fn() + Clone + Send + 'static) {
        self.forget();
        let Ok(all) = Device::GetRadiosAsync().and_then(|r| r.join()) else { return };
        for device in all {
            let kind = match device.Kind() { Ok(RadioKind::WiFi) => Air::Wifi, Ok(RadioKind::Bluetooth) => Air::Bluetooth, _ => continue };
            let f = changed.clone();
            if let Ok(token) = device.StateChanged(&TypedEventHandler::new(move |_, _| { f(); Ok(()) })) { self.found.push(Found { kind, device, token }) }
        }
    }
    fn forget(&mut self) { for f in self.found.drain(..) { let _ = f.device.RemoveStateChanged(f.token); } }

    pub fn read(&self, kind: Air) -> Option<Radio> {
        let states: Vec<_> = self.found.iter().filter(|f| f.kind == kind).filter_map(|f| f.device.State().ok()).collect();
        if states.is_empty() { return None }
        let on = states.contains(&RadioState::On);
        let changing = self.asked.contains(&(kind, !on));
        Some(Radio { on, changing, locked: states.iter().all(|s| *s == RadioState::Disabled) })
    }

    /// Asks Windows to switch every radio of this kind. `done` runs once it has answered, whatever the answer.
    pub fn set(&mut self, kind: Air, on: bool, done: impl Fn() + Clone + Send + 'static) {
        self.answered(kind);
        // Desktop apps are allowed by default. If the user said no, the switch simply stays as it is.
        if Device::RequestAccessAsync().and_then(|r| r.join()).is_ok_and(|a| a == RadioAccessStatus::DeniedByUser) { return }
        let to = if on { RadioState::On } else { RadioState::Off };
        for f in self.found.iter().filter(|f| f.kind == kind) {
            let done = done.clone();
            if f.device.SetStateAsync(to).and_then(|r| r.when(move |_| done())).is_ok() { self.asked.push((kind, on)) }
        }
    }
    pub fn answered(&mut self, kind: Air) { self.asked.retain(|a| a.0 != kind) }
}
impl Drop for Radios {
    fn drop(&mut self) {
        self.forget();
        if let Some(w) = &self.watcher { let _ = w.Stop(); }
    }
}

/// Reports radios that come and go, such as a Bluetooth adapter being plugged in.
fn watch(moved: impl Fn() + Clone + Send + 'static) -> Result<DeviceWatcher> {
    let w = DeviceInformation::CreateWatcherAqsFilter(&Device::GetDeviceSelector()?)?;
    // Windows first reports every radio that is already there. Those are listed separately.
    let settled = |w: &Option<DeviceWatcher>| w.as_ref().is_some_and(|w| w.Status() == Ok(DeviceWatcherStatus::EnumerationCompleted));
    let (a, b) = (moved.clone(), moved);
    w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |w, _| { if settled(&w) { a() } Ok(()) }))?;
    w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, _| { b(); Ok(()) }))?;
    // Without this one Windows doesn't report the other two after the first listing.
    w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())))?;
    w.Start()?;
    Ok(w)
}
