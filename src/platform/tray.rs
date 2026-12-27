//! The tray icon and its menu (R48, R50), through the `tray-icon` crate.

use std::sync::Arc;

use async_channel::Sender;
use thiserror::Error;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::{
    messages::{OPEN_APP, QUIT},
    ports::AppEvent,
};

const OPEN_ID: &str = "open";
const QUIT_ID: &str = "quit";

/// Why there is no tray icon.
#[derive(Debug, Error)]
pub enum TrayError {
    /// The icon in the program file could not be loaded.
    #[error("the icon could not be loaded")]
    Icon(#[from] tray_icon::BadIcon),
    /// The menu could not be built.
    #[error("the menu could not be built")]
    Menu(#[from] tray_icon::menu::Error),
    /// Windows refused the icon.
    #[error("the tray icon could not be created")]
    Tray(#[from] tray_icon::Error),
}

/// The tray icon. It disappears when this value is dropped.
pub struct Tray(TrayIcon);

impl Tray {
    /// Shows the icon.
    ///
    /// # Arguments
    /// * `tooltip` - the first tooltip.
    /// * `events` - where clicks are sent.
    ///
    /// # Errors
    /// [`TrayError`] if the icon cannot be shown.
    pub fn new(tooltip: &str, events: Sender<AppEvent>) -> Result<Self, TrayError> {
        let menu = Menu::new();
        menu.append(&MenuItem::with_id(OPEN_ID, OPEN_APP, true, None))?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&MenuItem::with_id(QUIT_ID, QUIT, true, None))?;

        // Both handlers only queue an event (SPEC.md 6.4).
        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = clicks.try_send(AppEvent::ShowWindow);
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let event = match event.id.0.as_str() {
                OPEN_ID => AppEvent::ShowWindow,
                QUIT_ID => AppEvent::Quit,
                _ => return,
            };
            let _ = events.try_send(event);
        })));

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(tooltip)
            // Resource 1 is the icon that build.rs puts in the program file.
            .with_icon(Icon::from_resource(1, None)?)
            .build()?;
        Ok(Self(icon))
    }

    /// Changes the text shown when the mouse rests on the icon.
    pub fn set_tooltip(&self, text: &str) {
        if let Err(error) = self.0.set_tooltip(Some(text)) {
            tracing::warn!(%error, "the tooltip could not be changed");
        }
    }
}
