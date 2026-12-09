use tauri::{AppHandle, State};

use super::{accounts, repos, AppState};
use crate::error::Result;
use crate::git::runner;
use crate::model::{GitInfo, Settings};
use crate::{platform, startup};

#[tauri::command(async)]
pub fn get_settings(state: State<AppState>) -> Result<Settings> {
    state.store.settings()
}

#[tauri::command(async)]
pub fn set_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<()> {
    // Settings are saved on every keystroke, so only act on what changed.
    let before = state.store.settings()?;
    // Before saving, so a refusal from Windows leaves the switch where it was.
    if before.start_with_windows != settings.start_with_windows {
        startup::apply(&app, settings.start_with_windows)?;
    }
    state.store.save_settings(&settings)?;
    if before.live_watch != settings.live_watch {
        repos::sync_watcher(&state)?;
    }
    // Offline means no more requests, including the ones a waiting sign-in would make.
    if settings.offline && !before.offline {
        accounts::cancel_sign_in(&state);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn detect_git(state: State<AppState>) -> Result<GitInfo> {
    Ok(runner::detect(state.store.settings()?.git_path.as_deref()))
}

#[tauri::command(async)]
pub fn open_git_download() -> Result<()> {
    Ok(platform::open_git_download()?)
}
