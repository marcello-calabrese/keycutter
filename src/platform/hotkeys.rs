//! Registers combinations through the `global-hotkey` crate.

use std::collections::HashMap;

use async_channel::Sender;
use global_hotkey::{
    Error, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};

use crate::{
    model::{KeyCombo, MainKey},
    ports::{AppEvent, HotkeyRegistrar, HotkeyToken, RegisterError},
};

fn code(key: MainKey) -> Code {
    match key {
        MainKey::A => Code::KeyA,
        MainKey::B => Code::KeyB,
        MainKey::C => Code::KeyC,
        MainKey::D => Code::KeyD,
        MainKey::E => Code::KeyE,
        MainKey::F => Code::KeyF,
        MainKey::G => Code::KeyG,
        MainKey::H => Code::KeyH,
        MainKey::I => Code::KeyI,
        MainKey::J => Code::KeyJ,
        MainKey::K => Code::KeyK,
        MainKey::L => Code::KeyL,
        MainKey::M => Code::KeyM,
        MainKey::N => Code::KeyN,
        MainKey::O => Code::KeyO,
        MainKey::P => Code::KeyP,
        MainKey::Q => Code::KeyQ,
        MainKey::R => Code::KeyR,
        MainKey::S => Code::KeyS,
        MainKey::T => Code::KeyT,
        MainKey::U => Code::KeyU,
        MainKey::V => Code::KeyV,
        MainKey::W => Code::KeyW,
        MainKey::X => Code::KeyX,
        MainKey::Y => Code::KeyY,
        MainKey::Z => Code::KeyZ,
        MainKey::Digit0 => Code::Digit0,
        MainKey::Digit1 => Code::Digit1,
        MainKey::Digit2 => Code::Digit2,
        MainKey::Digit3 => Code::Digit3,
        MainKey::Digit4 => Code::Digit4,
        MainKey::Digit5 => Code::Digit5,
        MainKey::Digit6 => Code::Digit6,
        MainKey::Digit7 => Code::Digit7,
        MainKey::Digit8 => Code::Digit8,
        MainKey::Digit9 => Code::Digit9,
        MainKey::F1 => Code::F1,
        MainKey::F2 => Code::F2,
        MainKey::F3 => Code::F3,
        MainKey::F4 => Code::F4,
        MainKey::F5 => Code::F5,
        MainKey::F6 => Code::F6,
        MainKey::F7 => Code::F7,
        MainKey::F8 => Code::F8,
        MainKey::F9 => Code::F9,
        MainKey::F10 => Code::F10,
        MainKey::F11 => Code::F11,
        MainKey::F13 => Code::F13,
        MainKey::F14 => Code::F14,
        MainKey::F15 => Code::F15,
        MainKey::F16 => Code::F16,
        MainKey::F17 => Code::F17,
        MainKey::F18 => Code::F18,
        MainKey::F19 => Code::F19,
        MainKey::F20 => Code::F20,
        MainKey::F21 => Code::F21,
        MainKey::F22 => Code::F22,
        MainKey::F23 => Code::F23,
        MainKey::F24 => Code::F24,
        MainKey::Space => Code::Space,
        MainKey::Insert => Code::Insert,
        MainKey::Delete => Code::Delete,
        MainKey::Home => Code::Home,
        MainKey::End => Code::End,
        MainKey::PageUp => Code::PageUp,
        MainKey::PageDown => Code::PageDown,
        MainKey::Left => Code::ArrowLeft,
        MainKey::Right => Code::ArrowRight,
        MainKey::Up => Code::ArrowUp,
        MainKey::Down => Code::ArrowDown,
    }
}

fn hotkey(combo: KeyCombo) -> HotKey {
    let held = combo.modifiers();
    let mut modifiers = Modifiers::empty();
    for (on, flag) in [
        (held.ctrl, Modifiers::CONTROL),
        (held.alt, Modifiers::ALT),
        (held.shift, Modifiers::SHIFT),
        (held.win, Modifiers::META),
    ] {
        if on {
            modifiers |= flag;
        }
    }
    HotKey::new(Some(modifiers), code(combo.key()))
}

fn register_error(error: Error) -> RegisterError {
    match error {
        Error::AlreadyRegistered(_) => RegisterError::AlreadyInUse,
        Error::OsError(error) => RegisterError::Other(error.raw_os_error().unwrap_or(0)),
        // These carry no Windows code.
        other => {
            tracing::error!(error = ?std::mem::discriminant(&other), "registration failed");
            RegisterError::Other(0)
        }
    }
}

/// The registrar backed by Windows. It must live on the main thread.
pub struct GlobalHotkeys {
    manager: GlobalHotKeyManager,
    registered: HashMap<u32, HotKey>,
}

impl GlobalHotkeys {
    /// Creates the hidden window that receives the keypresses.
    ///
    /// # Errors
    /// The Windows error code, or 0 if there is none.
    pub fn new() -> Result<Self, i32> {
        match GlobalHotKeyManager::new() {
            Ok(manager) => Ok(Self {
                manager,
                registered: HashMap::new(),
            }),
            Err(Error::OsError(error)) => Err(error.raw_os_error().unwrap_or(0)),
            Err(_) => Err(0),
        }
    }
}

/// Puts an event in the channel for each press. Releases are not forwarded.
pub fn forward_presses(events: Sender<AppEvent>) {
    // The function may run while GPUI is busy, so it only queues (SPEC.md 6.4).
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            // The channel is unbounded: sending fails only when the app is ending.
            let _ = events.try_send(AppEvent::HotkeyPressed(HotkeyToken(event.id)));
        }
    }));
}

impl HotkeyRegistrar for GlobalHotkeys {
    fn register(&mut self, combo: KeyCombo) -> Result<HotkeyToken, RegisterError> {
        let hotkey = hotkey(combo);
        self.manager.register(hotkey).map_err(register_error)?;
        self.registered.insert(hotkey.id(), hotkey);
        Ok(HotkeyToken(hotkey.id()))
    }

    fn unregister(&mut self, token: HotkeyToken) -> Result<(), RegisterError> {
        match self.registered.remove(&token.0) {
            Some(hotkey) => self.manager.unregister(hotkey).map_err(register_error),
            None => Ok(()),
        }
    }
}

/// Stands in when Windows gave no registrar: it refuses everything (SPEC.md 6.7).
pub struct RefusingHotkeys(pub i32);

impl HotkeyRegistrar for RefusingHotkeys {
    fn register(&mut self, _: KeyCombo) -> Result<HotkeyToken, RegisterError> {
        Err(RegisterError::Other(self.0))
    }

    fn unregister(&mut self, _: HotkeyToken) -> Result<(), RegisterError> {
        Ok(())
    }
}
