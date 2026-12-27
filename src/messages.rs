//! All the text of SPEC.md 5.1, and every button, page, status and verdict label.

use std::{fmt, path::PathBuf};

use crate::{
    model::{BindingName, KeyCombo},
    sorting::SortOrder,
};

macro_rules! labels {
    ($($(#[$doc:meta])* $name:ident = $text:literal;)*) => {
        $($(#[$doc])* pub const $name: &str = $text;)*
    };
}

labels! {
    /// The app's name.
    APP_NAME = "Key Cutter";
    /// Sidebar item and page heading.
    SHORTCUTS = "Shortcuts";
    /// Sidebar item and page heading.
    NEEDS_ATTENTION = "Needs attention";
    /// Small heading in the sidebar.
    APP_HEADING = "App";
    /// Sidebar item and page heading.
    SETTINGS = "Settings";
    /// Sidebar item and page heading.
    GUIDE = "Guide";
    /// Button above the list, and the form's heading.
    ADD_SHORTCUT = "Add shortcut";
    /// The form's heading when editing.
    EDIT_SHORTCUT = "Edit shortcut";
    /// Button under the empty list.
    READ_THE_GUIDE = "Read the guide";
    /// Row button.
    TEST = "Test";
    /// Row button.
    EDIT = "Edit";
    /// Row button and the button of the delete question.
    DELETE = "Delete";
    /// Title of the delete question.
    DELETE_TITLE = "Delete shortcut";
    /// Button.
    CANCEL = "Cancel";
    /// Button.
    CLOSE = "Close";
    /// Button.
    TEST_AGAIN = "Test again";
    /// Button.
    SAVE = "Save";
    /// Button.
    SAVE_AND_TEST = "Save and test";
    /// Button.
    RECORD = "Record";
    /// The Record button while recording.
    STOP = "Stop";
    /// Button.
    BROWSE = "Browse";
    /// Form field.
    NAME = "Name";
    /// Form field.
    COMBINATION = "Combination";
    /// Form field.
    PROGRAM = "Program";
    /// An empty form field.
    NONE = "None";
    /// The combination field while recording.
    PRESS_KEYS = "Press the keys now. Esc cancels.";
    /// Verdict.
    WORKS = "Works";
    /// Verdict.
    DOES_NOT_WORK = "Does not work";
    /// Verdict.
    NOT_FINISHED = "Not finished";
    /// Very large line while the program is being opened.
    OPENING = "Opening";
    /// Status.
    ACTIVE = "Active";
    /// Status.
    UNAVAILABLE = "Unavailable: combination in use";
    /// Status.
    PROGRAM_NOT_FOUND = "Program not found";
    /// Sort choice.
    OLDEST_FIRST = "Oldest first";
    /// Sort choice.
    NEWEST_FIRST = "Newest first";
    /// Sort choice.
    NAME_A_TO_Z = "Name A to Z";
    /// Text before the choice in the closed dropdown.
    SORT_PREFIX = "Sort: ";
    /// The dropdown's name for screen readers.
    SORT = "Sort";
    /// Switch on the Settings page.
    START_WITH_WINDOWS = "Start with Windows";
    /// Beside the switch.
    ON = "on";
    /// Beside the switch.
    OFF = "off";
    /// Tray menu item.
    OPEN_APP = "Open Key Cutter";
    /// Tray menu item.
    QUIT = "Quit";
    /// Start of an error.
    ERROR_PREFIX = "Error:";
    /// Start of a warning.
    WARNING_PREFIX = "Warning:";
}

impl SortOrder {
    /// The label of this choice.
    pub fn label(self) -> &'static str {
        match self {
            Self::OldestFirst => OLDEST_FIRST,
            Self::NewestFirst => NEWEST_FIRST,
            Self::NameAToZ => NAME_A_TO_Z,
        }
    }
}

/// The line under `Opening` on the test page.
pub fn keypress_received(file_name: &str) -> String {
    format!("Keypress received. Opening {file_name}...")
}

/// The small line at the top of the test page.
pub fn test_heading(name: &BindingName) -> String {
    format!("{TEST}: {name}")
}

/// The tray tooltip (R50).
pub fn tooltip(needing_attention: usize) -> String {
    match needing_attention {
        0 => APP_NAME.to_owned(),
        1 => format!("{APP_NAME} - 1 shortcut needs attention"),
        n => format!("{APP_NAME} - {n} shortcuts need attention"),
    }
}

/// How a message is marked on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Starts with `Error:`.
    Error,
    /// Starts with `Warning:`.
    Warning,
}

/// The messages M1 to M35. `Display` gives the exact text, without `Error:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// M1.
    LimitReached,
    /// M2.
    NameInvalid,
    /// M3, with the existing name.
    NameTaken(BindingName),
    /// M4.
    KeyNotAllowed,
    /// M5.
    NeedsCtrlOrAlt,
    /// M6.
    Reserved(KeyCombo),
    /// M7.
    CommonInPrograms(KeyCombo),
    /// M8.
    TypesCharacter {
        /// The combination.
        combo: KeyCombo,
        /// What it types.
        character: char,
    },
    /// M9.
    UsedBy {
        /// The combination.
        combo: KeyCombo,
        /// The shortcut that uses it.
        name: BindingName,
    },
    /// M10.
    InUseElsewhere(KeyCombo),
    /// M11.
    RegisterFailed {
        /// The combination.
        combo: KeyCombo,
        /// The Windows error code.
        code: i32,
    },
    /// M12.
    NoKeyArrived,
    /// M13.
    ProgramUnusable,
    /// M14.
    ProgramNotFound {
        /// The shortcut.
        name: BindingName,
        /// Its program.
        path: PathBuf,
    },
    /// M15.
    AccessDenied {
        /// The shortcut.
        name: BindingName,
        /// Its program.
        path: PathBuf,
    },
    /// M16.
    OpenFailed {
        /// The shortcut.
        name: BindingName,
        /// The Windows error code.
        code: u32,
        /// Its program.
        path: PathBuf,
    },
    /// M17.
    SaveFailed,
    /// M18.
    ConfirmDelete {
        /// The shortcut.
        name: BindingName,
        /// Its combination.
        combo: KeyCombo,
    },
    /// M19.
    TestCombinationInUse(KeyCombo),
    /// M20.
    PressNow(KeyCombo),
    /// M21.
    NoKeypress,
    /// M22, with the program's file name.
    Opened(String),
    /// M23, holding the M14, M15, M16 or M35 that says why.
    KeypressButNotOpened(Box<Message>),
    /// M24.
    PromptDeclined,
    /// M25.
    FileCorrupt {
        /// The new name of the old file.
        file_name: String,
        /// The folder it is in.
        folder: PathBuf,
    },
    /// M26.
    FileBlocked {
        /// The file that was left alone.
        path: PathBuf,
    },
    /// M27.
    NoTray,
    /// M28, with the operating system's text.
    AutostartFailed(String),
    /// M29, with the Windows error code.
    NoShortcutsRegistered(i32),
    /// M30.
    EmptyList,
    /// M31.
    NothingNeedsAttention,
    /// M32.
    NotOpened,
    /// M33.
    KeepsRunning,
    /// M36.
    FileWindowFailed,
    /// M34.
    SortNotSaved,
    /// M35.
    LinkTargetMissing {
        /// The shortcut.
        name: BindingName,
        /// The `.lnk` file's name.
        file_name: String,
        /// What it points to.
        target: PathBuf,
    },
}

impl Message {
    /// Whether a banner or the form marks this as an error or a warning.
    pub fn severity(&self) -> Severity {
        match self {
            Self::CommonInPrograms(_)
            | Self::TypesCharacter { .. }
            | Self::NoKeyArrived
            | Self::FileCorrupt { .. }
            | Self::NoTray
            | Self::SortNotSaved => Severity::Warning,
            Self::LimitReached
            | Self::NameInvalid
            | Self::NameTaken(_)
            | Self::KeyNotAllowed
            | Self::NeedsCtrlOrAlt
            | Self::Reserved(_)
            | Self::UsedBy { .. }
            | Self::InUseElsewhere(_)
            | Self::RegisterFailed { .. }
            | Self::ProgramUnusable
            | Self::ProgramNotFound { .. }
            | Self::AccessDenied { .. }
            | Self::OpenFailed { .. }
            | Self::SaveFailed
            | Self::ConfirmDelete { .. }
            | Self::TestCombinationInUse(_)
            | Self::PressNow(_)
            | Self::NoKeypress
            | Self::Opened(_)
            | Self::KeypressButNotOpened(_)
            | Self::PromptDeclined
            | Self::FileBlocked { .. }
            | Self::AutostartFailed(_)
            | Self::NoShortcutsRegistered(_)
            | Self::EmptyList
            | Self::NothingNeedsAttention
            | Self::NotOpened
            | Self::KeepsRunning
            | Self::LinkTargetMissing { .. }
            | Self::FileWindowFailed => Severity::Error,
        }
    }

    /// The `Error:` or `Warning:` that a banner or the form puts first.
    pub fn prefix(&self) -> &'static str {
        match self.severity() {
            Severity::Error => ERROR_PREFIX,
            Severity::Warning => WARNING_PREFIX,
        }
    }

    /// M26 and M29 stay until the app is quit (SPEC.md 3.1).
    pub fn can_be_closed(&self) -> bool {
        !matches!(
            self,
            Self::FileBlocked { .. } | Self::NoShortcutsRegistered(_)
        )
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LimitReached => f.write_str(
                "You have reached the limit of 100 shortcuts. Delete one to add another.",
            ),
            Self::NameInvalid => f.write_str("Enter a name of 1 to 60 characters, on one line."),
            Self::NameTaken(name) => write!(
                f,
                "A shortcut named \"{name}\" already exists. Choose another name."
            ),
            Self::KeyNotAllowed => f.write_str(
                "That key cannot be used. Use a letter, a number, F1 to F11, F13 to F24, \
                 Space, Insert, Delete, Home, End, Page Up, Page Down or an arrow key.",
            ),
            Self::NeedsCtrlOrAlt => f.write_str("Add Ctrl or Alt to the combination."),
            Self::Reserved(combo) => write!(
                f,
                "{combo} is reserved by Windows. Choose another combination."
            ),
            Self::CommonInPrograms(combo) => write!(
                f,
                "{combo} is commonly used inside other programs. If you save it, it will \
                 stop working there."
            ),
            Self::TypesCharacter { combo, character } => write!(
                f,
                "{combo} types \"{character}\" on your keyboard. If you save it, you will \
                 not be able to type that character this way."
            ),
            Self::UsedBy { combo, name } => {
                write!(f, "{combo} is already used by your shortcut \"{name}\".")
            }
            Self::InUseElsewhere(combo) => write!(
                f,
                "{combo} is already in use by Windows or another program. Choose another \
                 combination."
            ),
            Self::RegisterFailed { combo, code } => write!(
                f,
                "Windows could not set up {combo} (error {code}). Choose another \
                 combination."
            ),
            Self::NoKeyArrived => f.write_str(
                "No key reached Key Cutter. If you pressed one, Windows or another program \
                 is probably using that combination. Try another.",
            ),
            Self::ProgramUnusable => {
                f.write_str("That program cannot be used. Choose an existing .exe or .lnk file.")
            }
            Self::ProgramNotFound { name, path } => write!(
                f,
                "\"{name}\" could not open because its program was not found: {}",
                path.display()
            ),
            Self::AccessDenied { name, path } => write!(
                f,
                "\"{name}\" could not open because Windows denied access to: {}",
                path.display()
            ),
            Self::OpenFailed { name, code, path } => write!(
                f,
                "\"{name}\" could not open its program (Windows error {code}): {}",
                path.display()
            ),
            Self::SaveFailed => f.write_str(
                "Your change could not be saved to disk, so nothing was changed. Check that \
                 the disk is not full, then try again.",
            ),
            Self::ConfirmDelete { name, combo } => {
                write!(f, "Delete \"{name}\" ({combo})? This cannot be undone.")
            }
            Self::TestCombinationInUse(combo) => write!(
                f,
                "{combo} could not be set up because Windows or another program is using \
                 it. Edit this shortcut and choose another combination."
            ),
            Self::PressNow(combo) => write!(f, "Press {combo} now. The program will open."),
            Self::NoKeypress => f.write_str(
                "No keypress arrived in 15 seconds. Try again. If it keeps failing, choose \
                 another combination.",
            ),
            Self::Opened(file_name) => write!(
                f,
                "The keypress arrived and Windows opened {file_name}. Key Cutter cannot \
                 check that the program's window appeared, so please confirm that you can \
                 see it."
            ),
            Self::KeypressButNotOpened(cause) => write!(
                f,
                "The keypress arrived, but the program did not open. {cause}"
            ),
            Self::PromptDeclined => f.write_str(
                "The keypress arrived, but the Windows permission prompt was declined, so \
                 the program did not open.",
            ),
            Self::FileCorrupt { file_name, folder } => write!(
                f,
                "Your saved shortcuts could not be understood, so the list starts empty. \
                 The old file was kept as {file_name} in {}.",
                folder.display()
            ),
            Self::FileBlocked { path } => write!(
                f,
                "Your saved shortcuts could not be opened, so nothing can be changed. The \
                 file was left as it is: {}. Close other programs that may be using it, or \
                 update Key Cutter, then quit and restart.",
                path.display()
            ),
            Self::NoTray => f.write_str(
                "The tray icon could not be created. Closing this window will quit Key \
                 Cutter.",
            ),
            Self::AutostartFailed(reason) => write!(
                f,
                "The \"Start with Windows\" setting could not be changed ({reason})."
            ),
            Self::NoShortcutsRegistered(code) => write!(
                f,
                "Windows did not let Key Cutter set up any shortcuts (error {code}). Quit \
                 and restart Key Cutter."
            ),
            Self::EmptyList => f.write_str(
                "No shortcuts yet. Select \"Add shortcut\" to create one, or read the guide \
                 to see how it works.",
            ),
            Self::NothingNeedsAttention => f.write_str("Nothing needs your attention."),
            Self::NotOpened => {
                f.write_str("Your shortcuts could not be opened. See the message above.")
            }
            Self::KeepsRunning => {
                f.write_str("Closing this window keeps Key Cutter running in the tray.")
            }
            Self::FileWindowFailed => {
                f.write_str("The Windows file window could not be opened. Try again.")
            }
            Self::SortNotSaved => f.write_str(
                "The sort order could not be saved, so it may be lost when you quit Key \
                 Cutter. Check that the disk is not full.",
            ),
            Self::LinkTargetMissing {
                name,
                file_name,
                target,
            } => write!(
                f,
                "\"{name}\" could not open. The Windows shortcut file {file_name} points \
                 to something that was not found: {}",
                target.display()
            ),
        }
    }
}
