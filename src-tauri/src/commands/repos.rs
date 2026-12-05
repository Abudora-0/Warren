use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, State};

use super::AppState;
use crate::error::{Result, WarrenError};
use crate::git::runner::Git;
use crate::model::{Repo, ScanSummary};
use crate::{platform, scanner};

#[tauri::command(async)]
pub fn list_repos(state: State<AppState>) -> Result<Vec<Repo>> {
    state.store.repos()
}

#[tauri::command(async)]
pub fn list_roots(state: State<AppState>) -> Result<Vec<String>> {
    state.store.roots()
}

#[tauri::command(async)]
pub fn suggest_roots() -> Vec<String> {
    platform::suggested_roots()
}

#[tauri::command(async)]
pub fn add_root(state: State<AppState>, path: String) -> Result<Vec<String>> {
    let folder = Path::new(&path);
    if !folder.is_dir() {
        return Err(WarrenError::Invalid(format!("{path} is not a folder.")));
    }
    state.store.add_root(&platform::canonical(folder)?)?;
    state.store.roots()
}

#[tauri::command(async)]
pub fn remove_root(state: State<AppState>, path: String) -> Result<Vec<String>> {
    state.store.remove_root(&path)?;
    let roots = state.store.roots()?;
    // Repos still covered by another root stay.
    let repos = state.store.repos()?;
    let orphans: Vec<&str> = repos
        .iter()
        .filter(|repo| {
            !roots
                .iter()
                .any(|root| platform::is_within(&repo.path, root))
        })
        .map(|repo| repo.id.as_str())
        .collect();
    state.store.remove_repos(&orphans)?;
    Ok(roots)
}

#[tauri::command]
pub async fn scan_roots(app: AppHandle) -> Result<ScanSummary> {
    tauri::async_runtime::spawn_blocking(move || scan(&app))
        .await
        .map_err(|error| WarrenError::Invalid(error.to_string()))?
}

fn scan(app: &AppHandle) -> Result<ScanSummary> {
    let state = app.state::<AppState>();
    let _running = state
        .scanning
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let git = Git::open(state.store.settings()?.git_path.as_deref())?;
    let roots = state.store.roots()?;
    let outcome = scanner::scan(&git, &roots, |repo, progress| {
        // A failed write only costs this repo its cache entry; the scan carries on.
        if let Err(error) = state.store.save_repo(&repo) {
            eprintln!("could not cache {}: {error}", repo.path);
        }
        let _ = app.emit("scan:repo", &repo);
        let _ = app.emit("scan:progress", progress);
    });

    // Roots may have been removed while the scan ran.
    let current = state.store.roots()?;
    let cached = state.store.repos()?;
    state
        .store
        .remove_repos(&scanner::stale(&cached, &current, &outcome))?;

    let summary = ScanSummary {
        unreachable: outcome.unreachable,
    };
    let _ = app.emit("scan:done", &summary);
    Ok(summary)
}
