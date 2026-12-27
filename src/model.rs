//! The types of SPEC.md 4.1 and their conversion to and from text.
//!
//! For a Python reader: a "newtype" such as `BindingName(String)` wraps another type
//! so that only checked values can exist. The field is private, so the only way to
//! get one is through the checking function.

use std::{
    ffi::OsStr,
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

use thiserror::Error;

/// The number of a shortcut: 1 or more, unique in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BindingId(u32);

impl BindingId {
    /// The largest id that the file may hold (SPEC.md 4.4).
    pub const MAX: u32 = 1_000_000;

    /// Makes an id.
    ///
    /// # Arguments
    /// * `value` - a number from 1 to [`BindingId::MAX`].
    ///
    /// # Returns
    /// The id, or `None` if the number is out of range.
    pub fn new(value: u32) -> Option<Self> {
        (1..=Self::MAX).contains(&value).then_some(Self(value))
    }

    /// The number itself.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// Why a name was refused (R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NameError {
    /// Nothing is left after removing the spaces at both ends.
    #[error("the name is empty")]
    Empty,
    /// More than 60 characters.
    #[error("the name is longer than 60 characters")]
    TooLong,
    /// A line break, tab or other control character.
    #[error("the name holds a control character")]
    ControlCharacter,
}

/// A shortcut's name, already trimmed and checked (R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingName(String);

impl BindingName {
    /// The longest name, in characters.
    pub const MAX_CHARS: usize = 60;

    /// Removes the spaces at both ends and checks the rest.
    ///
    /// # Arguments
    /// * `text` - the name as typed.
    ///
    /// # Returns
    /// The checked name.
    ///
    /// # Errors
    /// [`NameError`] if the result is empty, too long or holds a control character.
    ///
    /// # Examples
    /// ```
    /// # use keycutter::model::BindingName;
    /// assert_eq!(BindingName::parse("  Notes  ").unwrap().as_str(), "Notes");
    /// ```
    pub fn parse(text: &str) -> Result<Self, NameError> {
        // Tabs and line breaks are not "spaces": they stay, and are then refused.
        let name = text.trim_matches(|c: char| c.is_whitespace() && !c.is_control());
        if name.is_empty() {
            Err(NameError::Empty)
        } else if name.chars().any(char::is_control) {
            Err(NameError::ControlCharacter)
        } else if name.chars().count() > Self::MAX_CHARS {
            Err(NameError::TooLong)
        } else {
            Ok(Self(name.to_owned()))
        }
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BindingName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The modifier keys held with the main key (R8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Either Ctrl key.
    pub ctrl: bool,
    /// Either Alt key.
    pub alt: bool,
    /// Either Shift key.
    pub shift: bool,
    /// Either Windows key. Kept only so that it can be recognised and refused.
    pub win: bool,
}

// A macro writes repetitive code at compile time. This one builds the `MainKey` enum,
// the list of all its values and their names from one table, so they cannot differ.
macro_rules! main_keys {
    ($($variant:ident => $name:literal),* $(,)?) => {
        /// The 70 keys that can end a combination (R9).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum MainKey {
            $(#[doc = concat!("The `", $name, "` key.")] $variant,)*
        }

        impl MainKey {
            /// Every allowed main key, in the order of R9.
            pub const ALL: &'static [MainKey] = &[$(MainKey::$variant),*];

            /// The spelling used on screen and in the file (SPEC.md 4.2).
            pub fn name(self) -> &'static str {
                match self {
                    $(MainKey::$variant => $name,)*
                }
            }
        }
    };
}

main_keys! {
    A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G", H => "H",
    I => "I", J => "J", K => "K", L => "L", M => "M", N => "N", O => "O", P => "P",
    Q => "Q", R => "R", S => "S", T => "T", U => "U", V => "V", W => "W", X => "X",
    Y => "Y", Z => "Z",
    Digit0 => "0", Digit1 => "1", Digit2 => "2", Digit3 => "3", Digit4 => "4",
    Digit5 => "5", Digit6 => "6", Digit7 => "7", Digit8 => "8", Digit9 => "9",
    F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
    F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F13 => "F13",
    F14 => "F14", F15 => "F15", F16 => "F16", F17 => "F17", F18 => "F18",
    F19 => "F19", F20 => "F20", F21 => "F21", F22 => "F22", F23 => "F23",
    F24 => "F24",
    Space => "Space", Insert => "Insert", Delete => "Delete", Home => "Home",
    End => "End", PageUp => "PageUp", PageDown => "PageDown", Left => "Left",
    Right => "Right", Up => "Up", Down => "Down",
}

impl MainKey {
    /// True for `A` to `Z` and the top row `0` to `9`.
    pub fn is_letter_or_digit(self) -> bool {
        // Only those keys have a name of one character.
        self.name().len() == 1
    }
}

/// Modifiers and one main key. It may hold a combination that R10 or R11 refuses,
/// so that the app can explain why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCombo {
    modifiers: Modifiers,
    key: MainKey,
}

impl KeyCombo {
    /// Puts a combination together.
    pub fn new(modifiers: Modifiers, key: MainKey) -> Self {
        Self { modifiers, key }
    }

    /// The modifiers held.
    pub fn modifiers(self) -> Modifiers {
        self.modifiers
    }

    /// The main key.
    pub fn key(self) -> MainKey {
        self.key
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Modifiers {
            ctrl,
            alt,
            shift,
            win,
        } = self.modifiers;
        for (held, name) in [
            (win, "Win+"),
            (ctrl, "Ctrl+"),
            (alt, "Alt+"),
            (shift, "Shift+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        f.write_str(self.key.name())
    }
}

/// The text is not a combination as SPEC.md 4.2 writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a combination")]
pub struct ParseComboError;

impl FromStr for KeyCombo {
    type Err = ParseComboError;

    /// Reads the strict form of SPEC.md 4.2, for example `Ctrl+Alt+N`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut rest = text;
        let mut modifiers = Modifiers::default();
        // Each prefix may appear once, and only in this order.
        for (held, prefix) in [
            (&mut modifiers.ctrl, "Ctrl+"),
            (&mut modifiers.alt, "Alt+"),
            (&mut modifiers.shift, "Shift+"),
        ] {
            if let Some(after) = rest.strip_prefix(prefix) {
                *held = true;
                rest = after;
            }
        }
        MainKey::ALL
            .iter()
            .find(|key| key.name() == rest)
            .map(|&key| Self::new(modifiers, key))
            .ok_or(ParseComboError)
    }
}

/// Why a path cannot be used as a program (R20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProgramError {
    /// Not a full path.
    #[error("the path is not a full path")]
    NotFullPath,
    /// Neither `.exe` nor `.lnk`.
    #[error("the file is not an .exe or .lnk file")]
    WrongExtension,
    /// The path is not valid Unicode (SPEC.md 5.2).
    #[error("the path is not valid Unicode")]
    NotUnicode,
    /// A character such as NUL or a line break would hide part of the path (R20).
    #[error("the path contains a control character")]
    ControlCharacter,
}

/// The full path of an `.exe` or `.lnk` file. Whether it exists is checked apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramPath(PathBuf);

impl ProgramPath {
    /// Checks the form of a path.
    ///
    /// # Arguments
    /// * `path` - the path of the program.
    ///
    /// # Returns
    /// The checked path.
    ///
    /// # Errors
    /// [`ProgramError`] if it is not Unicode, contains a control character, is not full,
    /// or has another extension.
    pub fn parse(path: &Path) -> Result<Self, ProgramError> {
        let Some(text) = path.to_str() else {
            return Err(ProgramError::NotUnicode);
        };
        // Windows stops reading a path at NUL, so the extension could be a disguise.
        if text.chars().any(char::is_control) {
            return Err(ProgramError::ControlCharacter);
        }
        if !path.is_absolute() {
            return Err(ProgramError::NotFullPath);
        }
        let allowed = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk"));
        if allowed {
            Ok(Self(path.to_path_buf()))
        } else {
            Err(ProgramError::WrongExtension)
        }
    }

    /// The path.
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// The last part of the path, for example `notepad.exe`.
    pub fn file_name(&self) -> String {
        file_name(&self.0)
    }

    /// True for a Windows shortcut file.
    pub fn is_link(&self) -> bool {
        self.0
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
    }
}

/// The last part of a path as text, or the whole path if it has no last part.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_else(|| OsStr::new(path))
        .to_string_lossy()
        .into_owned()
}

/// One saved shortcut (R1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    id: BindingId,
    name: BindingName,
    combo: KeyCombo,
    program: ProgramPath,
}

impl Binding {
    /// Puts a shortcut together from checked parts.
    pub fn new(id: BindingId, name: BindingName, combo: KeyCombo, program: ProgramPath) -> Self {
        Self {
            id,
            name,
            combo,
            program,
        }
    }

    /// The id.
    pub fn id(&self) -> BindingId {
        self.id
    }

    /// The name.
    pub fn name(&self) -> &BindingName {
        &self.name
    }

    /// The combination.
    pub fn combo(&self) -> KeyCombo {
        self.combo
    }

    /// The program.
    pub fn program(&self) -> &ProgramPath {
        &self.program
    }
}

/// What the form hands over when Save is pressed. Not yet checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The name as typed.
    pub name: String,
    /// The combination in the form.
    pub combo: KeyCombo,
    /// The program path in the form.
    pub program: PathBuf,
}
