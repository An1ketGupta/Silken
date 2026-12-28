//! Battery, network, volume and media. One thread sleeps until Windows reports a
//! change, reads the new state, and posts it only if something is different.
use crate::brightness::Screen;
use crate::events::{Event, post};
use crate::paired::{self, Device, Paired};
use crate::radio::{Air, Radio, Radios};
use crate::sound::{self, Mixer, Output, Playing};
use shell_core::track::Time;
use std::sync::{Arc, mpsc::{RecvTimeoutError, Sender, channel}};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::Foundation::{EventHandler, TypedEventHandler};
use windows::Media::{Control::*, MediaPlaybackAutoRepeatMode};
use windows::Networking::Connectivity::*;
use windows::System::Power::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{Endpoints::*, *};
use windows::Win32::System::{Com::*, WinRT::CreateStreamOverRandomAccessStream};
use windows::core::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Network { #[default] Offline, Wired { internet: bool }, Wifi { bars: u8, internet: bool } }
impl Network { pub fn internet(self) -> bool { matches!(self, Self::Wired { internet: true } | Self::Wifi { internet: true, .. }) } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery { pub percent: u8, pub plugged_in: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume { pub percent: u8, pub muted: bool }
/// The picture of an album or video in its own shape, or an icon, as premultiplied BGRA pixels.
#[derive(PartialEq, Eq)]
pub struct Cover { pub size: (u32, u32), pub pixels: Vec<u8> }
impl std::fmt::Debug for Cover { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Cover({} x {})", self.size.0, self.size.1) } }
/// The most pixels of the shorter side, for the bar and small rows, and for the music card.
const COVER: u32 = 96;
const LARGE: u32 = 352;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat { Off, All, One }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Media {
    pub title: String, pub artist: String, pub playing: bool, pub cover: Option<Arc<Cover>>,
    /// Whether the player can skip.
    pub previous: bool, pub next: bool,
    /// Where the track is. Only while the music card or the notch is open, and only if the player says so.
    pub time: Option<Time>,
    /// Whether the position can be changed.
    pub seek: bool,
    /// None if the player can't do it.
    pub shuffle: Option<bool>, pub repeat: Option<Repeat>,
    /// What the player calls itself, for [`crate::player::show`].
    pub app: String,
}

/// What is on screen, so nothing is watched that nobody sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Want { #[default] Nothing, Panel, Music, Sound, Devices, /** Music and devices. */ Ambient }

/// Radios and brightness are None when this PC lacks them, or while [`Watch::controls`] is off.
/// The lists are empty unless a panel shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status { pub network: Network, /** What the Wi-Fi network in use is called. */ pub wifi_name: Option<String>, pub battery: Option<Battery>, pub volume: Option<Volume>, pub media: Option<Media>, pub wifi: Option<Radio>, pub bluetooth: Option<Radio>, pub brightness: Option<u8>, pub playing: Vec<Playing>, pub outputs: Vec<Output>, pub devices: Vec<Device>, /** The headphones that play sound now, if any do. */ pub headphones: Option<String>, /** Whether the microphone is muted, while the Control Center is open. None without one. */ pub mic: Option<bool>, /** Whether Windows was asked not to disturb, also only then. */ pub quiet: Option<bool> }

enum Ask {
    Refresh, Resend, NewDevice, NewSession, Track, TogglePlay, Skip(bool), Media(bool), /** Whether the companion wants to know what plays. */ Friend(bool),
    Volume(u8), Mute, Microphone,
    /// Watch radios and brightness.
    Controls(bool),
    /// Whether there is a notch, and whether it is open. Then it shows the track like the music card.
    Notch(Option<bool>),
    /// What the open panel shows.
    Open(Want),
    /// Another output was plugged in or removed.
    Outputs,
    /// An app began to play for the first time.
    NewSound,
    AppVolume(String, u8),
    /// Look for paired devices again, and what was found. The flag says that nothing more follows.
    Pairs, Paired(Vec<Device>, bool),
    Seek(i64), Shuffle(bool), Repeat(Repeat),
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
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { let _ = self.0.send(Ask::Outputs); Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if role == eMultimedia && (flow == eRender || flow == eCapture) { let _ = self.0.send(Ask::NewDevice); }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

/// Volume of the current output device or microphone, with its change callback attached.
struct Speaker { volume: IAudioEndpointVolume, callback: IAudioEndpointVolumeCallback }
impl Speaker {
    fn new(e: &IMMDeviceEnumerator, flow: EDataFlow, tx: &Sender<Ask>) -> Result<Self> {
        unsafe {
            let volume: IAudioEndpointVolume = e.GetDefaultAudioEndpoint(flow, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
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
struct Player { session: Session, app: String, tokens: (i64, i64), /** While the music card is open. */ card: Cell<Option<i64>>, /** Where we sent the track and when, and what the player had said last. Some take seconds to say that they moved. */ sent: Cell<Option<(i64, i64, i64)>>, cover: RefCell<Option<Arc<Cover>>>, /** The cover may have changed, or come later than the title. */ look: RefCell<bool> }
impl Player {
    fn new(m: &GlobalSystemMediaTransportControlsSessionManager, tx: &Sender<Ask>) -> Result<Self> {
        let session = m.GetCurrentSession()?;
        let (a, b) = (tx.clone(), tx.clone());
        let tokens = (
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Ask::Track); Ok(()) }))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Ask::Track); Ok(()) }))?,
        );
        let app = session.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
        Ok(Self { session, app, tokens, card: Cell::new(None), sent: Cell::new(None), cover: RefCell::default(), look: RefCell::new(true) })
    }
    /// The card needs the position and a larger cover. Some players report the position several times a second, so otherwise nobody listens.
    fn for_card(&self, on: bool, tx: &Sender<Ask>) {
        if on == self.card.get().is_some() { return }
        if let Some(t) = self.card.take() { let _ = self.session.RemoveTimelinePropertiesChanged(t); }
        if on {
            let t = tx.clone();
            self.card.set(self.session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Ask::Refresh); Ok(()) })).ok());
        }
        self.look_again();
    }
    fn time(&self, info: &GlobalSystemMediaTransportControlsSessionPlaybackInfo) -> Option<Time> {
        self.card.get()?;
        let t = self.session.GetTimelineProperties().ok()?;
        let ms = |t: windows::Foundation::TimeSpan| t.Duration / 10_000;
        let (start, end) = (ms(t.StartTime().ok()?), ms(t.EndTime().ok()?));
        // Windows counts in tenths of a microsecond since 1601.
        let seen = t.LastUpdatedTime().ok()?.UniversalTime / 10_000 - 11_644_473_600_000;
        let rate = info.PlaybackRate().and_then(|r| r.Value()).map_or(1000, |r| (r * 1000.) as i64);
        let (at, seen) = match self.sent.get().filter(|s| s.2 == seen) { Some((at, when, _)) => (at, when), None => { self.sent.set(None); (ms(t.Position().ok()?) - start, seen) } };
        (end > start).then_some(Time { at, length: end - start, seen, rate: if rate > 0 { rate } else { 1000 } })
    }
    fn seek(&self, ms: i64) {
        let Ok(t) = self.session.GetTimelineProperties() else { return };
        let start = t.StartTime().map_or(0, |t| t.Duration);
        if self.session.TryChangePlaybackPositionAsync(start + ms * 10_000).and_then(|r| r.join()).unwrap_or(false) {
            self.sent.set(t.LastUpdatedTime().ok().map(|s| (ms, crate::system::now_ms(), s.UniversalTime / 10_000 - 11_644_473_600_000)));
        }
    }
    /// Reads the cover again at the next chance.
    fn look_again(&self) { *self.look.borrow_mut() = true }
    fn cover(&self, p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Arc<Cover>> {
        if self.look.replace(false) {
            let most = if self.card.get().is_some() { LARGE } else { COVER };
            let read = || -> Result<Cover> {
                let s = p.Thumbnail()?.OpenReadAsync()?.join()?;
                let (size, pixels) = crate::picture::whole(&unsafe { CreateStreamOverRandomAccessStream::<_, IStream>(&s)? }, most)?;
                Ok(Cover { size, pixels })
            };
            let new = read().ok().map(Arc::new);
            if new != *self.cover.borrow() { *self.cover.borrow_mut() = new }
        }
        self.cover.borrow().clone()
    }
    fn read(&self) -> Option<Media> {
        let p = self.session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = p.Title().ok()?.to_string();
        let info = self.session.GetPlaybackInfo().ok()?;
        let state = info.PlaybackStatus().ok()?;
        let can = |f: fn(&GlobalSystemMediaTransportControlsSessionPlaybackControls) -> Result<bool>| info.Controls().and_then(|c| f(&c)).unwrap_or(false);
        let (previous, next, seek) = (can(|c| c.IsPreviousEnabled()), can(|c| c.IsNextEnabled()), can(|c| c.IsPlaybackPositionEnabled()));
        let shuffle = can(|c| c.IsShuffleEnabled()).then(|| info.IsShuffleActive().and_then(|s| s.Value()).unwrap_or(false));
        let repeat = can(|c| c.IsRepeatEnabled()).then(|| match info.AutoRepeatMode().and_then(|m| m.Value()) { Ok(MediaPlaybackAutoRepeatMode::List) => Repeat::All, Ok(MediaPlaybackAutoRepeatMode::Track) => Repeat::One, _ => Repeat::Off });
        let playing = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let paused = state == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused;
        (!title.is_empty() && (playing || paused)).then(|| Media { title, artist: p.Artist().unwrap_or_default().to_string(), playing, previous, next, seek, shuffle, repeat, time: self.time(&info), cover: self.cover(&p), app: self.app.clone() })
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens.0);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens.1);
        if let Some(t) = self.card.get() { let _ = self.session.RemoveTimelinePropertiesChanged(t); }
    }
}

