//! The Windows file window, called directly so that a `.lnk` is returned as itself
//! and not as the program it points to (SPEC.md 6.6).

use std::{ffi::OsString, os::windows::ffi::OsStringExt as _, path::PathBuf, thread};

use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FOS_NODEREFERENCELINKS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
        },
    },
    core::w,
};

/// How the file window ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// A program file was chosen.
    Chosen(PathBuf),
    /// The user closed the window without choosing.
    Cancelled,
    /// The window could not be shown, or its answer could not be read (M36).
    Failed,
}

/// Shows the window on this thread.
fn show(owner: isize) -> windows::core::Result<Picked> {
    let filter = [COMDLG_FILTERSPEC {
        pszName: w!("Programs (*.exe;*.lnk)"),
        pszSpec: w!("*.exe;*.lnk"),
    }];
    // SAFETY: COM is initialised on this thread. All arguments outlive their calls.
    // The name returned by GetDisplayName is a zero-ended string that we own: it is
    // copied first and then freed once. A stale owner handle only makes Show fail.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()? | FOS_NODEREFERENCELINKS | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM,
        )?;
        dialog.SetFileTypes(&filter)?;
        dialog.SetTitle(w!("Choose a program"))?;
        match dialog.Show(Some(HWND(owner as *mut _))) {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => {
                return Ok(Picked::Cancelled);
            }
            Err(error) => return Err(error),
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        // Keep the units as they are: a path need not be valid Unicode.
        let path = PathBuf::from(OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        Ok(Picked::Chosen(path))
    }
}

/// Shows the file window on its own thread.
///
/// # Arguments
/// * `owner` - the native handle of the main window, which cannot be used meanwhile.
///
/// # Returns
/// A channel that gets how the window ended.
pub fn choose_program(owner: isize) -> async_channel::Receiver<Picked> {
    let (sender, receiver) = async_channel::bounded(1);
    thread::spawn(move || {
        // SAFETY: paired with CoUninitialize below, on the same thread.
        let com =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let choice = show(owner).unwrap_or_else(|error| {
            tracing::error!(code = error.code().0, "the file window failed");
            Picked::Failed
        });
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
        // Sending fails only if the form is gone.
        let _ = sender.try_send(choice);
    });
    receiver
}
