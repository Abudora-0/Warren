use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use super::accounts::online;
use super::sync::resolved_for;
use super::{blocking, AppState};
use crate::error::{Result, WarrenError};
use crate::github::actions;
use crate::github::checks::{self, Outcome};
use crate::github::client::{Http, Urls};
use crate::github::resolve::{is_alias, without_port};
use crate::github::secrets::Vault;
use crate::model::{CiAnswer, Remote, Repo};
use crate::platform;

/// Looks up CI and the latest release for a repo on GitHub. It only ever reads, and only for a
/// repo whose remote is on the signed-in host and whose account the person chose, so repos
/// without one come back empty and nothing is sent.
#[tauri::command]
pub async fn refresh_ci(app: AppHandle, id: String) -> Result<CiAnswer> {
    blocking(app, move |_, state| check(state, &id)).await
}

fn check(state: &AppState, id: &str) -> Result<CiAnswer> {
    let repo = known(state, id)?;
    if !state.store.settings()?.ci_status {
        return Ok(CiAnswer::default());
    }
    let urls = Urls::from_env();
    let aliases = state.store.ssh_aliases()?;
    let Some(remote) = repo
        .remote
        .as_ref()
        .filter(|remote| speaks_to_api(remote, &urls, &aliases))
    else {
        return Ok(CiAnswer::default());
    };
    let Some(reference) = reference(&repo, remote) else {
        return Ok(CiAnswer::default());
    };
    online(state)?;
    let Some((account, token)) = sign_in_for(state, &repo, remote)? else {
        return Ok(CiAnswer::default());
    };
    let now = now();
    if let Some(until) = state.ci.limited(now) {
        return Ok(limited(until));
    }
    let target = checks::Target {
        owner: &remote.owner,
        repo: &remote.repo,
        reference: &reference.name,
        branch: reference.is_branch.then_some(reference.name.as_str()),
    };
    let outcome = checks::refresh(
        &Http::new(),
        &urls,
        &token,
        &account,
        &state.ci,
        &target,
        now,
    )?;
    Ok(match outcome {
        Outcome::Report(report) => CiAnswer {
            report: Some(*report),
            limited_until: None,
        },
        Outcome::Limited(until) => limited(until),
    })
}

fn known(state: &AppState, id: &str) -> Result<Repo> {
    state
        .store
        .repo(id)?
        .ok_or_else(|| WarrenError::Invalid("That repo is no longer in Warren.".into()))
}

/// The account that speaks for the repo, as its id and token.
fn sign_in_for(state: &AppState, repo: &Repo, remote: &Remote) -> Result<Option<(String, String)>> {
    let Some((account, _)) = resolved_for(state, repo, remote)? else {
        return Ok(None);
    };
    let token = Vault::new().load(&account.id)?.ok_or_else(|| {
        WarrenError::Auth(format!(
            "Warren no longer has the sign-in for {}. Sign in again in Settings.",
            account.login
        ))
    })?;
    Ok(Some((account.id, token)))
}

/// What is needed to act on one check: the repo's address parts and a token.
struct Action {
    urls: Urls,
    owner: String,
    repo: String,
    token: String,
}

fn action(state: &AppState, id: &str, number: &str) -> Result<Action> {
    let none = || WarrenError::Invalid("This check cannot be opened from here.".into());
    if !checks::is_id(number) {
        return Err(none());
    }
    let repo = known(state, id)?;
    let urls = Urls::from_env();
    let aliases = state.store.ssh_aliases()?;
    let remote = repo
        .remote
        .as_ref()
        .filter(|remote| speaks_to_api(remote, &urls, &aliases) && plain(remote))
        .ok_or_else(none)?;
    online(state)?;
    let (_, token) = sign_in_for(state, &repo, remote)?.ok_or_else(none)?;
    Ok(Action {
        owner: remote.owner.clone(),
        repo: remote.repo.clone(),
        urls,
        token,
    })
}

