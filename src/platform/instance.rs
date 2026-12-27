//! One copy per sign-in (R58), using a named auto-reset event.

use std::thread;

use async_channel::Sender;
use windows::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
    },
    core::w,
};

use crate::ports::AppEvent;

/// The event a second copy uses to ask for the window. The handle is kept as a
/// number so that it can be moved to another thread, and is never closed: it must
/// live as long as the app.
#[derive(Debug, Clone, Copy)]
pub struct ShowEvent(usize);

/// Whether another copy runs already.
#[derive(Debug)]
pub enum Instance {
    /// This is the only copy. If the check failed, the Windows error instead of the
    /// event; the caller logs it, because logging has not started yet.
    First(Result<ShowEvent, i32>),
    /// Another copy runs. The event is absent if Windows refused access to it.
    Second(Option<ShowEvent>),
}

/// Creates the named event, or finds that another copy already has.
pub fn claim() -> Instance {
    // SAFETY: the name is a constant zero-ended string, and GetLastError is read
    // straight after the call that sets it.
    let created = unsafe {
        CreateEventW(None, false, false, w!("Local\\KeyCutter.ShowWindow"))
            .map(|handle| (handle, GetLastError() == ERROR_ALREADY_EXISTS))
    };
    match created {
        Ok((handle, true)) => Instance::Second(Some(ShowEvent(handle.0 as usize))),
        Ok((handle, false)) => Instance::First(Ok(ShowEvent(handle.0 as usize))),
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Instance::Second(None),
        Err(error) => Instance::First(Err(error.code().0)),
    }
}

impl ShowEvent {
    fn handle(self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }

    /// Asks the first copy to show its window.
    pub fn signal(self) {
        // SAFETY: the handle stays open for the life of the process.
        if let Err(error) = unsafe { SetEvent(self.handle()) } {
            tracing::warn!(
                code = error.code().0,
                "the first copy could not be signalled"
            );
        }
    }

    /// Waits on a thread and sends `ShowWindow` for each signal.
    pub fn forward(self, events: Sender<AppEvent>) {
        thread::spawn(move || {
            // SAFETY: the handle stays open for the life of the process.
            // 0 means signalled; anything else is a failure, which ends the thread.
            while unsafe { WaitForSingleObject(self.handle(), INFINITE) }.0 == 0 {
                if events.try_send(AppEvent::ShowWindow).is_err() {
                    break;
                }
            }
        });
    }
}
