//! Volume per app, and what sound can come out of. Used only on the status thread, while a panel shows them.
//! Windows has no supported way to switch the output, so that is only shown.
use shell_core::apps::App;
use std::cell::RefCell;
use std::sync::Arc;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, STGM_READ};
use windows::core::*;

/// An app that has played something since the panel was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playing { pub app: App, pub percent: u8, pub muted: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Speakers, Headphones, Screen, Other }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output { pub name: String, pub kind: Kind, /** Where sound goes now. */ pub current: bool }

/// The outputs that are plugged in, the one in use first.
pub(crate) fn outputs(e: &IMMDeviceEnumerator) -> Vec<Output> {
    let id = |d: &IMMDevice| unsafe { d.GetId().ok().and_then(crate::apps::take) };
    let read = || -> Result<Vec<Output>> {
        unsafe {
            let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id(&d));
            let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let found: Vec<_> = (0..all.GetCount()?).filter_map(|i| {
                let d = all.Item(i).ok()?;
                let p = d.OpenPropertyStore(STGM_READ).ok()?;
                let text = |k| p.GetValue(k).map(|v| v.to_string()).unwrap_or_default();
                let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(0) as i32;
                let kind = [(Speakers, Kind::Speakers), (Headphones, Kind::Headphones), (Headset, Kind::Headphones), (DigitalAudioDisplayDevice, Kind::Screen)].into_iter().find(|k| k.0.0 == form).map_or(Kind::Other, |k| k.1);
                Some((text(&PKEY_Device_DeviceDesc), text(&PKEY_Device_FriendlyName), kind, now.is_some() && id(&d) == now))
            }).collect();
            // "Speakers" says enough, unless there are two of them.
            let mut v: Vec<Output> = found.iter().map(|(short, long, kind, current)| Output { name: if short.is_empty() || found.iter().filter(|f| f.0 == *short).count() > 1 { long.clone() } else { short.clone() }, kind: *kind, current: *current }).collect();
            v.sort_by_key(|o| !o.current);
            Ok(v)
        }
    };
    read().unwrap_or_default()
}

/// The name of the output in use, if it is headphones.
pub(crate) fn headphones(e: &IMMDeviceEnumerator) -> Option<String> { outputs(e).into_iter().find(|o| o.current && o.kind == Kind::Headphones).map(|o| o.name) }

/// Something about a session changed, or there is a new one.
pub(crate) type Tell = Arc<dyn Fn(bool) + Send + Sync>;

#[implement(IAudioSessionEvents)]
struct OnSession(Tell);
impl IAudioSessionEvents_Impl for OnSession_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> { (self.0)(false); Ok(()) }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> { (self.0)(false); Ok(()) }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> { (self.0)(false); Ok(()) }
}
#[implement(IAudioSessionNotification)]
struct OnNew(Tell);
impl IAudioSessionNotification_Impl for OnNew_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> { (self.0)(true); Ok(()) }
}

struct One { control: IAudioSessionControl2, volume: ISimpleAudioVolume, events: IAudioSessionEvents, app: App }
impl Drop for One { fn drop(&mut self) { unsafe { let _ = self.control.UnregisterAudioSessionNotification(&self.events); } } }

pub(crate) struct Mixer { manager: IAudioSessionManager2, news: IAudioSessionNotification, all: Vec<One>, /** Apps in the order they were first heard, so rows don't jump. */ heard: RefCell<Vec<String>> }
impl Mixer {
    /// `tell` gets true when there is a new session.
    pub fn new(e: &IMMDeviceEnumerator, tell: Tell) -> Result<Self> {
        unsafe {
            let manager: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
            let news: IAudioSessionNotification = OnNew(tell.clone()).into();
            manager.RegisterSessionNotification(&news)?;
            let mut m = Self { manager, news, all: vec![], heard: RefCell::default() };
            m.find(tell);
            Ok(m)
        }
    }
    /// Lists the sessions again.
    pub fn find(&mut self, tell: Tell) {
        let list = || -> Result<Vec<One>> {
            unsafe {
                let all = self.manager.GetSessionEnumerator()?;
                Ok((0..all.GetCount()?).filter_map(|i| {
                    let control: IAudioSessionControl2 = all.GetSession(i).ok()?.cast().ok()?;
                    // Windows' own sounds follow the main volume well enough.
                    if control.IsSystemSoundsSession() == S_OK { return None }
                    let app = crate::apps::of_process(control.GetProcessId().ok()?)?;
                    let events: IAudioSessionEvents = OnSession(tell.clone()).into();
                    control.RegisterAudioSessionNotification(&events).ok()?;
                    Some(One { volume: control.cast().ok()?, control, events, app })
                }).collect())
            }
        };
        self.all = list().unwrap_or_default();
    }
    pub fn read(&self) -> Vec<Playing> {
        let mut heard = self.heard.borrow_mut();
        for o in &self.all { if unsafe { o.control.GetState() } == Ok(AudioSessionStateActive) && !heard.contains(&o.app.key) { heard.push(o.app.key.clone()) } }
        heard.iter().filter_map(|k| {
            // An app may have several, which are moved together. The loudest one speaks for them.
            let mine: Vec<_> = self.of(k).filter_map(|o| unsafe { Some((&o.app, o.volume.GetMasterVolume().ok()?, o.volume.GetMute().ok()?.as_bool())) }).collect();
            let loud = mine.iter().map(|m| m.1).fold(0., f32::max);
            Some(Playing { app: mine.first()?.0.clone(), percent: (loud * 100.).round() as u8, muted: mine.iter().all(|m| m.2) })
        }).collect()
    }
    fn of<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a One> { self.all.iter().filter(move |o| o.app.key == key && unsafe { o.control.GetState() }.is_ok_and(|s| s != AudioSessionStateExpired)) }
    pub fn set(&self, key: &str, percent: u8) {
        for o in self.of(key) {
            unsafe {
                let _ = o.volume.SetMasterVolume(percent.min(100) as f32 / 100., std::ptr::null());
                if percent > 0 { let _ = o.volume.SetMute(false, std::ptr::null()); }
            }
        }
    }
}
impl Drop for Mixer { fn drop(&mut self) { self.all.clear(); unsafe { let _ = self.manager.UnregisterSessionNotification(&self.news); } } }
