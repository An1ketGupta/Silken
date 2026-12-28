//! Every Windows API call lives here. This is the only crate allowed to use `unsafe`.
//!
//! Window procedures and callbacks never run feature code. They queue an [`Event`],
//! and [`run`] hands events over one at a time, so features never see re-entrancy.
pub mod access;
pub mod agents;
pub mod apps;
pub mod background;
mod bluetooth;
mod brightness;
mod changes;
pub mod clipboard;
pub mod crash;
mod drives;
mod effect;
pub mod events;
pub mod files;
pub mod finder;
pub mod gfx;
mod icons;
pub mod idle;
pub mod nearby;
pub mod notes;
pub mod notice;
mod pack;
pub mod package;
pub mod paired;
pub mod picture;
pub mod player;
pub mod radio;
pub mod shell;
pub mod shots;
pub mod sound;
pub mod startup;
pub mod status;
pub mod system;
pub mod theme;
mod toasts;
pub mod wallpaper;
mod wifi;
pub mod window;
pub mod worker;

pub use events::{Event, Key, Value, WinId, With, run};
pub use shell_core::fullscreen::Rect;
pub use windows::Foundation as foundation;
pub use windows::UI::Composition as comp;
pub use windows::core::{HSTRING, Interface, Result, h};
pub use windows_numerics::{Vector2, Vector3};

pub(crate) fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub(crate) fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
