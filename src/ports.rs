//! The traits through which the controller reaches the outside world, and the
//! events that come back. Tests replace each trait with a fake.

use std::path::PathBuf;

use thiserror::Error;

use crate::{
    model::{Binding, BindingId, BindingName, KeyCombo, MainKey, ProgramPath},
    sorting::SortOrder,
};

/// What a registrar returns for a registered combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyToken(pub u32);

/// Why a combination could not be registered or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RegisterError {
    /// Windows or another program holds it.
    #[error("the combination is already in use")]
    AlreadyInUse,
    /// Any other failure, with the Windows error code (0 if there is none).
    #[error("Windows error {0}")]
    Other(i32),
}

/// Registers combinations with Windows.
pub trait HotkeyRegistrar {
    /// Asks to be told when the combination is pressed.
    ///
    /// # Errors
    /// [`RegisterError`] if Windows refuses.
    fn register(&mut self, combo: KeyCombo) -> Result<HotkeyToken, RegisterError>;

    /// Releases a combination.
    ///
    /// # Errors
    /// [`RegisterError`] if Windows refuses.
    fn unregister(&mut self, token: HotkeyToken) -> Result<(), RegisterError>;
}

/// Why the file could not be written.
#[derive(Debug, Error)]
pub enum StoreError {
    /// R45: the file must not be touched.
    #[error("storage is blocked")]
    Blocked,
    /// Writing failed.
    #[error("the file could not be written")]
    Io(#[from] std::io::Error),
    /// The list could not be turned into JSON.
    #[error("the list could not be encoded")]
    Encode(#[from] serde_json::Error),
}

impl StoreError {
    /// The Windows error code of a failed write, for the diagnostics log.
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::Io(error) => error.raw_os_error(),
            Self::Blocked | Self::Encode(_) => None,
        }
    }
}

/// Loads and saves the list.
pub trait BindingStore {
    /// Reads the file.
    fn load(&mut self) -> LoadOutcome;

    /// Replaces the file.
    ///
    /// # Errors
    /// [`StoreError`] if the file could not be replaced. The old file is then intact.
    fn save(&mut self, bindings: &[Binding], sort: SortOrder) -> Result<(), StoreError>;
}

/// The result of loading.
#[derive(Debug)]
pub enum LoadOutcome {
    /// Includes "no file yet", as an empty list with `OldestFirst`.
    Loaded {
        /// The stored list.
        bindings: Vec<Binding>,
        /// The stored sort choice.
        sort: SortOrder,
    },
    /// R44: the file was damaged and has been renamed.
    Corrupt {
        /// Its new full path.
        kept_as: PathBuf,
    },
    /// R45: the file is left alone and nothing may be saved.
    Blocked {
        /// The file.
        path: PathBuf,
    },
}

/// Tells one test apart from another. The controller counts up from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestNumber(pub u64);

/// Tells one file check apart from another. The controller counts up from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckNumber(pub u64);

/// Why a program is being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchPurpose {
    /// A shortcut was pressed.
    Normal,
    /// Step 2 of the test with this number.
    Test(TestNumber),
}

/// A program to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchRequest {
    /// The shortcut's name, for messages.
    pub name: BindingName,
    /// What to open.
    pub program: ProgramPath,
    /// Why.
    pub purpose: LaunchPurpose,
}

/// Why a program could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// M14.
    NotFound,
    /// M35, with the target's path.
    LinkTargetMissing(PathBuf),
    /// M15.
    AccessDenied,
    /// The user said No: no message, or M24 in a test.
    Declined,
    /// M16.
    Other(u32),
}

impl LaunchError {
    /// The Windows error code behind this failure, for the diagnostics log. A
    /// missing link target is reported as 1223, which is what Windows returned.
    pub fn code(&self) -> u32 {
        match self {
            Self::NotFound => 2,
            Self::AccessDenied => 5,
            Self::LinkTargetMissing(_) | Self::Declined => 1223,
            Self::Other(code) => *code,
        }
    }
}

/// Opens programs.
pub trait Launcher {
    /// Returns at once. The result arrives later as `AppEvent::LaunchFinished`.
    fn launch(&self, request: LaunchRequest);
}

/// Looks for program files.
pub trait ProgramFiles {
    /// True if the program file is there now.
    fn is_file(&self, program: &ProgramPath) -> bool;

    /// Returns at once. The result arrives later as `AppEvent::ProgramsChecked`,
    /// carrying the same `number`.
    fn check_all(&self, number: CheckNumber, programs: Vec<(BindingId, ProgramPath)>);
}

/// Why the start-with-Windows setting could not be read or changed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{reason}")]
pub struct AutostartError {
    reason: String,
}

impl AutostartError {
    /// Wraps the operating system's text.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

/// The start-with-Windows entry.
pub trait Autostart {
    /// Whether Windows will start the app.
    ///
    /// # Errors
    /// [`AutostartError`] if it cannot be read.
    fn is_enabled(&self) -> Result<bool, AutostartError>;

    /// Writes or removes the entry.
    ///
    /// # Errors
    /// [`AutostartError`] if it cannot be changed.
    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError>;
}

/// The keyboard layout in use.
pub trait KeyboardLayout {
    /// The character Ctrl+Alt (and Shift, if set) plus this key would type, if any.
    fn altgr_character(&self, key: MainKey, shift: bool) -> Option<char>;
}

/// What the outside world tells the controller.
#[derive(Debug)]
pub enum AppEvent {
    /// A registered combination was pressed.
    HotkeyPressed(HotkeyToken),
    /// A program was opened, or not.
    LaunchFinished {
        /// What was asked.
        request: LaunchRequest,
        /// How it went.
        result: Result<(), LaunchError>,
    },
    /// Which program files are there: `true` means present.
    ProgramsChecked {
        /// The number given to `check_all`.
        number: CheckNumber,
        /// For each shortcut asked about, whether its program file is there.
        found: Vec<(BindingId, bool)>,
    },
    /// The tray or a second copy asked for the window.
    ShowWindow,
    /// The tray menu's Quit.
    Quit,
}