/// The connection in use, and the name of a Wi-Fi network. Windows names no connection for the internet when there is
/// none, so then we look for a Wi-Fi network that is joined all the same.
fn network() -> (Network, Option<String>) {
    let level = |p: &ConnectionProfile| p.GetNetworkConnectivityLevel().unwrap_or(NetworkConnectivityLevel::None);
    let wifi = |p: &ConnectionProfile| p.IsWlanConnectionProfile().unwrap_or(false);
    let joined = || NetworkInformation::GetConnectionProfiles().ok()?.into_iter().find(|p| wifi(p) && level(p) != NetworkConnectivityLevel::None);
    let Some(p) = NetworkInformation::GetInternetConnectionProfile().ok().or_else(joined) else { return (Network::Offline, None) };
    let internet = level(&p) == NetworkConnectivityLevel::InternetAccess;
    if !wifi(&p) { return (Network::Wired { internet }, None) }
    let name = p.ProfileName().ok().map(|n| n.to_string()).filter(|n| !n.is_empty());
    (Network::Wifi { bars: p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4), internet }, name)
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

            let mut speaker = devices.as_ref().and_then(|d| Speaker::new(d, eRender, &own).ok());
            let mut mic: Option<Speaker> = None;
            let mut player: Option<Player> = None;
            // What's playing is wanted by the bar, and by any open panel.
            let (mut last, mut bar, mut friend, mut want, mut notch) = (None, false, false, Want::Nothing, None);
            let mut headphones = devices.as_ref().and_then(sound::headphones);
            let (mut mixer, mut outputs): (Option<Mixer>, Vec<Output>) = (None, vec![]);
            // Paired devices: who tells us about changes, what was found, whether a search runs and whether to start another after it.
            let (mut pairs, mut found, mut searching, mut again): (Option<Paired>, Vec<Device>, _, _) = (None, vec![], false, false);
            let sounds: sound::Tell = { let t = own.clone(); Arc::new(move |new| { let _ = t.send(if new { Ask::NewSound } else { Ask::Refresh }); }) };
            let search = { let t = own.clone(); move || { let t = t.clone(); paired::find(move |d, done| { let _ = t.send(Ask::Paired(d, done)); }) } };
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
                let (network, wifi_name) = network();
                let now = Status { network, wifi_name, battery: battery(), volume: speaker.as_ref().and_then(|s| s.read()), media: player.as_ref().and_then(|p| p.read()), wifi: radios.as_ref().and_then(|r| r.read(Air::Wifi)), bluetooth: radios.as_ref().and_then(|r| r.read(Air::Bluetooth)), brightness, playing: mixer.as_ref().map_or(vec![], |m| m.read()), outputs: outputs.clone(), devices: found.clone(), headphones: headphones.clone(), mic: mic.as_ref().and_then(|s| s.read()).map(|v| v.muted), quiet: (want == Want::Panel).then(crate::toasts::quiet) };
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
                            if player.is_none() && (bar || friend || notch.is_some() || want != Want::Nothing) { player = manager.as_ref().and_then(|m| Player::new(m, &own).ok()) }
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
                        Ask::Media(_) | Ask::Friend(_) | Ask::Open(_) | Ask::Notch(_) => {
                            let had = bar || friend || notch.is_some() || want != Want::Nothing;
                            match a { Ask::Media(on) => bar = on, Ask::Friend(on) => friend = on, Ask::Open(w) => want = w, Ask::Notch(n) => notch = n, _ => {} }
                            let on = bar || friend || notch.is_some() || want != Want::Nothing;
                            if on != had {
                                if on && manager.is_none() { manager = connect() }
                                player = manager.as_ref().filter(|_| on).and_then(|m| Player::new(m, &own).ok());
                                looks = 0;
                            }
                            // Ask the screen itself when the panel opens, in case a change wasn't reported.
                            if matches!(a, Ask::Open(Want::Panel)) && let Some(s) = &screen { brightness = s.read() }
                            // Asking for its switch doesn't listen, so Windows shows no microphone in use.
                            if (want == Want::Panel) != mic.is_some() { mic = devices.as_ref().filter(|_| want == Want::Panel).and_then(|d| Speaker::new(d, eCapture, &own).ok()) }
                            let sound = want == Want::Sound;
                            if sound != mixer.is_some() || !sound {
                                mixer = devices.as_ref().filter(|_| sound).and_then(|d| Mixer::new(d, sounds.clone()).ok());
                                outputs = devices.as_ref().filter(|_| sound).map_or(vec![], sound::outputs);
                            }
                            let near = matches!(want, Want::Panel | Want::Devices | Want::Ambient);
                            if near != pairs.is_some() {
                                let t = own.clone();
                                pairs = near.then(|| Paired::watch(move || { let _ = t.send(Ask::Pairs); }));
                                if near && !searching { searching = true; search() }
                                if !near { found.clear() }
                            }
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
                        Ask::Microphone => if let Some(s) = &mic { s.toggle_mute() },
                        Ask::Skip(next) => if let Some(p) = &player { let _ = if next { p.session.TrySkipNextAsync() } else { p.session.TrySkipPreviousAsync() }; },
                        Ask::NewDevice => {
                            headphones = devices.as_ref().and_then(sound::headphones);
                            speaker = devices.as_ref().and_then(|d| Speaker::new(d, eRender, &own).ok());
                            mic = devices.as_ref().filter(|_| want == Want::Panel).and_then(|d| Speaker::new(d, eCapture, &own).ok());
                            if want == Want::Sound { mixer = devices.as_ref().and_then(|d| Mixer::new(d, sounds.clone()).ok()); outputs = devices.as_ref().map_or(vec![], sound::outputs) }
                        }
                        Ask::Outputs => if want == Want::Sound { outputs = devices.as_ref().map_or(vec![], sound::outputs) },
                        Ask::NewSound => if let Some(m) = &mut mixer { m.find(sounds.clone()) },
                        Ask::AppVolume(key, p) => if let Some(m) = &mixer { m.set(&key, p) },
                        Ask::Pairs => if searching { again = true } else if pairs.is_some() { searching = true; search() },
                        Ask::Paired(list, done) => {
                            if pairs.is_some() { found = list }
                            if done { searching = std::mem::take(&mut again) && pairs.is_some(); if searching { search() } }
                        }
                        Ask::Seek(ms) => if let Some(p) = &player { p.seek(ms) },
                        Ask::Shuffle(on) => if let Some(p) = &player { let _ = p.session.TryChangeShuffleActiveAsync(on); },
                        Ask::Repeat(r) => if let Some(p) = &player { let _ = p.session.TryChangeAutoRepeatModeAsync(match r { Repeat::Off => MediaPlaybackAutoRepeatMode::None, Repeat::All => MediaPlaybackAutoRepeatMode::List, Repeat::One => MediaPlaybackAutoRepeatMode::Track }); },
                        Ask::NewSession => { player = manager.as_ref().filter(|_| bar || friend || notch.is_some() || want != Want::Nothing).and_then(|m| Player::new(m, &own).ok()); looks = 0 }
                        Ask::TogglePlay => if let Some(p) = &player { let _ = p.session.TryTogglePlayPauseAsync(); },
                    }
                }
                if let Some(p) = &player { p.for_card(matches!(want, Want::Music | Want::Ambient) || notch == Some(true), &own) }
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
    /// Whether the companion wants to know what plays.
    pub fn friend(&self, on: bool) { let _ = self.0.send(Ask::Friend(on)); }
    /// Say whether there is a notch, and whether it is open.
    pub fn notch(&self, open: Option<bool>) { let _ = self.0.send(Ask::Notch(open)); }
    /// Say what the open panel shows.
    pub fn open(&self, what: Want) { let _ = self.0.send(Ask::Open(what)); }
    /// `key` is the app's.
    pub fn set_app_volume(&self, key: &str, percent: u8) { let _ = self.0.send(Ask::AppVolume(key.into(), percent)); }
    /// Goes to a position in the track, in milliseconds.
    pub fn seek(&self, ms: i64) { let _ = self.0.send(Ask::Seek(ms)); }
    pub fn shuffle(&self, on: bool) { let _ = self.0.send(Ask::Shuffle(on)); }
    pub fn repeat(&self, how: Repeat) { let _ = self.0.send(Ask::Repeat(how)); }
    pub fn set_radio(&self, kind: Air, on: bool) { let _ = self.0.send(Ask::Radio(kind, on)); }
    pub fn set_volume(&self, percent: u8) { let _ = self.0.send(Ask::Volume(percent)); }
    pub fn toggle_mute(&self) { let _ = self.0.send(Ask::Mute); }
    /// Mutes the microphone or lets it hear again. Only while the Control Center is open.
    pub fn toggle_mic(&self) { let _ = self.0.send(Ask::Microphone); }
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
    /// Only reads what the tiles show, and changes nothing. cargo test -p platform live_tiles -- --ignored --nocapture
    #[test]
    #[ignore = "reads this PC's microphone switch"]
    fn live_tiles() {
        let w = Watch::start();
        w.open(Want::Panel);
        let (s, t) = wait("the panel's state", |s| s.quiet.is_some());
        println!("microphone muted {:?}, do not disturb {:?}, after {t:?}", s.mic, s.quiet);
        w.open(Want::Nothing);
        wait("nothing", |s| s.quiet.is_none() && s.mic.is_none());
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

    /// What the panels ask for, with a silent track playing. Says how many there are, never what they are called.
    /// cargo test -p platform live_lists -- --ignored --nocapture
    #[test]
    #[ignore = "plays a silent track and moves its volume"]
    fn live_lists() {
        let tools = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/media.ps1");
        let mut player = std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", tools, "-Seconds", "25"]).spawn().unwrap();
        let w = Watch::start();
        w.open(Want::Music);
        let (s, t) = wait("track", |s| s.media.as_ref().is_some_and(|m| m.title == "Silent Test" && m.time.is_some()));
        let m = s.media.unwrap();
        println!("track after {t:?}: {:?}, seek {}, shuffle {:?}, repeat {:?}", m.time, m.seek, m.shuffle, m.repeat);
        if m.seek { w.seek(20_000); println!("moved after {:?}", wait("seek", |s| s.media.as_ref().and_then(|m| m.time).is_some_and(|t| t.at >= 20_000)).1) }
        if m.shuffle.is_some() { w.shuffle(true); println!("shuffled after {:?}", wait("shuffle", |s| s.media.as_ref().is_some_and(|m| m.shuffle == Some(true))).1) }
        if m.repeat.is_some() { w.repeat(Repeat::One); println!("repeats after {:?}", wait("repeat", |s| s.media.as_ref().is_some_and(|m| m.repeat == Some(Repeat::One))).1) }
        w.open(Want::Sound);
        let ours = |s: &Status| s.playing.iter().find(|p| p.app.key.contains("powershell")).cloned();
        let (s, t) = wait("sound", |s| ours(s).is_some());
        println!("{} apps and {} outputs after {t:?}, current first: {}", s.playing.len(), s.outputs.len(), s.outputs.first().is_some_and(|o| o.current));
        let p = ours(&s).unwrap();
        w.set_app_volume(&p.app.key, 40);
        println!("app volume after {:?}", wait("app volume", |s| ours(s).is_some_and(|p| p.percent == 40)).1);
        w.set_app_volume(&p.app.key, p.percent);
        wait("app volume back", |s| ours(s).is_some_and(|n| n.percent == p.percent));
        w.open(Want::Devices);
        let (s, t) = wait("devices", |s| !s.devices.is_empty());
        println!("{} devices after {t:?}: {:?}", s.devices.len(), s.devices.iter().map(|d| (d.kind, d.connected, d.battery)).collect::<Vec<_>>());
        w.open(Want::Nothing);
        wait("nothing left", |s| s.devices.is_empty() && s.playing.is_empty() && s.outputs.is_empty());
        let _ = player.kill();
        let _ = player.wait();
    }
}
