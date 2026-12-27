//! Opens programs, each on its own short-lived thread (SPEC.md 6.4 and 6.6).

use std::{
    ffi::OsString,
    fs,
    os::windows::ffi::{OsStrExt as _, OsStringExt as _},
    path::{Path, PathBuf},
    thread,
};

use async_channel::Sender;
use windows::{
    Win32::{
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
                CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, STGM_READ,
            },
            Environment::ExpandEnvironmentStringsW,
        },
        UI::{
            Shell::{
                IShellLinkW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                SLGP_RAWPATH, ShellExecuteExW, ShellLink,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HRESULT, Interface as _, PCWSTR, w},
};

use crate::{
    model::ProgramPath,
    ports::{AppEvent, LaunchError, LaunchRequest, Launcher},
    rules::{TargetState, launch_error, missing_link_target, target_state_from_error},
};

/// The longest path `IShellLinkW::GetPath` returns, with its closing zero.
const LINK_PATH_LENGTH: usize = 260;

/// Text as Windows wants it: 16-bit units ending in zero.
fn wide(text: &Path) -> Vec<u16> {
    text.as_os_str().encode_wide().chain([0]).collect()
}

/// The text before the first zero.
fn until_zero(units: &[u16]) -> &[u16] {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    &units[..end]
}

/// The Windows error code inside an `HRESULT`. `windows` returns a failed call's
/// code `n` as `0x8007000n`; anything else is passed on unchanged.
fn win32_code(result: HRESULT) -> u32 {
    let bits = result.0.cast_unsigned();
    if bits & 0xFFFF_0000 == 0x8007_0000 {
        bits & 0xFFFF
    } else {
        bits
    }
}

/// Asks Windows to open the file. COM must be initialised on this thread.
///
/// # Errors
/// The Windows error code.
fn shell_open(program: &ProgramPath) -> Result<(), u32> {
    let file = wide(program.as_path());
    // R23: an .exe starts in its own folder; a .lnk carries its own settings.
    let folder = program
        .as_path()
        .parent()
        .filter(|_| !program.is_link())
        .map(wide);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: folder
            .as_ref()
            .map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` has its size set, and the strings it points to (`file`,
    // `folder`) live until the call returns, which SEE_MASK_NOASYNC makes final.
    unsafe { ShellExecuteExW(&mut info).map_err(|error| win32_code(error.code())) }
}

/// The path written in a `.lnk`, as stored. `None` if it holds none or cannot be read.
fn raw_link_target(link: &Path) -> Option<Vec<u16>> {
    let file = wide(link);
    let mut target = [0_u16; LINK_PATH_LENGTH];
    // SAFETY: COM is initialised on this thread. `file` ends in zero and outlives
    // `Load`; `GetPath` gets the buffer's length with it, and a null find-data
    // pointer is allowed. `Resolve` is never called.
    unsafe {
        let shell_link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let saved: IPersistFile = shell_link.cast().ok()?;
        saved.Load(PCWSTR(file.as_ptr()), STGM_READ).ok()?;
        shell_link
            .GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
    }
    let text = until_zero(&target);
    // A path that fills the buffer may have been cut short.
    let usable = !text.is_empty() && text.len() < LINK_PATH_LENGTH - 1;
    usable.then(|| text.iter().copied().chain([0]).collect())
}

/// Fills in variables such as `%ProgramFiles%`.
fn expand(text: &[u16]) -> Option<PathBuf> {
    let source = PCWSTR(text.as_ptr());
    // SAFETY: `text` ends in zero and outlives both calls. The first call only
    // asks for the length, and the second gets a buffer of that length.
    let expanded = unsafe {
        let length = ExpandEnvironmentStringsW(source, None);
        let mut buffer = vec![0_u16; usize::try_from(length).ok()?];
        let written = ExpandEnvironmentStringsW(source, Some(&mut buffer));
        if written == 0 || written > length {
            return None;
        }
        buffer
    };
    Some(OsString::from_wide(until_zero(&expanded)).into())
}

fn target_state(path: &Path) -> TargetState {
    match fs::metadata(path) {
        Ok(_) => TargetState::Exists,
        Err(error) => error
            .raw_os_error()
            .map_or(TargetState::Unknown, target_state_from_error),
    }
}

/// Opens a program and says why if it cannot.
fn open(program: &ProgramPath) -> Result<(), LaunchError> {
    // SAFETY: paired with CoUninitialize below, on this thread.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let result = shell_open(program).map_err(|code| {
        let error = launch_error(code);
        // Windows also answers 1223 for a .lnk whose target is missing (6.6).
        if error != LaunchError::Declined || !program.is_link() {
            return error;
        }
        let target = raw_link_target(program.as_path()).and_then(|raw| expand(&raw));
        missing_link_target(target.as_deref(), target_state)
            .map_or(error, LaunchError::LinkTargetMissing)
    });
    if com.is_ok() {
        // SAFETY: see above.
        unsafe { CoUninitialize() };
    }
    result
}

/// The launcher backed by Windows.
pub struct ThreadLauncher {
    events: Sender<AppEvent>,
}

impl ThreadLauncher {
    /// Results are sent to this channel.
    pub fn new(events: Sender<AppEvent>) -> Self {
        Self { events }
    }
}

impl Launcher for ThreadLauncher {
    fn launch(&self, request: LaunchRequest) {
        let events = self.events.clone();
        // Not on the main thread: an administrator prompt would freeze the window.
        thread::spawn(move || {
            let result = open(&request.program);
            // Sending fails only when the app is ending.
            let _ = events.try_send(AppEvent::LaunchFinished { request, result });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_call_gives_its_windows_error_code() {
        for (delivered, code) in [
            (0x8007_0002_u32, 2),
            (0x8007_0003, 3),
            (0x8007_0005, 5),
            (0x8007_04C7, 1223),
        ] {
            assert_eq!(win32_code(HRESULT(delivered.cast_signed())), code);
        }
    }

    #[test]
    fn any_other_result_is_passed_on_unchanged() {
        assert_eq!(win32_code(HRESULT(0)), 0);
        // E_NOINTERFACE, whose lower half must not be taken for a Windows error code.
        assert_eq!(
            win32_code(HRESULT(0x8000_4002_u32.cast_signed())),
            0x8000_4002
        );
    }
}
