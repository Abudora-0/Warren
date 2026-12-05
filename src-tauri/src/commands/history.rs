use tauri::AppHandle;

use super::blocking;
use crate::error::Result;
use crate::git::{diff, log};
use crate::model::{CommitDetails, Diff, DiffSpec, History};

#[tauri::command]
pub async fn get_history(app: AppHandle, id: String, skip: u32, limit: u32) -> Result<History> {
    blocking(app, move |_, state| {
        log::history(&state.git()?, &state.repo_path(&id)?, skip, limit)
    })
    .await
}

#[tauri::command]
pub async fn get_commit(app: AppHandle, id: String, sha: String) -> Result<CommitDetails> {
    blocking(app, move |_, state| {
        log::details(&state.git()?, &state.repo_path(&id)?, &sha)
    })
    .await
}

#[tauri::command]
pub async fn get_diff(app: AppHandle, id: String, spec: DiffSpec, full: bool) -> Result<Diff> {
    blocking(app, move |_, state| {
        diff::read(&state.git()?, &state.repo_path(&id)?, &spec, full)
    })
    .await
}
