//! Everything that talks to Windows. No rules live here.
//!
//! `unsafe` marks calls the compiler cannot check, needed to call Windows directly.
//! It appears only in `keys`, `launcher`, `picker` and `instance`.

pub mod autostart;
pub mod files;
pub mod hotkeys;
pub mod instance;
pub mod keys;
pub mod launcher;
pub mod picker;
pub mod tray;
