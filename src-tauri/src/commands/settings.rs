use tauri::State;

use super::AppState;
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
    state.store.save_settings(&settings)
}

#[tauri::command(async)]
pub fn detect_git(state: State<AppState>) -> Result<GitInfo> {
    Ok(runner::detect(state.store.settings()?.git_path.as_deref()))
}

#[tauri::command(async)]
pub fn open_git_download() -> Result<()> {
    Ok(platform::open_git_download()?)
}
