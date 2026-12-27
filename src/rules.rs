//! The rules on names and combinations (R5 to R14), and the two decisions about a
//! program that could not be opened (SPEC.md 6.6).

use std::path::{Path, PathBuf};

use crate::{
    model::{Binding, BindingId, BindingName, KeyCombo, MainKey, Modifiers},
    ports::LaunchError,
};

/// The most shortcuts the list holds (R3).
pub const MAX_BINDINGS: usize = 100;

/// Why a combination cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComboProblem {
    /// R10: Shift alone, or no modifier.
    NeedsCtrlOrAlt,
    /// R11: off limits.
    Reserved,
    /// R13: another shortcut, named here, already uses it.
    UsedBy(BindingName),
}

/// Why a usable combination deserves a warning (R12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComboWarning {
    /// M7.
    CommonInPrograms,
    /// M8, with the character the combination types.
    TypesCharacter(char),
}

/// R11, apart from the modifiers that R10 asks for.
fn is_reserved(combo: KeyCombo) -> bool {
    let Modifiers {
        ctrl,
        alt,
        shift,
        win,
    } = combo.modifiers();
    let security_screen = ctrl && alt && combo.key() == MainKey::Delete;
    let close_window = alt && !ctrl && !shift && combo.key() == MainKey::F4;
    win || security_screen || close_window
}

/// Checks a combination in the order of R14 and reports only the first problem.
///
/// # Arguments
/// * `combo` - the combination to check. R9 holds already, because of its type.
/// * `others` - the saved shortcuts.
/// * `editing` - the shortcut being edited, which is not compared with itself.
///
/// # Returns
/// Nothing if the combination can be used.
///
/// # Errors
/// The first [`ComboProblem`] found.
///
/// # Examples
/// ```
/// # use keycutter::rules::check_combo;
/// assert!(check_combo("Ctrl+Alt+N".parse().unwrap(), &[], None).is_ok());
/// assert!(check_combo("Shift+N".parse().unwrap(), &[], None).is_err());
/// ```
pub fn check_combo(
    combo: KeyCombo,
    others: &[Binding],
    editing: Option<BindingId>,
) -> Result<(), ComboProblem> {
    let held = combo.modifiers();
    // The Windows key is reported before a missing Ctrl or Alt (M6, not M5).
    if held.win {
        return Err(ComboProblem::Reserved);
    }
    if !held.ctrl && !held.alt {
        return Err(ComboProblem::NeedsCtrlOrAlt);
    }
    if is_reserved(combo) {
        return Err(ComboProblem::Reserved);
    }
    match others
        .iter()
        .find(|b| Some(b.id()) != editing && b.combo() == combo)
    {
        Some(owner) => Err(ComboProblem::UsedBy(owner.name().clone())),
        None => Ok(()),
    }
}

/// Keys that programs commonly use with Ctrl+Shift (the third row of R12).
const CTRL_SHIFT_COMMON: [MainKey; 16] = [
    MainKey::C,
    MainKey::F,
    MainKey::I,
    MainKey::N,
    MainKey::P,
    MainKey::S,
    MainKey::T,
    MainKey::V,
    MainKey::Z,
    MainKey::Digit0,
    MainKey::Left,
    MainKey::Right,
    MainKey::Up,
    MainKey::Down,
    MainKey::Home,
    MainKey::End,
];

/// The warning for a combination that passed [`check_combo`] (R12).
///
/// # Arguments
/// * `combo` - the combination.
/// * `typed` - the character Ctrl+Alt plus this key types on the current layout.
///
/// # Returns
/// The warning, or `None`.
pub fn combo_warning(combo: KeyCombo, typed: Option<char>) -> Option<ComboWarning> {
    let held = combo.modifiers();
    let common = match (held.ctrl, held.alt, held.shift) {
        (true, false, false) => true,
        (false, true, false) => combo.key() != MainKey::F4,
        (true, false, true) => CTRL_SHIFT_COMMON.contains(&combo.key()),
        (true, true, _) => {
            return typed
                .filter(|_| combo.key().is_letter_or_digit())
                .map(ComboWarning::TypesCharacter);
        }
        (false, false, _) | (false, true, true) => false,
    };
    common.then_some(ComboWarning::CommonInPrograms)
}

/// The shortcut that already has this name, ignoring upper and lower case (R6).
pub fn same_name<'a>(
    name: &BindingName,
    others: &'a [Binding],
    editing: Option<BindingId>,
) -> Option<&'a Binding> {
    let wanted = name.as_str().to_lowercase();
    others
        .iter()
        .find(|b| Some(b.id()) != editing && b.name().as_str().to_lowercase() == wanted)
}

/// What a Windows error code from opening a program means (SPEC.md 6.6).
pub fn launch_error(windows_code: u32) -> LaunchError {
    match windows_code {
        2 | 3 => LaunchError::NotFound,
        5 => LaunchError::AccessDenied,
        1223 => LaunchError::Declined,
        other => LaunchError::Other(other),
    }
}

/// Whether the target of a `.lnk` file is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetState {
    /// A file or folder is there.
    Exists,
    /// It, its drive, its server or its share was not found.
    Missing,
    /// It could not be looked at.
    Unknown,
}

/// What a Windows error from looking at a `.lnk` target says about it (SPEC.md 6.6).
pub fn target_state_from_error(windows_code: i32) -> TargetState {
    // Not found, path not found, no such drive, server not found, share not found.
    match windows_code {
        2 | 3 | 15 | 53 | 67 => TargetState::Missing,
        _ => TargetState::Unknown,
    }
}

/// True for `C:\...` and `\\server\share\...`.
fn is_full_path(path: &str) -> bool {
    match path.as_bytes() {
        [drive, b':', b'\\', ..] => drive.is_ascii_alphabetic(),
        [b'\\', b'\\', ..] => {
            let mut parts = path[2..].split('\\');
            let server = parts.next().unwrap_or_default();
            let share = parts.next().unwrap_or_default();
            // `\\?\` and `\\.\` are device paths, not servers.
            !server.is_empty() && server != "?" && server != "." && !share.is_empty()
        }
        _ => false,
    }
}

/// Used only after a `.lnk` failed with 1223. The target to report as
/// `LinkTargetMissing`, or `None` if the failure stays `Declined`.
///
/// # Arguments
/// * `target` - the path in the `.lnk` with environment variables filled in.
/// * `state` - looks at a path. It is called only for a full path.
///
/// # Returns
/// The missing target, or `None`.
pub fn missing_link_target(
    target: Option<&Path>,
    state: impl Fn(&Path) -> TargetState,
) -> Option<PathBuf> {
    let target = target?;
    let text = target.to_str()?;
    // A `%` left over means a variable that could not be filled in.
    if !is_full_path(text) || text.contains('%') {
        return None;
    }
    (state(target) == TargetState::Missing).then(|| target.to_path_buf())
}
