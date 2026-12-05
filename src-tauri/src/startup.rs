//! "Start with Windows": the sign-in entry and the tray icon that goes with it.

use std::env;

use tauri::AppHandle;

use crate::error::{Result, WarrenError};
use crate::{platform, tray};

pub fn apply(app: &AppHandle, enabled: bool) -> Result<()> {
    platform::set_start_with_windows(enabled)?;
    tray::set(app, enabled).map_err(|error| WarrenError::Invalid(error.to_string()))
}

/// Shows the window, unless Windows started Warren to wait in the tray.
pub fn launch(app: &AppHandle, enabled: bool) {
    let mut in_tray = false;
    if enabled {
        // Registered again in case the program has moved since.
        if let Err(error) = platform::set_start_with_windows(true) {
            eprintln!("could not register for sign-in: {error}");
        }
        match tray::set(app, true) {
            Ok(()) => in_tray = true,
            Err(error) => eprintln!("could not add the tray icon: {error}"),
        }
    }
    // Without a tray icon, a hidden window could never be brought back.
    if !(in_tray && env::args().any(|arg| arg == platform::HIDDEN_FLAG)) {
        tray::show_window(app);
    }
}
