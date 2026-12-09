use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{sync::Mutex, thread};

use tauri::{AppHandle, Emitter, Manager, State};

use super::{blocking, lock, AppState};
use crate::error::{Result, WarrenError};
use crate::github::auth::{self, Outcome};
use crate::github::client::{Http, Urls};
use crate::github::resolve;
use crate::github::secrets::Vault;
use crate::model::{Account, SignIn};
use crate::platform;

/// The sign-in that is waiting for the person, if any.
pub struct Pending {
    cancel: Arc<AtomicBool>,
    page: String,
}

pub type PendingSignIn = Mutex<Option<Pending>>;

/// Every network feature starts here, so the offline switch cannot be forgotten.
pub fn online(state: &AppState) -> Result<()> {
    if state.store.settings()?.offline {
        return Err(WarrenError::Offline);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn list_accounts(state: State<AppState>) -> Result<Vec<Account>> {
    state.store.accounts()
}

/// Shows the code, opens GitHub, and waits in the background for the person to approve.
/// The result arrives as `github:signed-in` or `github:sign-in-failed`.
#[tauri::command]
pub async fn github_sign_in_start(app: AppHandle) -> Result<SignIn> {
    blocking(app, |app, state| {
        online(state)?;
        let client_id = auth::client_id().ok_or_else(|| {
            WarrenError::Invalid("GitHub sign-in is not set up in this build yet.".into())
        })?;
        let (http, urls) = (Http::new(), Urls::from_env());
        let code = auth::request_code(&http, &urls, &client_id)?;

        let cancel = Arc::new(AtomicBool::new(false));
        let pending = Pending {
            cancel: cancel.clone(),
            page: code.verification_uri.clone(),
        };
        // Starting again replaces a sign-in nobody finished.
        if let Some(older) = lock(&state.sign_in).replace(pending) {
            older.cancel.store(true, Ordering::Relaxed);
        }
        let _ = platform::open_url(&code.verification_uri);

        let sign_in = SignIn {
            user_code: code.user_code.clone(),
            verification_uri: code.verification_uri.clone(),
            expires_at: now() + code.expires_in as i64,
        };
        let handle = app.clone();
        thread::spawn(move || {
            let state = handle.state::<AppState>();
            let outcome = auth::wait_for_approval(
                &http,
                &urls,
                &client_id,
                &code,
                &cancel,
                (&Vault::new(), &state.store),
                thread::sleep,
            );
            {
                let mut pending = lock(&state.sign_in);
                if pending
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(&p.cancel, &cancel))
                {
                    *pending = None;
                }
            }
            match outcome {
                Outcome::SignedIn(account) => {
                    let _ = handle.emit("github:signed-in", account);
                }
                Outcome::Failed(message) => {
                    let _ = handle.emit("github:sign-in-failed", message);
                }
                Outcome::Cancelled => {}
            }
        });
        Ok(sign_in)
    })
    .await
}

#[tauri::command(async)]
pub fn github_sign_in_cancel(state: State<AppState>) {
    cancel_sign_in(&state);
}

pub fn cancel_sign_in(state: &AppState) {
    if let Some(pending) = lock(&state.sign_in).take() {
        pending.cancel.store(true, Ordering::Relaxed);
    }
}

/// Opens the approval page again, only ever the one GitHub gave for this sign-in.
#[tauri::command(async)]
pub fn github_open_sign_in_page(state: State<AppState>) -> Result<()> {
    let page = lock(&state.sign_in)
        .as_ref()
        .map(|pending| pending.page.clone());
    match page {
        Some(page) => Ok(platform::open_url(&page)?),
        None => Err(WarrenError::Invalid("There is no sign-in waiting.".into())),
    }
}

/// Forgets the token on this PC. It stays valid on GitHub until revoked there.
#[tauri::command(async)]
pub fn github_sign_out(state: State<AppState>, id: String) -> Result<Vec<Account>> {
    Vault::new().delete(&id)?;
    state.store.remove_account(&id)?;
    // What it was allowed to see must not outlive it.
    state.ci.clear();
    state.store.accounts()
}

/// SSH aliases mapped to an account id.
#[tauri::command(async)]
pub fn list_ssh_aliases(state: State<AppState>) -> Result<HashMap<String, String>> {
    state.store.ssh_aliases()
}

/// Maps an alias from the person's ssh config, such as `github-work`, to an account, so that
/// repos using it are looked up as that account. `None` removes the mapping.
#[tauri::command(async)]
pub fn set_ssh_alias(
    state: State<AppState>,
    alias: String,
    account: Option<String>,
) -> Result<HashMap<String, String>> {
    let alias = alias.trim().to_lowercase();
    if !resolve::valid_alias(&alias) {
        return Err(WarrenError::Invalid(
            "An alias is a host name from your ssh config: letters, digits, dots, dashes and underscores.".into(),
        ));
    }
    if let Some(account) = &account {
        if !state.store.accounts()?.iter().any(|a| &a.id == account) {
            return Err(WarrenError::Invalid(
                "That account is no longer signed in.".into(),
            ));
        }
    }
    state.store.set_ssh_alias(&alias, account.as_deref())?;
    state.store.ssh_aliases()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs() as i64
}
