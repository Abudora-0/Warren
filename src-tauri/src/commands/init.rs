use std::path::Path;

use tauri::{AppHandle, Emitter};

use super::{blocking, lock, repos, AppState};
use crate::error::{Result, WarrenError};
use crate::git::init;
use crate::git::inspect::inspect;
use crate::model::{InitCheck, InitOptions, InitPlan, InitReport, Repo};
use crate::{platform, scanner};

/// The full path of a folder that is there, or a plain explanation when it is not.
fn existing(path: &str) -> Result<String> {
    platform::canonical(Path::new(path)).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => WarrenError::Invalid(format!("{path} does not exist.")),
        _ => error.into(),
    })
}

#[tauri::command]
pub async fn init_check(app: AppHandle, path: String) -> Result<InitCheck> {
    blocking(app, move |_, state| {
        let path = existing(&path)?;
        let resume = lock(&state.unfinished).contains(&path);
        init::check(&state.git()?, Path::new(&path), resume)
    })
    .await
}

#[tauri::command]
pub async fn preview_init(app: AppHandle, path: String, options: InitOptions) -> Result<InitPlan> {
    blocking(app, move |_, state| {
        init::plan(&state.git()?, Path::new(&path), &options)
    })
    .await
}

#[tauri::command]
pub async fn init_repo(app: AppHandle, path: String, options: InitOptions) -> Result<InitReport> {
    blocking(app, move |app, state| {
        let path = existing(&path)?;
        let _writing = lock(&state.writing);
        let resume = lock(&state.unfinished).contains(&path);
        let mut report = init::run(&state.git()?, Path::new(&path), &options, resume)?;
        if report.removable {
            lock(&state.unfinished).insert(path.clone());
        }
        if report.commit.is_some() {
            lock(&state.unfinished).remove(&path);
            // The repo exists whatever happens next, so this cannot fail the report.
            match adopt(app, state, &path) {
                Ok(repo) => report.repo_id = Some(repo.id),
                Err(error) => eprintln!("could not add {path}: {error}"),
            }
        }
        Ok(report)
    })
    .await
}

/// Undoes a failed attempt. Only a `.git` that Warren made in this session qualifies.
#[tauri::command]
pub async fn remove_git(app: AppHandle, path: String) -> Result<()> {
    blocking(app, move |_, state| {
        let path = existing(&path)?;
        let _writing = lock(&state.writing);
        if !lock(&state.unfinished).contains(&path) {
            return Err(WarrenError::Invalid(
                "Warren did not create that .git folder.".into(),
            ));
        }
        init::remove_git(&state.git()?, Path::new(&path))?;
        lock(&state.unfinished).remove(&path);
        Ok(())
    })
    .await
}

/// Takes in a folder that is already a repo.
#[tauri::command]
pub async fn open_folder(app: AppHandle, path: String) -> Result<Repo> {
    blocking(app, move |app, state| {
        let path = existing(&path)?;
        if !Path::new(&path).join(".git").exists() {
            return Err(WarrenError::Invalid(format!("{path} is not a git repo.")));
        }
        adopt(app, state, &path)
    })
    .await
}

/// Adds one repo to the cache, watching its folder if no scan would come across it.
fn adopt(app: &AppHandle, state: &AppState, path: &str) -> Result<Repo> {
    let roots = state.store.roots()?;
    if !roots.iter().any(|root| scanner::would_find(root, path)) {
        state.store.add_root(path)?;
    }
    let repo = inspect(&state.git()?, path);
    lock(&state.adopted).insert(repo.id.clone());
    state.store.save_repo(&repo)?;
    repos::sync_watcher(state)?;
    let _ = app.emit("repo:updated", &repo);
    Ok(repo)
}
