//! Key Cutter: keyboard shortcuts that open programs from anywhere in Windows.
//!
//! The decision-making modules know nothing about GPUI or Windows. They reach the
//! outside through the traits in [`ports`] (similar to Python abstract base classes).

pub mod controller;
pub mod guide;
pub mod messages;
pub mod model;
pub mod navigation;
pub mod platform;
pub mod ports;
pub mod rules;
pub mod sorting;
pub mod storage;
pub mod test_session;
pub mod ui;
