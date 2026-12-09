//! Fetch, pull and push for one repo, and fetch for all of them.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use tauri::{AppHandle, State};

use super::accounts::online;
use super::{blocking, lock, repos, AppState};
use crate::error::{Result, WarrenError};
use crate::git::network::{self, Access, Credential};
use crate::git::runner::Git;
use crate::github::secrets::Vault;
use crate::model::{Account, FetchAll, Remote, Repo, SyncFailure};

/// How many repos "Fetch all" talks to at once.
const AT_ONCE: usize = 3;

/// The key "Fetch all" is cancelled by. Repo ids are hashes, so this cannot clash.
const ALL: &str = "*";

/// What is running right now, with the flag that stops each.
pub type Running = Mutex<HashMap<String, Arc<AtomicBool>>>;

/// Marks one thing as running until it is dropped.
pub(super) struct Busy<'a> {
    running: &'a Running,
    key: String,
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        lock(self.running).remove(&self.key);
    }
}

/// `None` when the same thing is already running.
fn try_begin<'a>(state: &'a AppState, key: &str) -> Option<(Busy<'a>, Arc<AtomicBool>)> {
    let mut running = lock(&state.syncing);
    if running.contains_key(key) {
        return None;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    running.insert(key.to_string(), cancel.clone());
    let busy = Busy {
        running: &state.syncing,
        key: key.to_string(),
    };
    Some((busy, cancel))
}

pub(super) fn begin<'a>(state: &'a AppState, key: &str) -> Result<(Busy<'a>, Arc<AtomicBool>)> {
    try_begin(state, key)
        .ok_or_else(|| WarrenError::Invalid("Warren is already talking to this remote.".into()))
}

#[derive(Clone, Copy)]
enum Action {
    Fetch,
    Pull,
    Push,
}

#[tauri::command]
pub async fn fetch_repo(app: AppHandle, id: String) -> Result<()> {
    run(app, id, Action::Fetch).await
}

#[tauri::command]
pub async fn pull_repo(app: AppHandle, id: String) -> Result<()> {
    run(app, id, Action::Pull).await
}

#[tauri::command]
pub async fn push_repo(app: AppHandle, id: String) -> Result<()> {
    run(app, id, Action::Push).await
}

async fn run(app: AppHandle, id: String, action: Action) -> Result<()> {
    blocking(app, move |app, state| {
        let repo = state
            .store
            .repo(&id)?
            .ok_or_else(|| WarrenError::Invalid("That repo is no longer in Warren.".into()))?;
        let remote = remote_of(&repo)?.clone();
        if reaches_network(&remote) {
            online(state)?;
        }
        let access = access_for(state, &repo, &remote)?;
        let git = state.git()?;
        let folder = Path::new(&repo.path);
        let (_busy, cancel) = begin(state, &id)?;

        let result = match action {
            Action::Fetch => network::fetch(&git, folder, &remote.name, &access, &cancel),
            Action::Push => network::push(&git, folder, &remote.name, &access, &cancel),
            // Only a pull changes the files, so only it holds up other changes.
            Action::Pull => {
                let _writing = lock(&state.writing);
                network::pull(&git, folder, &access, &cancel)
            }
        };
        // Even a failed command may have moved a branch.
        if let Err(error) = repos::refresh(app, &repo.path) {
            eprintln!("could not refresh {}: {error}", repo.path);
        }
        result
    })
    .await
}

/// Stops a fetch, pull or push, or "Fetch all" when no id is given.
#[tauri::command(async)]
pub fn cancel_sync(state: State<AppState>, id: Option<String>) {
    let key = id.as_deref().unwrap_or(ALL);
    if let Some(cancel) = lock(&state.syncing).get(key) {
        cancel.store(true, Ordering::Relaxed);
    }
}

/// Fetches every repo that has a remote, a few at a time.
#[tauri::command]
pub async fn fetch_all(app: AppHandle) -> Result<FetchAll> {
    blocking(app, |app, state| {
        online(state)?;
        let (_busy, cancel) = begin(state, ALL)?;
        let git = state.git()?;
        let queue = Mutex::new(
            state
                .store
                .repos()?
                .into_iter()
                .filter(|repo| repo.remote.is_some() && repo.problem.is_none()),
        );
        let summary = Mutex::new(FetchAll::default());

        thread::scope(|scope| {
            for _ in 0..AT_ONCE {
                scope.spawn(|| {
                    while !cancel.load(Ordering::Relaxed) {
                        let Some(repo) = lock(&queue).next() else {
                            break;
                        };
                        let outcome = fetch_one(app, state, &git, &repo, &cancel);
                        record(&mut lock(&summary), &repo.id, &repo.name, outcome);
                    }
                });
            }
        });

        let mut summary = summary.into_inner().unwrap_or_else(|p| p.into_inner());
        summary.stopped = cancel.load(Ordering::Relaxed);
        Ok(summary)
    })
    .await
}

enum Done {
    Fetched,
    /// Someone is already fetching this repo by hand, which does the same work.
    Skipped,
}

fn fetch_one(
    app: &AppHandle,
    state: &AppState,
    git: &Git,
    repo: &Repo,
    cancel: &AtomicBool,
) -> Result<Done> {
    let remote = remote_of(repo)?;
    let access = access_for(state, repo, remote)?;
    let Some((_busy, _)) = try_begin(state, &repo.id) else {
        return Ok(Done::Skipped);
    };
    let result = network::fetch(git, Path::new(&repo.path), &remote.name, &access, cancel);
    if let Err(error) = repos::refresh(app, &repo.path) {
        eprintln!("could not refresh {}: {error}", repo.path);
    }
    result.map(|()| Done::Fetched)
}

