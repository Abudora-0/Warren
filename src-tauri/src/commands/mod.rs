//! Thin IPC layer. Logic lives in `git`, `scanner`, `store` and `watcher`.

pub mod accounts;
pub mod changes;
pub mod ci;
pub mod history;
pub mod init;
pub mod publish;
pub mod repos;
pub mod rewrite;
pub mod settings;
pub mod sync;
pub mod updates;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use tauri::{AppHandle, Manager};

use crate::error::{Result, WarrenError};
use crate::git::runner::Git;
use crate::store::Store;
use crate::watcher::Watcher;

pub struct AppState {
    pub store: Store,
    pub watcher: Watcher,
    /// Only one scan runs at a time; later requests wait for it.
    scanning: Mutex<()>,
    /// Likewise for commands that change a repo.
    writing: Mutex<()>,
    /// Folders where an init failed partway and left a `.git` behind.
    unfinished: Mutex<HashSet<String>>,
    /// Repos added by hand, which a scan already under way will not have seen.
    adopted: Mutex<HashSet<String>>,
    git: Mutex<Option<(Option<String>, Git)>>,
    /// A GitHub sign-in waiting for the person to approve it.
    sign_in: accounts::PendingSignIn,
    /// Fetches, pulls and pushes under way, by repo id.
    syncing: sync::Running,
    /// What GitHub last said about CI, kept for conditional requests.
    ci: crate::github::checks::Memory,
}

impl AppState {
    pub fn new(store: Store, watcher: Watcher) -> Self {
        Self {
            store,
            watcher,
            scanning: Mutex::new(()),
            writing: Mutex::new(()),
            unfinished: Mutex::default(),
            adopted: Mutex::default(),
            git: Mutex::new(None),
            sign_in: Mutex::new(None),
            syncing: Mutex::default(),
            ci: Default::default(),
        }
    }

    /// The configured git, version checked once and then reused.
    pub fn git(&self) -> Result<Git> {
        let configured = self.store.settings()?.git_path;
        let mut cached = lock(&self.git);
        if let Some((path, git)) = cached.as_ref() {
            if *path == configured {
                return Ok(git.clone());
            }
        }
        let git = Git::open(configured.as_deref())?;
        *cached = Some((configured, git.clone()));
        Ok(git)
    }

    /// Commands take ids, so only repos Warren has found can be touched.
    pub fn repo_path(&self, id: &str) -> Result<PathBuf> {
        match self.store.repo(id)? {
            Some(repo) => Ok(repo.path.into()),
            None => Err(WarrenError::Invalid(
                "That repo is no longer in Warren.".into(),
            )),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // These guard no data that a panic could leave half written.
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Git can be slow, so it never runs on the UI or async threads.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle, &AppState) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || work(&app, &app.state::<AppState>()))
        .await
        .map_err(|error| WarrenError::Invalid(error.to_string()))?
}