/// The end of a failed job's log.
#[tauri::command]
pub async fn ci_log(app: AppHandle, id: String, job: String) -> Result<String> {
    blocking(app, move |_, state| {
        let on = action(state, &id, &job)?;
        actions::log(&Http::new(), &on.urls, &on.token, &on.owner, &on.repo, &job)
    })
    .await
}

/// Runs a workflow run's failed jobs again.
#[tauri::command]
pub async fn ci_rerun(app: AppHandle, id: String, run: String) -> Result<()> {
    blocking(app, move |_, state| {
        let on = action(state, &id, &run)?;
        actions::rerun(&Http::new(), &on.urls, &on.token, &on.owner, &on.repo, &run)
    })
    .await
}

/// A Windows notification that a repo's checks started failing. The words are made here, so
/// the screen can only say which repo.
#[tauri::command(async)]
pub fn notify_ci_failure(app: AppHandle, state: tauri::State<AppState>, id: String) -> Result<()> {
    if !state.store.settings()?.ci_notifications {
        return Ok(());
    }
    let repo = known(&state, &id)?;
    app.notification()
        .builder()
        .title(format!("Checks failed in {}", repo.name))
        .body("Open Warren to see what broke.")
        .show()
        .map_err(|error| WarrenError::Invalid(format!("Windows would not show it. {error}")))
}

/// Opens the repo's Actions or Releases page on GitHub in the browser. The address is built
/// here from the repo's own remote, so the screen cannot ask for any other.
#[tauri::command(async)]
pub fn open_ci_page(state: tauri::State<AppState>, id: String, page: String) -> Result<()> {
    let repo = state
        .store
        .repo(&id)?
        .ok_or_else(|| WarrenError::Invalid("That repo is no longer in Warren.".into()))?;
    let urls = Urls::from_env();
    let aliases = state.store.ssh_aliases()?;
    let url = repo
        .remote
        .as_ref()
        .filter(|remote| speaks_to_api(remote, &urls, &aliases))
        .and_then(|remote| page_url(remote, &urls, &page))
        .ok_or_else(|| WarrenError::Invalid("This repo has no page on GitHub.".into()))?;
    platform::open_url(&url)?;
    Ok(())
}

fn page_url(remote: &Remote, urls: &Urls, page: &str) -> Option<String> {
    let page = match page {
        "actions" | "releases" => page,
        _ => return None,
    };
    if !plain(remote) {
        return None;
    }
    Some(format!(
        "{}/{}/{}/{page}",
        urls.web, remote.owner, remote.repo
    ))
}

/// Whether the owner and name can be put into an address as they are.
fn plain(remote: &Remote) -> bool {
    let fine = |name: &str| {
        name.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && name.chars().any(|c| c != '.')
    };
    fine(&remote.owner) && fine(&remote.repo)
}

fn limited(until: i64) -> CiAnswer {
    CiAnswer {
        report: None,
        limited_until: Some(until),
    }
}

/// The API only knows the host Warren was set up for. An SSH alias the person mapped to an
/// account stands for that host, over https or ssh alike, since the API needs no git login.
fn speaks_to_api(remote: &Remote, urls: &Urls, aliases: &HashMap<String, String>) -> bool {
    !remote.host.is_empty()
        && !remote.owner.is_empty()
        && !remote.repo.is_empty()
        && (without_port(urls.host()) == remote.host || is_alias(remote, aliases))
}

struct Reference {
    name: String,
    is_branch: bool,
}

