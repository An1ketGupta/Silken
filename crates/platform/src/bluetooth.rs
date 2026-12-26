//! Lists, pairs and connects Bluetooth devices.
use crate::nearby::{Ask, Do, Report, next};
use crate::radio::Air;
use shell_core::nearby::*;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::Devices::Enumeration::*;
use windows::Foundation::{Deferral, IReference, IReferenceArray, TypedEventHandler};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::{Audio::*, KernelStreaming::*};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VT_CLSID;
use windows::core::*;

const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const PAIRED: &str = "System.Devices.Aep.IsPaired";
const CAN_PAIR: &str = "System.Devices.Aep.CanPair";
const ADDRESS: &str = "System.Devices.Aep.DeviceAddress";
const BODY: &str = "System.Devices.Aep.ContainerId";
const SORT: &str = "System.Devices.Aep.Category";
/// Both kinds of Bluetooth, the classic one and Low Energy.
const BOTH: &str = "System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\"";
const CONTAINER: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
/// How long a device gets to answer.
const CONNECT: Duration = Duration::from_secs(12);

fn value<T: RuntimeType + 'static>(i: &DeviceInformation, name: &str) -> Option<T> { i.Properties().ok()?.Lookup(&name.into()).ok()?.cast::<IReference<T>>().ok()?.Value().ok() }
fn yes(i: &DeviceInformation, name: &str) -> bool { value(i, name).unwrap_or(false) }
fn body(i: &DeviceInformation) -> Option<GUID> { value::<GUID>(i, BODY).filter(|g| *g != GUID::zeroed()) }
fn words(i: &DeviceInformation) -> Vec<String> {
    let read = || -> Result<Vec<String>> { Ok(i.Properties()?.Lookup(&SORT.into())?.cast::<IReferenceArray<HSTRING>>()?.Value()?.iter().map(|s| s.to_string()).collect()) };
    read().unwrap_or_default()
}

/// The sound inputs and outputs that Windows keeps for paired headphones, also while they are away.
fn sounds(mut each: impl FnMut(&IMMDeviceEnumerator, &IMMDevice, GUID)) -> Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
        for i in 0..all.GetCount()? {
            let d = all.Item(i)?;
            let Ok(v) = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&CONTAINER)) else { continue };
            let v = &v.Anonymous.Anonymous;
            if v.vt == VT_CLSID && let Some(g) = (v.Anonymous.puuid as *const GUID).as_ref() { each(&e, &d, *g) }
        }
    }
    Ok(())
}
/// Asks the driver of these headphones to connect or let go. Whether it worked shows later.
fn call(of: GUID, connect: bool) -> bool {
    let id = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: if connect { KSPROPERTY_ONESHOT_RECONNECT.0 } else { KSPROPERTY_ONESHOT_DISCONNECT.0 } as u32, Flags: KSPROPERTY_TYPE_GET } } };
    let mut any = false;
    let _ = sounds(|e, d, g| if g == of {
        let ask = || -> Result<()> { unsafe {
            let to = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None)?.GetConnector(0)?.GetDeviceIdConnectedTo()?;
            let driver = e.GetDevice(to);
            CoTaskMemFree(Some(to.0 as _));
            let mut n = 0;
            driver?.Activate::<IKsControl>(CLSCTX_ALL, None)?.KsProperty(&id, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n)
        } };
        any |= ask().is_ok();
    });
    any
}

enum Doing { Connecting, Leaving, Pairing }
struct Try { key: String, doing: Doing, until: Option<Instant> }

struct Devices { tx: Sender<Ask>, watcher: Option<DeviceWatcher>, all: Vec<DeviceInformation>, sounds: Vec<GUID>, now: Around, busy: Option<Try>, asked: Option<(DevicePairingRequestedEventArgs, Deferral)> }

impl Devices {
    fn new(tx: Sender<Ask>) -> Self {
        let mut me = Self { watcher: watch(&tx).ok(), tx, all: vec![], sounds: vec![], now: Around::default(), busy: None, asked: None };
        me.now.searching = me.watcher.is_some();
        me.find_sounds();
        me
    }
    fn find_sounds(&mut self) { let mut v = vec![]; let _ = sounds(|_, _, g| v.push(g)); self.sounds = v }
    fn device(&self, key: &str) -> Option<&DeviceInformation> { self.all.iter().find(|i| i.Id().is_ok_and(|x| x == key)) }

