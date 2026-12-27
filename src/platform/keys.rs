//! Reads which keys are down, and finds the character typed by AltGr (SPEC.md 6.6).

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, MAPVK_VK_TO_VSC, MapVirtualKeyExW,
    ToUnicodeEx, VIRTUAL_KEY, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME,
    VK_INSERT, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE,
    VK_UP,
};

use crate::{
    controller::KeyScan,
    model::{KeyCombo, MainKey, Modifiers},
    ports::KeyboardLayout,
};

/// True if Esc is held down now, also when another window received the press.
pub fn escape_is_down() -> bool {
    // SAFETY: takes a key number only and has no other requirements.
    let state = unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) };
    // The top bit says "down", which makes the signed number negative.
    state < 0
}

/// Windows' number for a key.
fn virtual_key(key: MainKey) -> VIRTUAL_KEY {
    // F1 to F24 are numbered in a row, F12 included.
    let function = |number: u16| VIRTUAL_KEY(VK_F1.0 + number - 1);
    match key {
        MainKey::Space => VK_SPACE,
        MainKey::Insert => VK_INSERT,
        MainKey::Delete => VK_DELETE,
        MainKey::Home => VK_HOME,
        MainKey::End => VK_END,
        MainKey::PageUp => VK_PRIOR,
        MainKey::PageDown => VK_NEXT,
        MainKey::Left => VK_LEFT,
        MainKey::Right => VK_RIGHT,
        MainKey::Up => VK_UP,
        MainKey::Down => VK_DOWN,
        MainKey::F1 => function(1),
        MainKey::F2 => function(2),
        MainKey::F3 => function(3),
        MainKey::F4 => function(4),
        MainKey::F5 => function(5),
        MainKey::F6 => function(6),
        MainKey::F7 => function(7),
        MainKey::F8 => function(8),
        MainKey::F9 => function(9),
        MainKey::F10 => function(10),
        MainKey::F11 => function(11),
        MainKey::F13 => function(13),
        MainKey::F14 => function(14),
        MainKey::F15 => function(15),
        MainKey::F16 => function(16),
        MainKey::F17 => function(17),
        MainKey::F18 => function(18),
        MainKey::F19 => function(19),
        MainKey::F20 => function(20),
        MainKey::F21 => function(21),
        MainKey::F22 => function(22),
        MainKey::F23 => function(23),
        MainKey::F24 => function(24),
        // For letters and digits the number is the character's own code.
        MainKey::A
        | MainKey::B
        | MainKey::C
        | MainKey::D
        | MainKey::E
        | MainKey::F
        | MainKey::G
        | MainKey::H
        | MainKey::I
        | MainKey::J
        | MainKey::K
        | MainKey::L
        | MainKey::M
        | MainKey::N
        | MainKey::O
        | MainKey::P
        | MainKey::Q
        | MainKey::R
        | MainKey::S
        | MainKey::T
        | MainKey::U
        | MainKey::V
        | MainKey::W
        | MainKey::X
        | MainKey::Y
        | MainKey::Z
        | MainKey::Digit0
        | MainKey::Digit1
        | MainKey::Digit2
        | MainKey::Digit3
        | MainKey::Digit4
        | MainKey::Digit5
        | MainKey::Digit6
        | MainKey::Digit7
        | MainKey::Digit8
        | MainKey::Digit9 => VIRTUAL_KEY(key.name().bytes().next().map_or(0, u16::from)),
    }
}

/// True if the key was down when the message now being handled was sent.
fn down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: GetKeyState takes any key code and touches no memory of ours.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// Which of the 70 keys and the modifiers are down.
pub fn scan() -> KeyScan {
    let modifiers = Modifiers {
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
        win: down(VK_LWIN) || down(VK_RWIN),
    };
    let mut pressed = MainKey::ALL.iter().filter(|&&key| down(virtual_key(key)));
    match (pressed.next(), pressed.next()) {
        (None, _) => KeyScan::NoAllowedKey,
        (Some(&key), None) => KeyScan::One(KeyCombo::new(modifiers, key)),
        (Some(_), Some(_)) => KeyScan::Several,
    }
}

/// The keyboard layout of the calling thread.
#[derive(Debug, Default)]
pub struct WindowsLayout;

impl KeyboardLayout for WindowsLayout {
    fn altgr_character(&self, key: MainKey, shift: bool) -> Option<char> {
        let key = u32::from(virtual_key(key).0);
        // One byte per key; the high bit means "down".
        let mut state = [0_u8; 256];
        for held in [VK_CONTROL, VK_MENU]
            .into_iter()
            .chain(shift.then_some(VK_SHIFT))
        {
            state[usize::from(held.0)] = 0x80;
        }
        let mut typed = [0_u16; 8];
        // SAFETY: every pointer refers to a local array whose length is passed with
        // it. Flag 4 keeps the real keyboard state, including dead keys, unchanged.
        let length = unsafe {
            let layout = GetKeyboardLayout(0);
            let scan = MapVirtualKeyExW(key, MAPVK_VK_TO_VSC, Some(layout));
            ToUnicodeEx(key, scan, &state, &mut typed, 4, Some(layout))
        };
        // 0 means nothing; -1 means an accent key, which still types a character.
        if length == 0 {
            return None;
        }
        char::decode_utf16(typed)
            .next()
            .and_then(Result::ok)
            .filter(|c| !c.is_control())
    }
}