/// What to ask GitHub about: the branch as the remote names it, or the commit when HEAD is
/// detached. A branch that was never pushed has nothing on GitHub to ask about.
fn reference(repo: &Repo, remote: &Remote) -> Option<Reference> {
    if repo.detached {
        let name = repo.head_sha.clone()?;
        return Some(Reference {
            name,
            is_branch: false,
        });
    }
    let upstream = repo.upstream.as_deref()?;
    let name = upstream
        .strip_prefix(&format!("{}/", remote.name))
        .or(repo.branch.as_deref())?;
    Some(Reference {
        name: name.to_string(),
        is_branch: true,
    })
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DirtyCounts, RepoStatus};

    fn remote(url: &str, host: &str) -> Remote {
        Remote {
            name: "origin".into(),
            url: url.into(),
            host: host.into(),
            owner: "amy".into(),
            repo: "app".into(),
        }
    }

    fn repo(branch: Option<&str>, upstream: Option<&str>, detached: bool) -> Repo {
        Repo {
            id: "r".into(),
            path: "p".into(),
            name: "app".into(),
            branch: branch.map(Into::into),
            head_sha: Some("abc123".into()),
            detached,
            upstream: upstream.map(Into::into),
            dirty: DirtyCounts::default(),
            ahead: None,
            behind: None,
            remote: None,
            other_remotes: Vec::new(),
            status: RepoStatus::InSync,
            last_commit_at: None,
            scanned_at: 0,
            problem: None,
        }
    }

    fn urls() -> Urls {
        Urls {
            web: "https://github.com".into(),
            api: "https://api.github.com".into(),
        }
    }

    #[test]
    fn only_remotes_on_the_configured_host_or_a_mapped_alias_are_asked_about() {
        let none = HashMap::new();
        let url = "https://github.com/amy/app.git";
        assert!(speaks_to_api(&remote(url, "github.com"), &urls(), &none));
        assert!(!speaks_to_api(&remote(url, "gitlab.com"), &urls(), &none));
        // The API needs no git login, so an ssh remote is fine.
        let ssh = remote("git@github.com:amy/app.git", "github.com");
        assert!(speaks_to_api(&ssh, &urls(), &none));
        assert!(!speaks_to_api(&remote("/some/folder", ""), &urls(), &none));
        let work = remote("git@github-work:acme/app.git", "github-work");
        assert!(!speaks_to_api(&work, &urls(), &none));
        let mapped = HashMap::from([("github-work".to_string(), "github.com/bob".to_string())]);
        assert!(speaks_to_api(&work, &urls(), &mapped));
    }

    #[test]
    fn asks_about_the_branch_the_remote_calls_it() {
        let origin = remote("https://github.com/amy/app.git", "github.com");
        let found = reference(&repo(Some("work"), Some("origin/main"), false), &origin).unwrap();
        assert_eq!((found.name.as_str(), found.is_branch), ("main", true));
        let found = reference(
            &repo(Some("work"), Some("origin/feature/x"), false),
            &origin,
        )
        .unwrap();
        assert_eq!(found.name, "feature/x");
    }

    #[test]
    fn builds_only_the_two_pages_from_the_repos_own_remote() {
        let origin = remote("https://github.com/amy/app.git", "github.com");
        let page = |name| page_url(&origin, &urls(), name);
        assert_eq!(
            page("actions").as_deref(),
            Some("https://github.com/amy/app/actions")
        );
        assert_eq!(
            page("releases").as_deref(),
            Some("https://github.com/amy/app/releases")
        );
        assert_eq!(page("../../evil"), None);
        let mut odd = origin.clone();
        odd.owner = "a/b?c".into();
        assert_eq!(page_url(&odd, &urls(), "actions"), None);
    }

    #[test]
    fn a_detached_head_is_asked_about_by_commit() {
        let origin = remote("https://github.com/amy/app.git", "github.com");
        let found = reference(&repo(None, None, true), &origin).unwrap();
        assert_eq!((found.name.as_str(), found.is_branch), ("abc123", false));
    }

    #[test]
    fn a_branch_that_was_never_pushed_has_nothing_to_ask_about() {
        let origin = remote("https://github.com/amy/app.git", "github.com");
        assert!(reference(&repo(Some("work"), None, false), &origin).is_none());
    }
}