    fn list(&mut self) {
        let seen = self.all.iter().filter_map(|i| {
            let (name, key, paired) = (i.Name().ok()?.to_string(), i.Id().ok()?.to_string(), yes(i, PAIRED));
            if name.trim().is_empty() || !paired && !yes(i, CAN_PAIR) { return None }
            let of = body(i);
            let tie = if self.busy.as_ref().is_some_and(|b| b.key == key) { Tie::Busy } else if paired && yes(i, CONNECTED) { Tie::Connected } else if paired { Tie::Known } else { Tie::New };
            let calls = paired && of.is_some_and(|g| self.sounds.contains(&g));
            let sort = match sort(&words(i)) { Sort::Other if calls => Sort::Audio, s => s };
            Some(Seen { near: Near { key, name, tie, kind: Kind::Device { sort, calls } }, address: value::<HSTRING>(i, ADDRESS).map(|a| a.to_string()).unwrap_or_else(|| i.Id().unwrap_or_default().to_string()), body: of.map_or(String::new(), |g| format!("{g:?}")) })
        }).collect();
        self.now.found = Found::List(settle(self.now.all(), once(seen)));
    }

    /// Whether Windows now says what we asked for.
    fn check(&mut self) {
        let Some(t) = &self.busy else { return };
        let on = self.device(&t.key).is_some_and(|i| yes(i, CONNECTED));
        let (ok, late) = (match t.doing { Doing::Connecting => on, Doing::Leaving => !on, Doing::Pairing => return }, t.until.is_some_and(|u| u <= Instant::now()));
        if ok || late { let t = self.busy.take().unwrap(); if !ok && matches!(t.doing, Doing::Connecting) { self.now.problem = Some((t.key, Problem::Connect)) } }
    }

    fn call(&mut self, key: String, connect: bool) {
        if self.busy.is_some() { return }
        self.now.problem = None;
        let Some(of) = self.device(&key).and_then(body) else { return };
        if call(of, connect) { self.busy = Some(Try { key, doing: if connect { Doing::Connecting } else { Doing::Leaving }, until: Some(Instant::now() + CONNECT) }) }
        else { self.now.problem = Some((key, Problem::Connect)) }
    }

    fn pair(&mut self, key: String) {
        if self.busy.is_some() { return }
        (self.now.problem, self.now.question) = (None, None);
        let Some(d) = self.device(&key) else { return };
        let start = || -> Result<()> {
            let p = d.Pairing()?.Custom()?;
            let (tx, k) = (self.tx.clone(), key.clone());
            p.PairingRequested(&TypedEventHandler::new(move |_, a: Ref<DevicePairingRequestedEventArgs>| {
                let a = a.ok()?;
                // Pressing the device in our list was the user's yes. Anything with a number is shown first.
                if a.PairingKind()? == DevicePairingKinds::ConfirmOnly { return a.Accept() }
                let _ = tx.send(Ask::Question(k.clone(), a.clone(), a.GetDeferral()?));
                Ok(())
            }))?;
            let (tx, k) = (self.tx.clone(), key.clone());
            use DevicePairingKinds as K;
            p.PairAsync(K::ConfirmOnly | K::DisplayPin | K::ProvidePin | K::ConfirmPinMatch)?.when(move |r| {
                let ok = r.and_then(|r| r.Status()).is_ok_and(|s| [DevicePairingResultStatus::Paired, DevicePairingResultStatus::AlreadyPaired].contains(&s));
                let _ = tx.send(Ask::Paired(k, ok));
            })
        };
        if start().is_ok() { self.busy = Some(Try { key, doing: Doing::Pairing, until: None }) } else { self.now.problem = Some((key, Problem::Pair)) }
    }
    fn question(&mut self, key: String, a: DevicePairingRequestedEventArgs, d: Deferral) {
        let pin = a.Pin().unwrap_or_default().to_string();
        let q = match a.PairingKind() {
            Ok(DevicePairingKinds::ConfirmPinMatch) => Question::Same(pin),
            Ok(DevicePairingKinds::ProvidePin) => Question::Enter,
            // It is typed on the device, so there is nothing more to wait for here.
            Ok(DevicePairingKinds::DisplayPin) => { let _ = a.Accept(); let _ = d.Complete(); self.now.question = Some((key, Question::Show(pin))); return }
            _ => { let _ = d.Complete(); return }
        };
        (self.now.question, self.asked) = (Some((key, q)), Some((a, d)));
    }
    /// Without an answer, Windows takes it as a no.
    fn answer(&mut self, yes: Option<String>) {
        self.now.question = None;
        let Some((a, d)) = self.asked.take() else { return };
        match yes { Some(pin) if !pin.is_empty() => { let _ = a.AcceptWithPin(&pin.into()); } Some(_) => { let _ = a.Accept(); } None => {} }
        let _ = d.Complete();
    }
}
impl Drop for Devices { fn drop(&mut self) { self.answer(None); if let Some(w) = &self.watcher { let _ = w.Stop(); } } }

