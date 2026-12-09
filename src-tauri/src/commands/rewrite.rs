use std::path::Path;

use tauri::{AppHandle, State};

use super::accounts::online;
use super::sync::{access_for, begin, reaches_network};
use super::{blocking, changes, lock, repos, AppState};
use crate::error::{Result, WarrenError};
use crate::git::{network, rewrite};
use crate::model::{Backup, MessageCheck, PushRewritten, RewritePlan, RewriteRequest, Rewritten};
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

/// Sends the latest rewrite to its remote. Replacing commits there takes a lease, so it only
/// works if the remote still holds what Warren last saw, and it needs the person's say-so.
#[tauri::command]
pub async fn push_rewritten(app: AppHandle, id: String, request: PushRewritten) -> Result<()> {
    blocking(app, move |app, state| {
        let repo = state
            .store
            .repo(&id)?
            .ok_or_else(|| WarrenError::Invalid("That repo is no longer in Warren.".into()))?;
        let git = state.git()?;
        let folder = Path::new(&repo.path);
        // Nothing may change the branch between working out the push and making it.
        let _writing = lock(&state.writing);
        let lease = rewrite::lease(&git, folder, &request.backup)?;

        if lease.forced {
            if !request.understood {
                return Err(WarrenError::Invalid(
                    "Confirm that you want to replace the commits on the remote.".into(),
                ));
            }
            let default = state.store.settings()?.default_branch;
            if shared_branch(&lease.branch, default.as_str()) && !request.confirmed_main {
                return Err(WarrenError::Invalid(format!(
                    "{} is the branch other people build on. Confirm a second time to replace it.",
                    lease.branch
                )));
            }
        }
        let remote = repo
            .remote
            .iter()
            .chain(&repo.other_remotes)
            .find(|remote| remote.name == lease.remote)
            .ok_or_else(|| {
                WarrenError::Invalid(format!("There is no remote called {}.", lease.remote))
            })?;
        if reaches_network(remote) {
            online(state)?;
        }
        let access = access_for(state, &repo, remote)?;
        let (_busy, cancel) = begin(state, &id)?;

        let result = network::push_rewritten(&git, folder, &lease, &access, &cancel);
        // Even a failed push may have moved a tracking branch.
        if let Err(error) = repos::refresh(app, &repo.path) {
            eprintln!("could not refresh {}: {error}", repo.path);
        }
        result
    })
    .await
}

/// Branches that need a second confirmation before their history is replaced.
fn shared_branch(branch: &str, default: &str) -> bool {
    branch == "main" || branch == "master" || branch == default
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

#[cfg(test)]
mod tests {
    use super::shared_branch;

    #[test]
    fn the_branches_people_build_on_need_a_second_confirmation() {
        assert!(shared_branch("main", "main"));
        assert!(shared_branch("master", "main"));
        assert!(shared_branch("trunk", "trunk"));
        assert!(!shared_branch("feature/x", "main"));
    }
}
