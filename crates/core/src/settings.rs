use crate::shortcut::{self, Shortcut};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge { #[default] Bottom, Left, Right }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Auto, Light, Dark }

/// Where web searches go. Nothing is sent until the user picks one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine { #[default] Google, Bing, DuckDuckGo }
impl Engine {
    pub fn address(self) -> &'static str {
        match self { Self::Google => "https://www.google.com/search?q=", Self::Bing => "https://www.bing.com/search?q=", Self::DuckDuckGo => "https://duckduckgo.com/?q=" }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// The first-run questions have been answered or skipped.
    pub welcomed: bool,
    /// Set the Windows taskbar to auto-hide while we run. Off until the user agrees.
    pub hide_taskbar: bool,
    pub mode: Mode,
    /// "#RRGGBB", or nothing to follow the Windows accent colour.
    pub accent: Option<String>,
    /// Prepare a report when we crash. The user reads it and sends it, or not.
    pub crash_reports: bool,
    pub dock: Dock,
    pub bar: Bar,
    pub launcher: Launcher,
    pub control_center: ControlCenter,
    pub overview: Overview,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock { pub enabled: bool, pub edge: Edge, pub size: f32, pub magnify: bool, pub auto_hide: bool, pub previews: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar { pub enabled: bool, pub all_monitors: bool, pub now_playing: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Launcher { pub enabled: bool, pub shortcut: String, pub files: bool, pub engine: Engine }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlCenter { pub enabled: bool }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overview { pub enabled: bool }

pub const VERSION: u32 = 1;

impl Default for Settings {
    fn default() -> Self { Self { version: VERSION, welcomed: false, hide_taskbar: false, mode: Mode::Auto, accent: None, crash_reports: false, dock: Dock::default(), bar: Bar::default(), launcher: Launcher::default(), control_center: ControlCenter::default(), overview: Overview::default() } }
}
impl Default for Dock { fn default() -> Self { Self { enabled: true, edge: Edge::Bottom, size: 48., magnify: true, auto_hide: false, previews: true } } }
impl Default for Bar { fn default() -> Self { Self { enabled: true, all_monitors: true, now_playing: true } } }
impl Default for ControlCenter { fn default() -> Self { Self { enabled: true } } }
impl Default for Overview { fn default() -> Self { Self { enabled: true } } }
impl Default for Launcher { fn default() -> Self { Self { enabled: true, shortcut: shortcut::DEFAULT.into(), files: true, engine: Engine::Google } } }

impl Settings {
    /// Brings hand-edited or damaged values back into their allowed range.
    pub fn tidy(mut self) -> Self {
        self.version = VERSION;
        self.dock.size = if self.dock.size.is_finite() { self.dock.size.clamp(32., 72.) } else { 48. };
        // With everything off there would be nothing left to turn it on with.
        if !self.bar.enabled && !self.launcher.enabled { self.dock.enabled = true }
        self.launcher.shortcut = Shortcut::parse(&self.launcher.shortcut).map_or_else(|| shortcut::DEFAULT.into(), |s| s.to_string());
        if self.accent.as_deref().is_some_and(|a| parse_color(a).is_none()) { self.accent = None }
        self
    }
}

pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() { return None }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = toml::from_str("[dock]\nedge = \"left\"").unwrap();
        assert_eq!(s.dock.edge, Edge::Left);
        assert!(s.dock.magnify && s.bar.enabled && s.control_center.enabled && s.overview.enabled && !s.hide_taskbar && !s.crash_reports);
    }
    #[test]
    fn round_trip() {
        let s = Settings { accent: Some("#0B7A75".into()), ..Default::default() };
        assert_eq!(toml::from_str::<Settings>(&toml::to_string(&s).unwrap()).unwrap(), s);
    }
    #[test]
    fn bad_values_are_repaired() {
        let s: Settings = toml::from_str("accent = \"#ééé\"\n[dock]\nsize = 900.0").unwrap();
        let s = s.tidy();
        let mut off = Settings::default();
        (off.dock.enabled, off.bar.enabled) = (false, false);
        off.launcher.shortcut = "Banana".into();
        assert!(!off.clone().tidy().dock.enabled && off.clone().tidy().launcher.shortcut == "Alt+Space");
        off.launcher.enabled = false;
        assert!(off.tidy().dock.enabled);
        assert_eq!((s.dock.size, s.accent), (72., None));
    }
}
