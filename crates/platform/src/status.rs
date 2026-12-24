//! Battery, network, volume and media. One thread sleeps until Windows reports a
//! change, reads the new state, and posts it only if something is different.
use crate::events::{Event, post};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use windows::Foundation::{EventHandler, TypedEventHandler};
use windows::Media::Control::*;
use windows::Networking::Connectivity::*;
use windows::System::Power::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{Endpoints::*, *};
use windows::Win32::System::Com::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network { Offline, Wired, Wifi { bars: u8 } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery { pub percent: u8, pub plugged_in: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume { pub percent: u8, pub muted: bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Media { pub title: String, pub artist: String, pub playing: bool }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status { pub network: Network, pub battery: Option<Battery>, pub volume: Option<Volume>, pub media: Option<Media> }

impl Default for Status { fn default() -> Self { Self { network: Network::Offline, battery: None, volume: None, media: None } } }

enum Ask { Refresh, Resend, NewDevice, NewSession, Track, TogglePlay, Media(bool) }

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
impl Drop for Speaker { fn drop(&mut self) { unsafe { let _ = self.volume.UnregisterControlChangeNotify(&self.callback); } } }

type Session = GlobalSystemMediaTransportControlsSession;
struct Player { session: Session, tokens: (i64, i64) }
impl Player {
    fn new(m: &GlobalSystemMediaTransportControlsSessionManager, tx: &Sender<Ask>) -> Result<Self> {
        let session = m.GetCurrentSession()?;
        let (a, b) = (tx.clone(), tx.clone());
        let tokens = (
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Ask::Track); Ok(()) }))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Ask::Track); Ok(()) }))?,
        );
        Ok(Self { session, tokens })
    }
    fn read(&self) -> Option<Media> {
        let p = self.session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = p.Title().ok()?.to_string();
        let state = self.session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
        let playing = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let paused = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused;
        (!title.is_empty() && (playing || paused)).then(|| Media { title, artist: p.Artist().unwrap_or_default().to_string(), playing })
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
            let (mut last, mut wanted) = (None, false);
            // Without this, the first track after starting was missed about once in three times
            // (tools/test-media.ps1). Look again a few times after each change, then sleep.
            const AGAIN: [u64; 5] = [150, 300, 600, 1200, 2400];
            let mut looks = AGAIN.len();
            loop {
                let now = Status { network: network(), battery: battery(), volume: speaker.as_ref().and_then(|s| s.read()), media: player.as_ref().and_then(|p| p.read()) };
                if last.as_ref() != Some(&now) { post(Event::Status(now.clone())); last = Some(now) }
                let first = match AGAIN.get(looks) {
                    Some(ms) => match rx.recv_timeout(std::time::Duration::from_millis(*ms)) {
                        Ok(a) => a,
                        Err(RecvTimeoutError::Timeout) => {
                            looks += 1;
                            if player.is_none() && wanted { player = manager.as_ref().and_then(|m| Player::new(m, &own).ok()) }
                            continue;
                        }
                        Err(_) => break,
                    },
                    None => match rx.recv() { Ok(a) => a, Err(_) => break },
                };
                // Take everything that has queued up, so a burst of changes is read once.
                for a in std::iter::once(first).chain(rx.try_iter()) {
                    match a {
                        Ask::Refresh => {}
                        Ask::Track => looks = 0,
                        Ask::Resend => last = None,
                        Ask::Media(on) => {
                            if on && manager.is_none() { manager = connect() }
                            player = manager.as_ref().filter(|_| on).and_then(|m| Player::new(m, &own).ok());
                            wanted = on;
                            looks = 0;
                        }
                        Ask::NewDevice => speaker = devices.as_ref().and_then(|d| Speaker::new(d, &own).ok()),
                        Ask::NewSession => { player = manager.as_ref().filter(|_| wanted).and_then(|m| Player::new(m, &own).ok()); looks = 0 }
                        Ask::TogglePlay => if let Some(p) = &player { let _ = p.session.TryTogglePlayPauseAsync(); },
                    }
                }
            }
            drop((net, power));
        }).expect("start status thread");
        Self(tx)
    }
    /// Sends the current state again, for a bar that has just been created.
    pub fn resend(&self) { let _ = self.0.send(Ask::Resend); }
    pub fn show_media(&self, on: bool) { let _ = self.0.send(Ask::Media(on)); }
    pub fn refresh(&self) { let _ = self.0.send(Ask::Refresh); }
    pub fn toggle_play(&self) { let _ = self.0.send(Ask::TogglePlay); }
}
