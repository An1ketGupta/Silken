//! Paired Bluetooth devices, whether they are connected, and their battery where Windows or the device reports it.
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice, GenericAttributeProfile::*};
use windows::Devices::Enumeration::*;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind { Audio, Mouse, Keyboard, Phone, Computer, #[default] Other }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device { pub name: String, pub kind: Kind, pub connected: bool, pub battery: Option<u8> }

/// Paired devices, classic and low energy. Windows' own filters matter: with one written by hand it searches the air for 30 seconds.
fn filters() -> impl Iterator<Item = HSTRING> { [BluetoothDevice::GetDeviceSelectorFromPairingState(true), BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)].into_iter().flatten() }
const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const CONTAINER: &str = "System.Devices.Aep.ContainerId";
const MAJOR: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
const MINOR: &str = "System.Devices.Aep.Bluetooth.Cod.Minor";
const LOOK: &str = "System.Devices.Aep.Bluetooth.Le.Appearance";
const BATTERY: &str = "System.Devices.BatteryLife";

type Names = windows_collections::IIterable<HSTRING>;
fn names(all: &[&str]) -> Names { all.iter().map(|s| HSTRING::from(*s)).collect::<Vec<_>>().into() }
fn number(v: &IPropertyValue) -> Option<u32> { v.GetUInt32().or_else(|_| v.GetUInt16().map(Into::into)).or_else(|_| v.GetUInt8().map(Into::into)).ok() }
fn value(d: &DeviceInformation, name: &str) -> Option<IPropertyValue> { d.Properties().ok()?.Lookup(&HSTRING::from(name)).ok()?.cast().ok() }

fn kind(d: &DeviceInformation) -> Kind {
    let of = |n| value(d, n).and_then(|v| number(&v));
    match (of(MAJOR), of(LOOK)) {
        (Some(1), _) => Kind::Computer,
        (Some(2), _) => Kind::Phone,
        (Some(4), _) => Kind::Audio,
        (Some(5), _) => match of(MINOR).unwrap_or(0) >> 4 & 3 { 1 => Kind::Keyboard, 2 | 3 => Kind::Mouse, _ => Kind::Other },
        // Low energy devices use the numbers that the Bluetooth standard assigns.
        (_, Some(a)) => match (a >> 6, a & 63) { (1, _) => Kind::Phone, (2, _) => Kind::Computer, (15, 1) => Kind::Keyboard, (15, 2) => Kind::Mouse, (37, _) => Kind::Audio, _ => Kind::Other },
        _ => Kind::Other,
    }
}

/// From the standard battery service of low energy devices.
fn asked(id: &HSTRING) -> Option<u8> {
    let d = BluetoothLEDevice::FromIdAsync(id).ok()?.join().ok()?;
    // Asking must not wake a device that is resting.
    if d.ConnectionStatus().ok()? != BluetoothConnectionStatus::Connected { return None }
    let s = d.GetGattServicesForUuidWithCacheModeAsync(GattServiceUuids::Battery().ok()?, BluetoothCacheMode::Cached).ok()?.join().ok()?.Services().ok()?.GetAt(0).ok()?;
    let c = s.GetCharacteristicsForUuidWithCacheModeAsync(GattCharacteristicUuids::BatteryLevel().ok()?, BluetoothCacheMode::Cached).ok()?.join().ok()?.Characteristics().ok()?.GetAt(0).ok()?;
    let v = DataReader::FromBuffer(&c.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached).ok()?.join().ok()?.Value().ok()?).ok()?.ReadByte().ok();
    let _ = (s.Close(), d.Close());
    v
}
/// What Windows has noted for the device as a whole.
fn noted(d: &DeviceInformation) -> Option<u8> {
    let id = value(d, CONTAINER)?.GetGuid().ok()?;
    let c = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(&HSTRING::from(format!("{{{id:?}}}")), &names(&[BATTERY]), DeviceInformationKind::DeviceContainer).ok()?.join().ok()?;
    number(&value(&c, BATTERY)?).map(|n| n as u8)
}

/// Lists them on a thread of its own, as some answers take a second: first without batteries, then with them if there are any.
pub(crate) fn find(tell: impl Fn(Vec<Device>, bool) + Send + 'static) {
    let look = move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let all = filters().filter_map(|f| DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&f, &names(&[CONNECTED, CONTAINER, MAJOR, MINOR, LOOK]), DeviceInformationKind::AssociationEndpoint).and_then(|r| r.join()).ok());
        let mut found: Vec<(Device, DeviceInformation)> = all.flatten().filter(|d| d.Pairing().and_then(|p| p.IsPaired()).unwrap_or(false)).filter_map(|d| {
            let name = d.Name().ok()?.to_string();
            let connected = value(&d, CONNECTED).and_then(|v| v.GetBoolean().ok()).unwrap_or(false);
            (!name.is_empty()).then(|| (Device { name, kind: kind(&d), connected, battery: None }, d))
        }).collect();
        // Those in use first. Some devices are paired in both ways and would appear twice.
        found.sort_by(|a, b| (!a.0.connected, &a.0.name).cmp(&(!b.0.connected, &b.0.name)));
        let mut seen = vec![];
        found.retain(|d| { let new = !seen.contains(&d.0.name); seen.push(d.0.name.clone()); new });
        let list = |f: &[(Device, DeviceInformation)]| f.iter().map(|d| d.0.clone()).collect::<Vec<_>>();
        let waiting = found.iter().any(|d| d.0.connected);
        tell(list(&found), !waiting);
        if !waiting { return }
        for (d, info) in found.iter_mut().filter(|d| d.0.connected) { d.battery = noted(info).or_else(|| asked(&info.Id().ok()?)).filter(|b| *b <= 100) }
        tell(list(&found), true)
    };
    let _ = std::thread::Builder::new().name("paired".into()).spawn(look);
}

/// Runs `changed` when a device is connected, disconnected, paired or removed.
pub(crate) struct Paired(Vec<DeviceWatcher>);
impl Paired {
    pub fn watch(changed: impl Fn() + Clone + Send + 'static) -> Self { Self(filters().filter_map(|f| Self::one(&f, changed.clone()).ok()).collect()) }
    fn one(filter: &HSTRING, changed: impl Fn() + Clone + Send + 'static) -> Result<DeviceWatcher> {
        let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(filter, &names(&[CONNECTED]), DeviceInformationKind::AssociationEndpoint)?;
        // Windows first reports every device that is already there.
        let settled = |w: &Option<DeviceWatcher>| w.as_ref().is_some_and(|w| w.Status() == Ok(DeviceWatcherStatus::EnumerationCompleted));
        let (a, b, c) = (changed.clone(), changed.clone(), changed);
        w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |w, _| { if settled(&w) { a() } Ok(()) }))?;
        w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |w, _| { if settled(&w) { b() } Ok(()) }))?;
        w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, _| { c(); Ok(()) }))?;
        w.Start()?;
        Ok(w)
    }
}
impl Drop for Paired { fn drop(&mut self) { for w in &self.0 { let _ = w.Stop(); } } }
