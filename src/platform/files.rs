//! Looks for program files, away from the main thread.

use async_channel::Sender;
use gpui_kit::BackgroundExecutor;

use crate::{
    model::{BindingId, ProgramPath},
    ports::{AppEvent, CheckNumber, ProgramFiles},
};

/// Program files on disk, checked by GPUI's background worker.
pub struct DiskProgramFiles {
    executor: BackgroundExecutor,
    events: Sender<AppEvent>,
}

impl DiskProgramFiles {
    /// Results of [`ProgramFiles::check_all`] are sent to this channel.
    pub fn new(executor: BackgroundExecutor, events: Sender<AppEvent>) -> Self {
        Self { executor, events }
    }
}

impl ProgramFiles for DiskProgramFiles {
    fn is_file(&self, program: &ProgramPath) -> bool {
        program.as_path().is_file()
    }

    fn check_all(&self, number: CheckNumber, programs: Vec<(BindingId, ProgramPath)>) {
        let events = self.events.clone();
        self.executor
            .spawn(async move {
                let found = programs
                    .into_iter()
                    .map(|(id, program)| (id, program.as_path().is_file()))
                    .collect();
                // Sending fails only when the app is ending.
                let _ = events.try_send(AppEvent::ProgramsChecked { number, found });
            })
            .detach();
    }
}
