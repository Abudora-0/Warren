//! Publishing a local repo to GitHub.

use std::path::Path;

use tauri::AppHandle;

use super::accounts::online;
use super::sync::begin;
use super::{blocking, repos, AppState};
use crate::error::{Result, WarrenError};
use crate::git::network::Credential;
use crate::git::publish;
use crate::github::client::{Http, Urls};
use crate::github::publish as github;
use crate::github::secrets::Vault;
use crate::model::{Account, PublishPlan, PublishReport, PublishRequest, Repo};

/// What publishing would do, from local information only. Nothing is sent anywhere.
#[tauri::command]
pub async fn preview_publish(
    app: AppHandle,
    id: String,
    request: PublishRequest,
) -> Result<PublishPlan> {
    blocking(app, move |_, state| {
        let repo = repo(state, &id)?;
        let check = publish::check(&state.git()?, Path::new(&repo.path))?;
        let urls = Urls::from_env();
        let suggested_name = github::suggest_name(&repo.name);
        let name = if request.name.is_empty() {
            suggested_name.clone()
        } else {
            request.name.clone()
        };
        let name_problem = github::check_name(&name).err().map(|e| e.to_string());

        let login = state
            .store
            .accounts()?
            .into_iter()
            .find(|account| account.id == request.account)
            .map(|account| account.login);
        let owner = request.owner.clone().or(login);
        let mut steps = Vec::new();
        if let (Some(owner), None) = (owner, &name_problem) {
            let call = PublishRequest { name, ..request };
            steps = vec![
                format!(
                    "POST {}  {}",
                    github::endpoint(&urls, call.owner.as_deref()),
                    github::body(&call)
                ),
                format!(
                    "git remote add origin {}",
                    github::expected_url(&urls, &owner, &call.name)
                ),
                format!("git push --set-upstream origin {}", check.branch),
            ];
        }
        Ok(PublishPlan {
            suggested_name,
            branch: check.branch,
            commits: check.commits,
            secrets: check.secrets,
            large: check.large,
            name_problem,
            steps,
        })
    })
    .await
}

/// The organisations an account belongs to.
#[tauri::command]
pub async fn list_orgs(app: AppHandle, account: String) -> Result<Vec<String>> {
    blocking(app, move |_, state| {
        online(state)?;
        let (_, token) = signed_in(state, &account)?;
        github::organizations(&Http::new(), &Urls::from_env(), &token)
    })
    .await
}

/// Creates the repo on GitHub, adds it as `origin` and pushes. Nothing is ever deleted.
#[tauri::command]
pub async fn publish_repo(
    app: AppHandle,
    id: String,
    request: PublishRequest,
) -> Result<PublishReport> {
    blocking(app, move |app, state| {
        online(state)?;
        let repo = repo(state, &id)?;
        let folder = Path::new(&repo.path);
        let git = state.git()?;

        // The screen has checked all this, but the repo may have changed since.
        let check = publish::check(&git, folder)?;
        if !check.large.is_empty() {
            return Err(WarrenError::Invalid(
                "A file in this repo is over GitHub's 100 MB limit, so the push would fail.".into(),
            ));
        }
        github::check_name(&request.name)?;
        let (account, token) = signed_in(state, &request.account)?;
        let credential = Credential {
            host: account.host.clone(),
            login: account.login.clone(),
            token,
        };

        let (_busy, cancel) = begin(state, &id)?;
        let report = github::publish(
            &git,
            (&Http::new(), &Urls::from_env()),
            credential,
            folder,
            &request,
            // Later pushes keep using this sign-in.
            || state.store.set_repo_account(&id, Some(&account.id)),
            &cancel,
        );
        if let Err(error) = repos::refresh(app, &repo.path) {
            eprintln!("could not refresh {}: {error}", repo.path);
        }
        report
    })
    .await
}

fn repo(state: &AppState, id: &str) -> Result<Repo> {
    state
        .store
        .repo(id)?
        .ok_or_else(|| WarrenError::Invalid("That repo is no longer in Warren.".into()))
}

/// The account and its token, or a plain reason there is none.
fn signed_in(state: &AppState, id: &str) -> Result<(Account, String)> {
    let account = state
        .store
        .accounts()?
        .into_iter()
        .find(|account| account.id == id)
        .ok_or_else(|| {
            WarrenError::Invalid("Sign in to GitHub in Settings before publishing.".into())
        })?;
    let token = Vault::new().load(&account.id)?.ok_or_else(|| {
        WarrenError::Auth(format!(
            "Warren no longer has the sign-in for {}. Sign in again in Settings.",
            account.login
        ))
    })?;
    Ok((account, token))
}
