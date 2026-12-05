use tauri::State;

use super::{repos, AppState};
use crate::error::Result;
use crate::git::runner;
use crate::model::{GitInfo, Settings};
use crate::platform;

#[tauri::command(async)]
pub fn get_settings(state: State<AppState>) -> Result<Settings> {
    state.store.settings()
}

#[tauri::command(async)]
pub fn set_settings(state: State<AppState>, settings: Settings) -> Result<()> {
    let watching = state.store.settings()?.live_watch;
    state.store.save_settings(&settings)?;
    // Settings are saved on every keystroke, so only rewatch when that changed.
    if watching != settings.live_watch {
        repos::sync_watcher(&state)?;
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
