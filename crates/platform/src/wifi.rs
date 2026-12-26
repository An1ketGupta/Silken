//! Lists and joins Wi-Fi networks through Windows' WLAN service.
use crate::nearby::{Ask, Do, Report, next};
use crate::radio::Air;
use crate::{text, wide};
use shell_core::nearby::*;
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::*;
use windows::core::{GUID, PCWSTR, PWSTR};

const SCAN: Duration = Duration::from_secs(8);
const CONNECT: Duration = Duration::from_secs(30);

struct Net { near: Near, ssid: DOT11_SSID, profile: Option<String>, method: Option<Method> }

/// How to put the saved networks back if a password turns out to be wrong.
enum Undo { Nothing, Delete, Restore { xml: String, flags: u32 } }
struct Try { key: String, profile: String, undo: Undo, lock: Lock, until: Instant }

struct Wifi { h: HANDLE, card: GUID, heard: *mut Sender<Ask>, nets: Vec<Net>, now: Around, busy: Option<Try>, scan: Option<Instant> }

unsafe extern "system" fn heard(d: *mut L2_NOTIFICATION_DATA, to: *mut c_void) {
    let (d, to) = unsafe { (&*d, &*(to as *const Sender<Ask>)) };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM { return }
    #[allow(non_upper_case_globals)]
    let a = match WLAN_NOTIFICATION_ACM(d.NotificationCode as i32) {
        wlan_notification_acm_scan_complete | wlan_notification_acm_scan_fail => Ask::Scanned,
        wlan_notification_acm_connection_complete if d.dwDataSize as usize >= size_of::<WLAN_CONNECTION_NOTIFICATION_DATA>() => {
            let c = unsafe { &*(d.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA) };
            Ask::Done { profile: text(&c.strProfileName), reason: c.wlanReasonCode }
        }
        wlan_notification_acm_scan_list_refresh | wlan_notification_acm_disconnected | wlan_notification_acm_connection_complete | wlan_notification_acm_profile_change => Ask::Changed,
        _ => return,
    };
    let _ = to.send(a);
}

/// The words of a WLAN profile for what Windows reports. None for what we leave to Windows.
fn method(n: &WLAN_AVAILABLE_NETWORK) -> Option<Method> {
    let cipher = match n.dot11DefaultCipherAlgorithm { DOT11_CIPHER_ALGO_CCMP => "AES", DOT11_CIPHER_ALGO_TKIP => "TKIP", DOT11_CIPHER_ALGO_GCMP_256 => "GCMP256", DOT11_CIPHER_ALGO_NONE => "none", _ => return None };
    match (n.dot11DefaultAuthAlgorithm, cipher) {
        (DOT11_AUTH_ALGO_80211_OPEN, "none") => Some(("open", cipher)),
        (_, "none") => None,
        (DOT11_AUTH_ALGO_OWE, _) => Some(("OWE", cipher)),
        (DOT11_AUTH_ALGO_WPA_PSK, _) => Some(("WPAPSK", cipher)),
        (DOT11_AUTH_ALGO_RSNA_PSK, _) => Some(("WPA2PSK", cipher)),
        (DOT11_AUTH_ALGO_WPA3_SAE, _) => Some(("WPA3SAE", cipher)),
        _ => None,
    }
}

