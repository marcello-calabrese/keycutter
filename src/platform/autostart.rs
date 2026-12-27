//! The start-with-Windows entry, through the `auto-launch` crate (R54, R55, R57).

use auto_launch::{AutoLaunch, WindowsEnableMode};

use crate::ports::{Autostart, AutostartError};

const ENTRY: &str = "KeyCutter";

/// The `Run` entry of the current user, pointing at this program.
pub struct RunKey {
    /// `Err` if the program's own path is unknown.
    entry: Result<AutoLaunch, AutostartError>,
}

impl RunKey {
    /// Prepares the entry `"<this program>" --hidden`. Nothing is written yet.
    pub fn new() -> Self {
        let entry = std::env::current_exe()
            .map_err(|error| AutostartError::new(error.to_string()))
            .and_then(|path| {
                let path = path
                    .to_str()
                    .ok_or_else(|| AutostartError::new("the program's path is not Unicode"))?;
                Ok(AutoLaunch::new(
                    ENTRY,
                    path,
                    // The other modes would try to change the whole computer.
                    WindowsEnableMode::CurrentUser,
                    &["--hidden"],
                ))
            });
        Self { entry }
    }

    fn entry(&self) -> Result<&AutoLaunch, AutostartError> {
        self.entry.as_ref().map_err(Clone::clone)
    }
}

impl Default for RunKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Autostart for RunKey {
    fn is_enabled(&self) -> Result<bool, AutostartError> {
        self.entry()?
            .is_enabled()
            .map_err(|error| AutostartError::new(error.to_string()))
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError> {
        let entry = self.entry()?;
        let result = if enabled {
            entry.enable()
        } else {
            entry.disable()
        };
        result.map_err(|error| AutostartError::new(error.to_string()))
    }
}
