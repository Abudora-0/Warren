//! Looking for a newer Warren and installing it. The download is checked against the key the
//! app was built with, so only a release signed by its owner can be installed.

use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::{accounts::online, sync, AppState};
use crate::error::{Result, WarrenError};
use crate::model::UpdateInfo;

/// `asked` is true when the person pressed the button. Otherwise this is the look at start,
/// which stays quiet and sends nothing when it is switched off or Warren is offline.
#[tauri::command]
pub async fn check_update(app: AppHandle, asked: bool) -> Result<Option<UpdateInfo>> {
    {
        let state = app.state::<AppState>();
        let settings = state.store.settings()?;
        if !asked && (!settings.check_updates || settings.offline || !is_set_up(&app)) {
            return Ok(None);
        }
        online(&state)?;
    }
    Ok(find(&app).await?.map(|update| UpdateInfo {
        version: update.version,
        current: update.current_version,
    }))
}

/// Downloads and installs the newer version. Windows closes Warren while the installer runs,
/// so it waits for anything that is changing a repo.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    online(&app.state::<AppState>())?;
    let update = find(&app)
        .await?
        .ok_or_else(|| WarrenError::Invalid("There is no newer version to install.".into()))?;
    let bytes = update.download(|_, _| {}, || {}).await.map_err(failed)?;
    // Asked after the download, which takes long enough for a push to have been started.
    if sync::busy(&app.state::<AppState>()) {
        return Err(WarrenError::Invalid(
            "Wait for the fetch, pull, push or commit under way to finish, then try again.".into(),
        ));
    }
    update.install(bytes).map_err(failed)?;
    app.restart()
}

/// A build without a signing key cannot trust any download, so it does not look for one.
fn is_set_up(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater["pubkey"].as_str())
        .is_some_and(|key| !key.is_empty())
}

async fn find(app: &AppHandle) -> Result<Option<Update>> {
    if !is_set_up(app) {
        return Err(WarrenError::Invalid(
            "Updates are not set up in this build. Get new versions from the releases page.".into(),
        ));
    }
    app.updater().map_err(failed)?.check().await.map_err(failed)
}

fn failed(error: tauri_plugin_updater::Error) -> WarrenError {
    WarrenError::Network(format!("Could not update just now. {error}"))
}