impl Wifi {
    fn open(tx: Sender<Ask>) -> Option<Self> {
        unsafe {
            let (mut h, mut v, mut list) = (HANDLE::default(), 0, std::ptr::null_mut());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 { return None }
            // From here on, dropping it closes the handle.
            let mut me = Self { h, card: GUID::zeroed(), heard: Box::into_raw(Box::new(tx)), nets: vec![], now: Around::default(), busy: None, scan: None };
            if WlanEnumInterfaces(h, None, &mut list) != 0 { return None }
            let all = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize);
            let card = all.iter().find(|i| i.isState == wlan_interface_state_connected).or(all.first()).map(|i| i.InterfaceGuid);
            WlanFreeMemory(list as _);
            me.card = card?;
            WlanRegisterNotification(h, WLAN_NOTIFICATION_SOURCE_ACM, true, Some(heard), Some(me.heard as _), None, None);
            Some(me)
        }
    }

    fn scan(&mut self) {
        self.scan = (unsafe { WlanScan(self.h, &self.card, None, None, None) } == 0).then(|| Instant::now() + SCAN);
        self.now.searching = self.scan.is_some();
    }

    /// Reads the list again.
    fn list(&mut self) {
        let mut l = std::ptr::null_mut();
        let e = unsafe { WlanGetAvailableNetworkList(self.h, &self.card, 0, None, &mut l) };
        if e == ERROR_ACCESS_DENIED.0 { self.now.found = Found::Denied; self.now.searching = false; return }
        let mut nets: Vec<Net> = vec![];
        if e == 0 {
            let all = unsafe { std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) };
            for n in all { self.add(&mut nets, n) }
            unsafe { WlanFreeMemory(l as _) }
        }
        let near = nets.iter().map(|n| n.near.clone()).collect();
        self.nets = nets;
        self.now.found = Found::List(settle(self.now.all(), near));
    }
    fn add(&self, nets: &mut Vec<Net>, n: &WLAN_AVAILABLE_NETWORK) {
        let ssid = &n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)];
        // Hidden networks have no name, and one PC to another is not what we list.
        if ssid.iter().all(|b| *b == 0) || n.dot11BssType != dot11_BSS_type_infrastructure { return }
        let key: String = ssid.iter().map(|b| format!("{b:02x}")).collect();
        let profile = (n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0).then(|| text(&n.strProfileName));
        let method = method(n);
        let lock = match method { None => Lock::Other, Some(("open" | "OWE", _)) => Lock::Open, Some(_) => Lock::Password };
        let tie = if self.busy.as_ref().is_some_and(|b| b.key == key) { Tie::Busy } else if n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0 { Tie::Connected } else if profile.is_some() { Tie::Known } else { Tie::New };
        let new = Net { near: Near { name: String::from_utf8_lossy(ssid).into_owned(), tie, kind: Kind::Network { bars: bars(n.wlanSignalQuality), lock }, key }, ssid: n.dot11Ssid, profile, method };
        // Windows lists a network once for each way to join it.
        match nets.iter_mut().find(|o| o.near.key == new.near.key) {
            Some(old) => if new.near.tie < old.near.tie { *old = new },
            None => nets.push(new),
        }
    }

    fn fail(&mut self, key: &str, p: Problem) { self.now.problem = Some((key.into(), p)) }

    fn connect(&mut self, key: &str, password: Option<&str>) {
        if self.busy.is_some() { return }
        self.now.problem = None;
        let Some(i) = self.nets.iter().position(|n| n.near.key == key) else { return };
        let lock = match self.nets[i].near.kind { Kind::Network { lock, .. } => lock, Kind::Device { .. } => return };
        let (profile, undo) = match (&self.nets[i].profile, password) {
            (Some(p), None) => (p.clone(), Undo::Nothing),
            _ => match self.save(&self.nets[i], password) { Some(x) => x, None => return self.fail(key, Problem::Connect) },
        };
        let name = wide(&profile);
        let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), pDot11Ssid: std::ptr::null_mut(), pDesiredBssidList: std::ptr::null_mut(), dot11BssType: dot11_BSS_type_infrastructure, dwFlags: 0 };
        let ok = unsafe { WlanConnect(self.h, &self.card, &p, None) } == 0;
        self.busy = Some(Try { key: key.into(), profile, undo, lock, until: Instant::now() + CONNECT });
        if !ok { self.finish(false) }
    }

    /// Gives Windows a new network, or a saved one's new password. Returns its name there and how to undo it.
    fn save(&self, n: &Net, password: Option<&str>) -> Option<(String, Undo)> {
        let ssid = &n.ssid.ucSSID[..n.ssid.uSSIDLength as usize];
        let xml = |name: &str| Some(profile(name, ssid, n.method?, password));
        if let Some(name) = &n.profile {
            let undo = self.saved(name)?;
            let Undo::Restore { flags, .. } = undo else { return None };
            return (self.set(&xml(name)?, flags, true) == 0).then(|| (name.clone(), undo));
        }
        // Another network may have the same name. Windows itself then adds a number, too.
        for i in 1..10 {
            let name = if i == 1 { n.near.name.clone() } else { format!("{} {i}", n.near.name) };
            let mut e = self.set(&xml(&name)?, 0, false);
            // Some companies let people save networks only for themselves.
            if e == ERROR_ACCESS_DENIED.0 { e = self.set(&xml(&name)?, WLAN_PROFILE_USER, false) }
            if e != ERROR_ALREADY_EXISTS.0 { return (e == 0).then_some((name, Undo::Delete)) }
        }
        None
    }
    fn set(&self, xml: &str, flags: u32, over: bool) -> u32 {
        let mut why = 0;
        unsafe { WlanSetProfile(self.h, &self.card, flags, PCWSTR(wide(xml).as_ptr()), PCWSTR::null(), over, None, &mut why) }
    }
    /// The password stays encrypted in what Windows returns here. Only it can read it.
    fn saved(&self, name: &str) -> Option<Undo> {
        let (mut xml, mut flags) = (PWSTR::null(), 0);
        unsafe {
            if WlanGetProfile(self.h, &self.card, PCWSTR(wide(name).as_ptr()), None, &mut xml, Some(&mut flags), None) != 0 { return None }
            let s = xml.to_string().ok();
            WlanFreeMemory(xml.0 as _);
            Some(Undo::Restore { xml: s?, flags: flags & (WLAN_PROFILE_USER | WLAN_PROFILE_GROUP_POLICY) })
        }
    }

    fn finish(&mut self, ok: bool) {
        let Some(t) = self.busy.take() else { return };
        if ok { return }
        match t.undo {
            Undo::Nothing => {}
            Undo::Delete => unsafe { WlanDeleteProfile(self.h, &self.card, PCWSTR(wide(&t.profile).as_ptr()), None); },
            Undo::Restore { xml, flags } => { self.set(&xml, flags, true); }
        }
        self.fail(&t.key, if t.lock == Lock::Password { Problem::Password } else { Problem::Connect });
    }
}
impl Drop for Wifi {
    fn drop(&mut self) {
        // After this Windows no longer calls `heard`.
        unsafe { WlanCloseHandle(self.h, None); drop(Box::from_raw(self.heard)); }
    }
}

