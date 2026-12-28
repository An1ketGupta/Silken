//! Look, motion and shared controls. Knows nothing about docks or launchers.
#![forbid(unsafe_code)]
pub mod friend;
pub mod glass;
pub mod look;
pub mod menu;
pub mod motion;
pub mod options;
pub mod paint;
pub mod player;
pub mod sheet;
pub mod text;
pub mod theme;
pub mod themes;
pub use glass::Glass;
pub use menu::{Menu, Outcome, Row};
pub use sheet::Sheet;
pub use theme::Theme;
