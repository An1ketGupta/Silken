//! Battery, network, volume and media. One thread sleeps until Windows reports a
//! change, reads the new state, and posts it only if something is different.
use crate::brightness::Screen;
use crate::events::{Event, post};
use crate::radio::{Air, Radio, Radios};
use std::sync::{Arc, mpsc::{RecvTimeoutError, Sender, channel}};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Foundation::{EventHandler, TypedEventHandler};
use windows::Media::Control::*;
use windows::Networking::Connectivity::*;
use windows::System::Power::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{Endpoints::*, *};
use windows::Win32::System::{Com::*, WinRT::CreateStreamOverRandomAccessStream};
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network { Offline, Wired, Wifi { bars: u8 } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery { pub percent: u8, pub plugged_in: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume { pub percent: u8, pub muted: bool }
/// The picture of an album or video, square, as premultiplied BGRA pixels.
#[derive(PartialEq, Eq)]
pub struct Cover { pub size: u32, pub pixels: Vec<u8> }
impl std::fmt::Debug for Cover { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Cover({})", self.size) } }
/// Large enough for the Control Center at 200% scaling.
const COVER: u32 = 96;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Media { pub title: String, pub artist: String, pub playing: bool, /** Whether the player can skip. */ pub previous: bool, pub next: bool, pub cover: Option<Arc<Cover>> }

/// Radios and brightness are None when this PC lacks them, or while [`Watch::controls`] is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status { pub network: Network, pub battery: Option<Battery>, pub volume: Option<Volume>, pub media: Option<Media>, pub wifi: Option<Radio>, pub bluetooth: Option<Radio>, pub brightness: Option<u8> }

impl Default for Status { fn default() -> Self { Self { network: Network::Offline, battery: None, volume: None, media: None, wifi: None, bluetooth: None, brightness: None } } }

enum Ask {
    Refresh, Resend, NewDevice, NewSession, Track, TogglePlay, Skip(bool), Media(bool),
    Volume(u8), Mute,
    /// Watch radios and brightness.
    Controls(bool),
    /// The Control Center is open.
    Open(bool),
    NewRadios, Radio(Air, bool), RadioDone(Air),
    /// The screen reports this brightness, or should be set to it.
    Brightness(u8), Dim(u8),
}

#[derive(Clone)]
pub struct Watch(Sender<Ask>);

#[implement(IAudioEndpointVolumeCallback)]
struct OnVolume(Sender<Ask>);
impl IAudioEndpointVolumeCallback_Impl for OnVolume_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> { let _ = self.0.send(Ask::Refresh); Ok(()) }
}
#[implement(IMMNotificationClient)]
struct OnDevice(Sender<Ask>);
impl IMMNotificationClient_Impl for OnDevice_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia { let _ = self.0.send(Ask::NewDevice); }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

/// Volume of the current output device, with its change callback attached.
struct Speaker { volume: IAudioEndpointVolume, callback: IAudioEndpointVolumeCallback }
impl Speaker {
    fn new(e: &IMMDeviceEnumerator, tx: &Sender<Ask>) -> Result<Self> {
        unsafe {
            let volume: IAudioEndpointVolume = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
            let callback: IAudioEndpointVolumeCallback = OnVolume(tx.clone()).into();
            volume.RegisterControlChangeNotify(&callback)?;
            Ok(Self { volume, callback })
        }
    }
    fn read(&self) -> Option<Volume> {
        unsafe { Some(Volume { percent: (self.volume.GetMasterVolumeLevelScalar().ok()? * 100.).round() as u8, muted: self.volume.GetMute().ok()?.as_bool() }) }
    }
}
impl Speaker {
    fn set(&self, percent: u8) {
        unsafe {
            let _ = self.volume.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100., std::ptr::null());
            // Choosing a volume means wanting to hear it.
            if percent > 0 { let _ = self.volume.SetMute(false, std::ptr::null()); }
        }
    }
    fn toggle_mute(&self) { unsafe { if let Ok(m) = self.volume.GetMute() { let _ = self.volume.SetMute(!m.as_bool(), std::ptr::null()); } } }
}
impl Drop for Speaker { fn drop(&mut self) { unsafe { let _ = self.volume.UnregisterControlChangeNotify(&self.callback); } } }

type Session = GlobalSystemMediaTransportControlsSession;
struct Player { session: Session, tokens: (i64, i64), cover: RefCell<Option<Arc<Cover>>>, /** The cover may have changed, or come later than the title. */ look: RefCell<bool> }
impl Player {
    fn new(m: &GlobalSystemMediaTransportControlsSessionManager, tx: &Sender<Ask>) -> Result<Self> {
        let session = m.GetCurrentSession()?;
        let (a, b) = (tx.clone(), tx.clone());
        let tokens = (
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Ask::Track); Ok(()) }))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Ask::Track); Ok(()) }))?,
        );
        Ok(Self { session, tokens, cover: RefCell::default(), look: RefCell::new(true) })
    }
    /// Reads the cover again at the next chance.
    fn look_again(&self) { *self.look.borrow_mut() = true }
    fn cover(&self, p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Arc<Cover>> {
        if self.look.replace(false) {
            let read = || -> Result<Vec<u8>> {
                let s = p.Thumbnail()?.OpenReadAsync()?.join()?;
                crate::picture::decode(&unsafe { CreateStreamOverRandomAccessStream::<_, IStream>(&s)? }, (COVER, COVER))
            };
            let new = read().ok().map(|pixels| Arc::new(Cover { size: COVER, pixels }));
            if new != *self.cover.borrow() { *self.cover.borrow_mut() = new }
        }
        self.cover.borrow().clone()
    }
    fn read(&self) -> Option<Media> {
        let p = self.session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = p.Title().ok()?.to_string();
        let info = self.session.GetPlaybackInfo().ok()?;
        let state = info.PlaybackStatus().ok()?;
        let (previous, next) = info.Controls().map_or((false, false), |c| (c.IsPreviousEnabled().unwrap_or(false), c.IsNextEnabled().unwrap_or(false)));
        let playing = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let paused = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused;
        (!title.is_empty() && (playing || paused)).then(|| Media { title, artist: p.Artist().unwrap_or_default().to_string(), playing, previous, next, cover: self.cover(&p) })
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens.0);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens.1);
    }
}

