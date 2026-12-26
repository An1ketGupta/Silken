//! Networks and devices around us. Each kind has a thread of its own, which exists only while its list is open,
//! because Windows may keep us waiting: the first time, it asks the user whether we may look.
use crate::events::{Event, post};
use crate::radio::Air;
use crate::{bluetooth, wifi};
use shell_core::nearby::Around;
use std::sync::mpsc::{Sender, channel};
use std::time::Instant;
use windows::Devices::Enumeration::*;
use windows::Foundation::Deferral;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// What the user wants. The first text is always the key of the network or device.
/// Has no `Debug` on purpose, so a password can't end up in a log.
pub enum Do {
    /// To a saved network, one without a password, or a paired device.
    Connect(String),
    /// To a network with this password.
    Join(String, String),
    Disconnect(String),
    Pair(String),
    /// To a device's question: a number, nothing for yes, or no at all.
    Answer(Option<String>),
}

pub(crate) enum Ask {
    Do(Do), Stop,
    // From Wi-Fi.
    Scanned, Changed, Done { profile: String, reason: u32 },
    // From Bluetooth.
    Seen(DeviceInformation), Updated(DeviceInformationUpdate), Gone(DeviceInformationUpdate), Listed,
    Question(String, DevicePairingRequestedEventArgs, Deferral), Paired(String, bool),
}

/// Looks around until dropped, and reports as [`Event::Nearby`].
pub struct Nearby(Sender<Ask>);
impl Nearby {
    pub fn look(kind: Air) -> Self {
        let (tx, rx) = channel();
        let own = tx.clone();
        std::thread::Builder::new().name("nearby".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            match kind { Air::Wifi => wifi::run(own, rx), Air::Bluetooth => bluetooth::run(own, rx) }
            unsafe { CoUninitialize() }
        }).expect("start nearby thread");
        Self(tx)
    }
    pub fn tell(&self, d: Do) { let _ = self.0.send(Ask::Do(d)); }
}
/// A connection that is being made is still seen through, so that a wrong password isn't kept.
impl Drop for Nearby { fn drop(&mut self) { let _ = self.0.send(Ask::Stop); } }

/// Reports only what changed.
pub(crate) struct Report { kind: Air, last: Option<Around> }
impl Report {
    pub fn new(kind: Air) -> Self { Self { kind, last: None } }
    /// Nothing was reported yet.
    pub fn fresh(&self) -> bool { self.last.is_none() }
    pub fn tell(&mut self, now: &Around) {
        if self.last.as_ref() == Some(now) { return }
        self.last = Some(now.clone());
        post(Event::Nearby(self.kind, now.clone()));
    }
}

/// The next thing to do, or None when `until` has passed.
pub(crate) fn next(rx: &std::sync::mpsc::Receiver<Ask>, until: Option<Instant>) -> Option<Ask> {
    // We hold a sender ourselves, so the channel never closes.
    match until { Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())).ok(), None => rx.recv().ok() }
}
