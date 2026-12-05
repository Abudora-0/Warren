use tauri::{AppHandle, State};

use super::{blocking, changes, AppState};
use crate::error::Result;
use crate::git::rewrite;
use crate::model::{Backup, MessageCheck, RewritePlan, RewriteRequest, Rewritten};
use crate::trailers;

#[tauri::command]
pub async fn preview_rewrite(app: AppHandle, id: String, sha: String) -> Result<RewritePlan> {
    blocking(app, move |_, state| {
        rewrite::plan(&state.git()?, &state.repo_path(&id)?, &sha)
    })
    .await
}

#[tauri::command]
pub async fn rewrite_message(
    app: AppHandle,
    id: String,
    request: RewriteRequest,
) -> Result<Rewritten> {
    changes::write(app, id, move |git, repo| {
        rewrite::rewrite(git, repo, &request)
    })
    .await
}

#[tauri::command]
pub async fn get_undo(app: AppHandle, id: String) -> Result<Option<Backup>> {
    blocking(app, move |_, state| {
        rewrite::undoable(&state.git()?, &state.repo_path(&id)?)
    })
    .await
}

#[tauri::command]
pub async fn undo_rewrite(app: AppHandle, id: String, backup: String) -> Result<()> {
    changes::write(app, id, move |git, repo| rewrite::undo(git, repo, &backup)).await
}

#[tauri::command(async)]
pub fn check_message(state: State<AppState>, message: String) -> Result<MessageCheck> {
    let patterns = state.store.settings()?.trailer_patterns;
    Ok(MessageCheck {
        flagged: trailers::find(&message, &patterns)
            .into_iter()
            .map(|line| line as u32)
            .collect(),
        stripped: trailers::strip(&message, &patterns),
    })
}