fn network() -> Network {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return Network::Offline };
    if p.IsWlanConnectionProfile().unwrap_or(false) {
        Network::Wifi { bars: p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4) }
    } else { Network::Wired }
}
fn battery() -> Option<Battery> {
    if PowerManager::BatteryStatus().ok()? == BatteryStatus::NotPresent { return None }
    Some(Battery { percent: PowerManager::RemainingChargePercent().ok()?.clamp(0, 100) as u8, plugged_in: PowerManager::PowerSupplyStatus().ok()? != PowerSupplyStatus::NotPresent })
}

impl Watch {
    /// Start this once. The thread lasts as long as the program.
    pub fn start() -> Self {
        let (tx, rx) = channel();
        let own = tx.clone();
        std::thread::Builder::new().name("status".into()).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let send = |t: &Sender<Ask>| { let t = t.clone(); move || { let _ = t.send(Ask::Refresh); } };
            let on = send(&own);
            let net = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| { on(); Ok(()) }));
            let handler = |theme: bool| { let on = send(&own); EventHandler::<IInspectable>::new(move |_, _| { on(); if theme { post(Event::Theme) } Ok(()) }) };
            let power = (PowerManager::RemainingChargePercentChanged(&handler(false)), PowerManager::PowerSupplyStatusChanged(&handler(false)), PowerManager::EnergySaverStatusChanged(&handler(true)));
            let devices: Option<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
            let on_device: IMMNotificationClient = OnDevice(own.clone()).into();
            if let Some(d) = &devices { unsafe { let _ = d.RegisterEndpointNotificationCallback(&on_device); } }
            let connect = || -> Option<GlobalSystemMediaTransportControlsSessionManager> {
                let m = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|r| r.join()).ok()?;
                let (t, u) = (own.clone(), own.clone());
                m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Ask::NewSession); Ok(()) })).ok()?;
                m.SessionsChanged(&TypedEventHandler::new(move |_, _| { let _ = u.send(Ask::NewSession); Ok(()) })).ok()?;
                Some(m)
            };
            // Connected only if the user wants to see what's playing.
            let mut manager = None;

            let mut speaker = devices.as_ref().and_then(|d| Speaker::new(d, &own).ok());
            let mut player: Option<Player> = None;
            // What's playing is wanted by the bar, and by the Control Center while it is open.
            let (mut last, mut bar, mut open) = (None, false, false);
            let (mut radios, mut screen, mut brightness): (Option<Radios>, Option<Screen>, _) = (None, None, None);
            let tell = |a: fn() -> Ask| { let t = own.clone(); move || { let _ = t.send(a()); } };
            // Without this, the first track after starting was missed about once in three times
            // (tools/test-media.ps1). Look again a few times after each change, then sleep.
            const AGAIN: [u64; 5] = [150, 300, 600, 1200, 2400];
            let mut looks = AGAIN.len();
            // When to check that the screen took the brightness we asked for, and how often to ask again.
            const QUIET: Duration = Duration::from_millis(300);
            let mut check: Option<(Instant, u8, u8)> = None;
            loop {
                let now = Status { network: network(), battery: battery(), volume: speaker.as_ref().and_then(|s| s.read()), media: player.as_ref().and_then(|p| p.read()), wifi: radios.as_ref().and_then(|r| r.read(Air::Wifi)), bluetooth: radios.as_ref().and_then(|r| r.read(Air::Bluetooth)), brightness };
                if last.as_ref() != Some(&now) { post(Event::Status(now.clone())); last = Some(now) }
                let first = if let Some((at, want, tries)) = check {
                    match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                        Ok(a) => a,
                        Err(RecvTimeoutError::Timeout) => {
                            check = None;
                            if let Some(s) = &screen {
                                brightness = s.read();
                                if brightness != Some(want) && tries > 0 && s.set(want).is_ok() { check = Some((Instant::now() + QUIET, want, tries - 1)) }
                            }
                            continue;
                        }
                        Err(_) => break,
                    }
                } else { match AGAIN.get(looks) {
                    Some(ms) => match rx.recv_timeout(Duration::from_millis(*ms)) {
                        Ok(a) => a,
                        Err(RecvTimeoutError::Timeout) => {
                            looks += 1;
                            if let Some(p) = &player { p.look_again() }
                            if player.is_none() && (bar || open) { player = manager.as_ref().and_then(|m| Player::new(m, &own).ok()) }
                            continue;
                        }
                        Err(_) => break,
                    },
                    None => match rx.recv() { Ok(a) => a, Err(_) => break },
                } };
                let mut dim = None;
                // Take everything that has queued up, so a burst of changes is read once.
                for a in std::iter::once(first).chain(rx.try_iter()) {
                    match a {
                        Ask::Refresh => {}
                        Ask::Track => { looks = 0; if let Some(p) = &player { p.look_again() } }
                        Ask::Resend => last = None,
                        Ask::Media(_) | Ask::Open(_) => {
                            let had = bar || open;
                            match a { Ask::Media(on) => bar = on, Ask::Open(on) => open = on, _ => {} }
                            let on = bar || open;
                            if on != had {
                                if on && manager.is_none() { manager = connect() }
                                player = manager.as_ref().filter(|_| on).and_then(|m| Player::new(m, &own).ok());
                                looks = 0;
                            }
                            // Ask the screen itself when the panel opens, in case a change wasn't reported.
                            if matches!(a, Ask::Open(true)) && let Some(s) = &screen { brightness = s.read() }
                        }
                        Ask::Controls(on) => {
                            if on == radios.is_some() { continue }
                            radios = on.then(|| Radios::new(tell(|| Ask::Refresh), tell(|| Ask::NewRadios)));
                            let t = own.clone();
                            screen = if on { Screen::new(move |p| { let _ = t.send(Ask::Brightness(p)); }) } else { None };
                            brightness = screen.as_ref().and_then(|s| s.read());
                        }
                        Ask::NewRadios => if let Some(r) = &mut radios { r.find(tell(|| Ask::Refresh)) },
                        Ask::Radio(kind, on) => if let Some(r) = &mut radios { let t = own.clone(); r.set(kind, on, move || { let _ = t.send(Ask::RadioDone(kind)); }) },
                        Ask::RadioDone(kind) => if let Some(r) = &mut radios { r.answered(kind) },
                        Ask::Brightness(p) => brightness = Some(p),
                        Ask::Dim(p) => dim = Some(p),
                        Ask::Volume(p) => if let Some(s) = &speaker { s.set(p) },
                        Ask::Mute => if let Some(s) = &speaker { s.toggle_mute() },
                        Ask::Skip(next) => if let Some(p) = &player { let _ = if next { p.session.TrySkipNextAsync() } else { p.session.TrySkipPreviousAsync() }; },
                        Ask::NewDevice => speaker = devices.as_ref().and_then(|d| Speaker::new(d, &own).ok()),
                        Ask::NewSession => { player = manager.as_ref().filter(|_| bar || open).and_then(|m| Player::new(m, &own).ok()); looks = 0 }
                        Ask::TogglePlay => if let Some(p) = &player { let _ = p.session.TryTogglePlayPauseAsync(); },
                    }
                }
                // Changing the screen is slow, so while a slider moves only its latest position counts.
                if let (Some(p), Some(s)) = (dim, &screen) { check = s.set(p).ok().map(|p| (Instant::now() + QUIET, p, 2)) }
            }
            drop((net, power));
        }).expect("start status thread");
        Self(tx)
    }
    /// Sends the current state again, for a bar that has just been created.
    pub fn resend(&self) { let _ = self.0.send(Ask::Resend); }
    pub fn show_media(&self, on: bool) { let _ = self.0.send(Ask::Media(on)); }
    pub fn refresh(&self) { let _ = self.0.send(Ask::Refresh); }
    /// Starts or stops watching radios and brightness.
    pub fn controls(&self, on: bool) { let _ = self.0.send(Ask::Controls(on)); }
    /// Say when the Control Center opens and closes.
    pub fn open(&self, on: bool) { let _ = self.0.send(Ask::Open(on)); }
    pub fn set_radio(&self, kind: Air, on: bool) { let _ = self.0.send(Ask::Radio(kind, on)); }
    pub fn set_volume(&self, percent: u8) { let _ = self.0.send(Ask::Volume(percent)); }
    pub fn toggle_mute(&self) { let _ = self.0.send(Ask::Mute); }
    pub fn set_brightness(&self, percent: u8) { let _ = self.0.send(Ask::Dim(percent)); }
    pub fn skip(&self, next: bool) { let _ = self.0.send(Ask::Skip(next)); }
    pub fn toggle_play(&self) { let _ = self.0.send(Ask::TogglePlay); }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits until the reported status passes, and returns how long that took.
    fn wait(what: &str, ok: impl Fn(&Status) -> bool) -> (Status, Duration) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) {
            while let Some(e) = crate::events::take() { if let Event::Status(s) = e && ok(&s) { return (s, t.elapsed()) } }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{what}: nothing reported in 8 seconds")
    }

    /// Reads this PC's real state, and moves volume and brightness by 1% and back.
    /// Run it with: cargo test -p platform live -- --ignored --nocapture
    #[test]
    #[ignore = "changes the volume and brightness by 1% for a moment"]
    fn live_state_follows_changes() {
        let w = Watch::start();
        w.controls(true);
        let (s, t) = wait("radios", |s| s.wifi.is_some() || s.bluetooth.is_some() || s.brightness.is_some());
        println!("wifi {:?}, bluetooth {:?}, brightness {:?}, volume {:?}, after {t:?}", s.wifi, s.bluetooth, s.brightness, s.volume);
        let beside = |v: u8| if v == 0 { 1 } else { v - 1 };
        if let Some(b) = s.brightness {
            // A second connection plays the part of another program.
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let other = Screen::new(|_| {}).unwrap();
            other.set(beside(b)).unwrap();
            println!("brightness changed elsewhere: reported after {:?}", wait("brightness", |s| s.brightness == Some(beside(b))).1);
            w.set_brightness(b);
            println!("brightness changed by us: reported after {:?}", wait("brightness", |s| s.brightness == Some(b)).1);
            std::thread::sleep(Duration::from_millis(900));
            assert_eq!(other.read(), Some(b), "after one change");
            // Like dragging a slider: many changes in a row, and only the last one matters.
            for i in 0..40 { w.set_brightness(if i % 2 == 0 { beside(b) } else { b }); std::thread::sleep(Duration::from_millis(16)) }
            std::thread::sleep(Duration::from_millis(1200));
            let mut last = None;
            while let Some(e) = crate::events::take() { if let Event::Status(s) = e { last = s.brightness } }
            assert_eq!((other.read(), last), (Some(b), Some(b)), "after many changes: the screen, and what we say");
        }
        // Setting a volume also unmutes, so leave a muted PC alone.
        if let Some(v) = s.volume.filter(|v| !v.muted && v.percent > 1) {
            w.set_volume(v.percent - 1);
            println!("volume: reported after {:?}", wait("volume", |s| s.volume.is_some_and(|n| n.percent == v.percent - 1)).1);
            w.set_volume(v.percent);
            wait("volume back", |s| s.volume == Some(v));
        }
        w.controls(false);
        wait("stopped watching", |s| s.wifi.is_none() && s.bluetooth.is_none() && s.brightness.is_none());
    }
}
