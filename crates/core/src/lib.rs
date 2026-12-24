//! Pure logic for the shell. No Windows calls, so everything here is unit-tested.
#![forbid(unsafe_code)]
pub mod apps;
pub mod calc;
pub mod edit;
pub mod fullscreen;
pub mod layout;
pub mod overview;
pub mod pages;
pub mod panel;
pub mod pointer;
pub mod search;
pub mod settings;
pub mod shortcut;
pub mod store;
