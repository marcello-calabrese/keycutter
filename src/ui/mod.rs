//! The screens. They draw what the controller and `navigation` say and pass clicks
//! to them. They hold no rules.

pub mod app;
pub mod assets;
mod form;
mod guide_page;
mod main_window;
#[cfg(test)]
mod screen_tests;
mod settings_page;
mod shortcuts_page;
mod sidebar;
mod test_page;
pub mod theme;
mod widgets;