fn watch(tx: &Sender<Ask>) -> Result<DeviceWatcher> {
    let wanted: Vec<HSTRING> = [CONNECTED, PAIRED, CAN_PAIR, ADDRESS, BODY, SORT].map(HSTRING::from).into();
    let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&BOTH.into(), &windows_collections::IIterable::<HSTRING>::from(wanted), DeviceInformationKind::AssociationEndpoint)?;
    let (a, b, c, d) = (tx.clone(), tx.clone(), tx.clone(), tx.clone());
    w.Added(&TypedEventHandler::new(move |_, i: Ref<DeviceInformation>| { let _ = a.send(Ask::Seen(i.ok()?.clone())); Ok(()) }))?;
    w.Updated(&TypedEventHandler::new(move |_, i: Ref<DeviceInformationUpdate>| { let _ = b.send(Ask::Updated(i.ok()?.clone())); Ok(()) }))?;
    w.Removed(&TypedEventHandler::new(move |_, i: Ref<DeviceInformationUpdate>| { let _ = c.send(Ask::Gone(i.ok()?.clone())); Ok(()) }))?;
    w.EnumerationCompleted(&TypedEventHandler::new(move |_, _| { let _ = d.send(Ask::Listed); Ok(()) }))?;
    w.Start()?;
    Ok(w)
}

pub(crate) fn run(tx: Sender<Ask>, rx: Receiver<Ask>) {
    let mut report = Report::new(Air::Bluetooth);
    let mut d = Devices::new(tx);
    loop {
        let Some(first) = next(&rx, d.busy.as_ref().and_then(|b| b.until)) else { d.check(); d.list(); report.tell(&d.now); continue };
        // Paired devices arrive one by one, in a few milliseconds. Show them together, or the first one would keep the first place.
        if matches!(first, Ask::Seen(_)) && report.fresh() { std::thread::sleep(Duration::from_millis(120)) }
        for a in std::iter::once(first).chain(rx.try_iter()) {
            match a {
                Ask::Stop => return,
                Ask::Seen(i) => d.all.push(i),
                Ask::Updated(u) => if let Some(i) = u.Id().ok().and_then(|id| d.device(&id.to_string())) { let _ = i.Update(&u); },
                Ask::Gone(u) => if let Ok(id) = u.Id() { d.all.retain(|i| i.Id().is_ok_and(|x| x != id)) },
                Ask::Listed => d.now.searching = false,
                Ask::Question(k, a, w) => d.question(k, a, w),
                Ask::Paired(k, ok) => {
                    (d.busy, d.now.question, d.asked) = (None, None, None);
                    if !ok { d.now.problem = Some((k, Problem::Pair)) }
                    d.find_sounds();
                }
                Ask::Do(Do::Connect(k)) => d.call(k, true),
                Ask::Do(Do::Disconnect(k)) => d.call(k, false),
                Ask::Do(Do::Pair(k)) => d.pair(k),
                Ask::Do(Do::Answer(a)) => d.answer(a),
                _ => {}
            }
        }
        d.check();
        d.list();
        report.tell(&d.now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only looks, and prints no names.
    #[test]
    #[ignore = "searches for Bluetooth devices around this PC"]
    fn bluetooth_nearby_live() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let (tx, rx) = std::sync::mpsc::channel();
        let mut d = Devices::new(tx);
        let end = Instant::now() + Duration::from_secs(6);
        while let Some(a) = next(&rx, Some(end)) {
            match a { Ask::Seen(i) => d.all.push(i), Ask::Updated(u) => if let Some(i) = d.device(&u.Id().unwrap().to_string()) { i.Update(&u).unwrap() }, Ask::Listed => println!("listed"), _ => {} }
        }
        d.list();
        for n in d.now.all() { println!("{:?} {:?}", n.tie, n.kind) }
        println!("{} seen, {} listed, {} sound devices", d.all.len(), d.now.all().len(), d.sounds.len());
        assert!(d.watcher.is_some());
    }
}