pub(crate) fn run(tx: Sender<Ask>, rx: Receiver<Ask>) {
    let mut report = Report::new(Air::Wifi);
    let Some(mut w) = Wifi::open(tx) else { return report.tell(&Around { found: Found::List(vec![]), ..Default::default() }) };
    // What Windows already knows comes first. A new search takes a few seconds.
    w.list();
    if w.now.found != Found::Denied { w.scan() }
    let mut open = true;
    while open || w.busy.is_some() {
        if open { report.tell(&w.now) }
        let until = [w.scan, w.busy.as_ref().map(|b| b.until)].into_iter().flatten().min();
        let first = next(&rx, until);
        let late = |t: Option<Instant>| t.is_some_and(|t| t <= Instant::now());
        if late(w.scan) { (w.scan, w.now.searching) = (None, false) }
        if late(w.busy.as_ref().map(|b| b.until)) { w.finish(false) }
        for a in first.into_iter().chain(rx.try_iter()) {
            match a {
                Ask::Stop => open = false,
                Ask::Scanned => (w.scan, w.now.searching) = (None, false),
                Ask::Done { profile, reason } => if w.busy.as_ref().is_some_and(|b| b.profile == profile) { w.finish(reason == WLAN_REASON_CODE_SUCCESS) },
                Ask::Do(Do::Connect(k)) => w.connect(&k, None),
                Ask::Do(Do::Join(k, p)) => w.connect(&k, Some(&p)),
                Ask::Do(Do::Disconnect(_)) => { w.now.problem = None; unsafe { WlanDisconnect(w.h, &w.card, None); } }
                _ => {}
            }
        }
        w.list();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only reads what Windows already knows, and prints no names. Windows may ask whether this program may use the location.
    /// cargo test -p platform nearby_live -- --ignored --nocapture
    #[test]
    #[ignore = "reads the networks around this PC"]
    fn wifi_nearby_live() {
        let (tx, rx) = std::sync::mpsc::channel();
        let Some(mut w) = Wifi::open(tx) else { println!("no Wi-Fi here"); return };
        w.list();
        let (before, start) = (w.nets.len(), Instant::now());
        w.scan();
        assert!(w.now.searching, "Windows searches when asked");
        let ended = loop { match rx.recv_timeout(SCAN.saturating_sub(start.elapsed())) { Ok(Ask::Scanned) => break true, Ok(_) => {} Err(_) => break false } };
        w.list();
        println!("{before} known before, {} after searching for {} ms, Windows said it ended: {ended}", w.nets.len(), start.elapsed().as_millis());
        if w.now.found == Found::Denied { println!("Windows doesn't let us look"); return }
        for n in &w.nets { println!("{:?} {:?} {:?}, profile {}", n.near.tie, n.near.kind, n.method, n.profile.is_some()) }
        let all = w.now.all();
        assert!(all.iter().filter(|n| n.tie == Tie::Connected).count() <= 1);
        assert!(all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| a.key != b.key)));
        if let Some(p) = w.nets.iter().find_map(|n| n.profile.as_deref()) { assert!(matches!(w.saved(p), Some(Undo::Restore { .. })), "a saved network can be put back") }
    }
}
