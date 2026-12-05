use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, State};

use super::{blocking, lock, AppState};
use crate::error::{Result, WarrenError};
use crate::git::inspect::{inspect, repo_id};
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
    sync_watcher(&state)?;
    Ok(roots)
}

#[tauri::command]
pub async fn scan_roots(app: AppHandle) -> Result<ScanSummary> {
    blocking(app, scan).await
}

fn scan(app: &AppHandle, state: &AppState) -> Result<ScanSummary> {
    let _running = lock(&state.scanning);
    lock(&state.adopted).clear();

    let git = state.git()?;
    let roots = state.store.roots()?;
    let mut outcome = scanner::scan(&git, &roots, |repo, progress| {
        // A failed write only costs this repo its cache entry; the scan carries on.
        if let Err(error) = state.store.save_repo(&repo) {
            eprintln!("could not cache {}: {error}", repo.path);
        }
        let _ = app.emit("scan:repo", &repo);
        let _ = app.emit("scan:progress", progress);
    });

    outcome.found.extend(lock(&state.adopted).iter().cloned());
    // Roots may have been removed while the scan ran.
    let current = state.store.roots()?;
    let cached = state.store.repos()?;
    state
        .store
        .remove_repos(&scanner::stale(&cached, &current, &outcome))?;
    sync_watcher(state)?;

    let summary = ScanSummary {
        unreachable: outcome.unreachable,
    };
    let _ = app.emit("scan:done", &summary);
    Ok(summary)
}

/// Reads one repo again, now.
#[tauri::command]
pub async fn refresh_repo(app: AppHandle, id: String) -> Result<Option<Repo>> {
    blocking(app, move |app, state| {
        let path = state.repo_path(&id)?;
        refresh(app, &path.to_string_lossy())
    })
    .await
}

/// The repo on screen gets its whole folder watched.
#[tauri::command(async)]
pub fn watch_repo(state: State<AppState>, id: Option<String>) -> Result<()> {
    let path = match id {
        Some(id) => state.store.repo(&id)?.map(|repo| repo.path),
        None => None,
    };
    state.watcher.set_open(path);
    Ok(())
}

/// Re-reads a cached repo and tells the UI. `None` means it no longer exists.
pub fn refresh(app: &AppHandle, path: &str) -> Result<Option<Repo>> {
    let state = app.state::<AppState>();
    let id = repo_id(path);
    if state.store.repo(&id)?.is_none() {
        return Ok(None);
    }
    let folder = Path::new(path);
    if !folder.join(".git").exists() {
        // With the parent gone too, this is more likely a drive that went away.
        if folder.parent().is_some_and(Path::is_dir) {
            state.store.remove_repos(&[&id])?;
            sync_watcher(&state)?;
            let _ = app.emit("repo:removed", &id);
            return Ok(None);
        }
        return state.store.repo(&id);
    }
    let repo = inspect(&state.git()?, path);
    state.store.save_repo(&repo)?;
    let _ = app.emit("repo:updated", &repo);
    Ok(Some(repo))
}

/// Points the watcher at the cached repos, or at none when live updates are off.
pub fn sync_watcher(state: &AppState) -> Result<()> {
    let mut repos = Vec::new();
    if state.store.settings()?.live_watch {
        repos = state.store.repos()?;
    }
    state
        .watcher
        .follow(repos.into_iter().map(|repo| repo.path).collect());
    Ok(())
}
