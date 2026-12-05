use std::path::Path;

use tauri::AppHandle;

use super::{blocking, lock, repos, AppState};
use crate::error::Result;
use crate::git::changes;
use crate::git::runner::Git;
use crate::model::{Changes, Identity};

#[tauri::command]
pub async fn get_changes(app: AppHandle, id: String) -> Result<Changes> {
    blocking(app, move |_, state| {
        changes::list(&state.git()?, &state.repo_path(&id)?)
    })
    .await
}

#[tauri::command]
pub async fn stage(app: AppHandle, id: String, paths: Vec<String>) -> Result<()> {
    write(app, id, move |git, repo| changes::stage(git, repo, &paths)).await
}

#[tauri::command]
pub async fn unstage(app: AppHandle, id: String, paths: Vec<String>) -> Result<()> {
    write(app, id, move |git, repo| {
        changes::unstage(git, repo, &paths)
    })
    .await
}

#[tauri::command]
pub async fn commit(
    app: AppHandle,
    id: String,
    subject: String,
    body: String,
    stage_all: bool,
) -> Result<String> {
    write(app, id, move |git, repo| {
        changes::commit(git, repo, &subject, &body, stage_all)
    })
    .await
}

#[tauri::command]
pub async fn get_identity(app: AppHandle, id: String) -> Result<Identity> {
    blocking(app, move |_, state| {
        changes::identity(&state.git()?, &state.repo_path(&id)?)
    })
    .await
}

#[tauri::command]
pub async fn set_identity(
    app: AppHandle,
    id: String,
    name: String,
    email: String,
    global: bool,
) -> Result<()> {
    write(app, id, move |git, repo| {
        changes::set_identity(git, repo, &name, &email, global)
    })
    .await
}

/// Runs one change to a repo at a time, then publishes the repo's new state.
pub(super) async fn write<T: Send + 'static>(
    app: AppHandle,
    id: String,
    work: impl FnOnce(&Git, &Path) -> Result<T> + Send + 'static,
) -> Result<T> {
    blocking(app, move |app, state: &AppState| {
        let path = state.repo_path(&id)?;
        let result = {
            let _writing = lock(&state.writing);
            work(&state.git()?, &path)
        };
        // Even a failed command may have changed something.
        if let Err(error) = repos::refresh(app, &path.to_string_lossy()) {
            eprintln!("could not refresh {}: {error}", path.display());
        }
        result
    })
    .await
}