fn record(summary: &mut FetchAll, repo_id: &str, name: &str, outcome: Result<Done>) {
    match outcome {
        Ok(Done::Fetched) => summary.fetched += 1,
        Ok(Done::Skipped) => summary.skipped += 1,
        // Cancel is reported once, as `stopped`.
        Err(WarrenError::Cancelled) => {}
        Err(error) => summary.failed.push(SyncFailure {
            repo_id: repo_id.to_string(),
            name: name.to_string(),
            message: error.to_string(),
        }),
    }
}

#[tauri::command(async)]
pub fn list_repo_accounts(state: State<AppState>) -> Result<HashMap<String, String>> {
    state.store.repo_accounts()
}

/// `None` hands the repo back to git's own sign-in.
#[tauri::command(async)]
pub fn set_repo_account(state: State<AppState>, id: String, account: Option<String>) -> Result<()> {
    state.repo_path(&id)?;
    if let Some(account) = &account {
        if !state.store.accounts()?.iter().any(|a| &a.id == account) {
            return Err(WarrenError::Invalid(
                "That account is no longer signed in.".into(),
            ));
        }
    }
    state.store.set_repo_account(&id, account.as_deref())
}

fn remote_of(repo: &Repo) -> Result<&Remote> {
    repo.remote.as_ref().ok_or_else(|| {
        WarrenError::Invalid("This repo has no remote, so there is nowhere to send it.".into())
    })
}

/// A remote that is a folder on disk never leaves this PC.
pub(super) fn reaches_network(remote: &Remote) -> bool {
    !remote.host.is_empty()
}

/// Warren's sign-in is offered only where the person chose it, and only over https.
fn chosen_account<'a>(
    remote: &Remote,
    chosen: Option<&str>,
    accounts: &'a [Account],
) -> Option<&'a Account> {
    if !remote.url.starts_with("https://") {
        return None;
    }
    let chosen = chosen?;
    accounts
        .iter()
        .find(|account| account.id == chosen && without_port(&account.host) == remote.host)
}

/// Remotes are parsed without their port, so an account's host is compared the same way.
pub(super) fn without_port(host: &str) -> &str {
    host.split(':').next().unwrap_or(host)
}

pub(super) fn access_for(state: &AppState, repo: &Repo, remote: &Remote) -> Result<Access> {
    let chosen = state.store.repo_accounts()?.remove(&repo.id);
    let accounts = state.store.accounts()?;
    let Some(account) = chosen_account(remote, chosen.as_deref(), &accounts) else {
        return Ok(Access::default());
    };
    let token = Vault::new().load(&account.id)?.ok_or_else(|| {
        WarrenError::Auth(format!(
            "Warren no longer has the sign-in for {}. Sign in again in Settings.",
            account.login
        ))
    })?;
    Ok(Access {
        credential: Some(Credential {
            host: account.host.clone(),
            login: account.login.clone(),
            token,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(url: &str, host: &str) -> Remote {
        Remote {
            name: "origin".into(),
            url: url.into(),
            host: host.into(),
            owner: "amy".into(),
            repo: "app".into(),
        }
    }

    fn account(login: &str, host: &str) -> Account {
        Account {
            id: format!("{host}/{login}"),
            host: host.into(),
            login: login.into(),
            name: None,
            scopes: vec![],
        }
    }

    #[test]
    fn offers_warrens_sign_in_only_where_it_was_chosen_and_can_work() {
        let accounts = [account("amy", "github.com"), account("zed", "github.com")];
        let https = remote("https://github.com/amy/app.git", "github.com");

        assert_eq!(chosen_account(&https, None, &accounts), None);
        let picked = chosen_account(&https, Some("github.com/zed"), &accounts);
        assert_eq!(picked.map(|a| a.login.as_str()), Some("zed"));
        // Signed out since it was chosen.
        assert_eq!(
            chosen_account(&https, Some("github.com/gone"), &accounts),
            None
        );
        // A token means nothing to ssh, and nothing to another host.
        let ssh = remote("git@github.com:amy/app.git", "github.com");
        assert_eq!(
            chosen_account(&ssh, Some("github.com/amy"), &accounts),
            None
        );
        let other = remote("https://gitlab.com/amy/app.git", "gitlab.com");
        assert_eq!(
            chosen_account(&other, Some("github.com/amy"), &accounts),
            None
        );
        // A sign-in on a custom port still belongs to its host.
        let local = [account("amy", "127.0.0.1:8765")];
        let remote = remote("https://127.0.0.1:8765/amy/app.git", "127.0.0.1");
        assert!(chosen_account(&remote, Some("127.0.0.1:8765/amy"), &local).is_some());
    }

    #[test]
    fn a_folder_on_disk_is_not_the_network() {
        assert!(!reaches_network(&remote(r"D:\backup\app.git", "")));
        assert!(reaches_network(&remote(
            "https://github.com/a/b",
            "github.com"
        )));
    }

    #[test]
    fn fetch_all_counts_each_outcome_once() {
        let mut summary = FetchAll::default();
        record(&mut summary, "1", "a", Ok(Done::Fetched));
        record(&mut summary, "2", "b", Err(WarrenError::Cancelled));
        record(
            &mut summary,
            "3",
            "c",
            Err(WarrenError::Network("down".into())),
        );
        record(&mut summary, "4", "d", Ok(Done::Skipped));

        assert_eq!((summary.fetched, summary.skipped), (1, 1));
        assert_eq!(summary.failed.len(), 1);
        assert_eq!(summary.failed[0].name, "c");
    }
}
