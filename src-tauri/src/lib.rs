mod commands;
mod error;
mod git;
mod github;
mod model;
mod platform;
mod scanner;
mod startup;
mod store;
#[cfg(test)]
mod testing;
mod trailers;
mod tray;
mod watcher;

use tauri::Manager;

use commands::{
    accounts, changes, ci, history, init, publish, repos, rewrite, settings, sync, updates,
    AppState,
};

pub fn run() {
    tauri::Builder::default()
        // Registered first, so a second launch stops before doing any work.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_window(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(tray::on_window_event)
        .setup(|app| {
            let folder = platform::data_dir().ok_or("APPDATA is not set")?;
            let store = store::Store::open(&folder)?;
            let start_with_windows = store.settings()?.start_with_windows;
            let handle = app.handle().clone();
            let watcher = watcher::Watcher::start(move |path| {
                if let Err(error) = repos::refresh(&handle, path) {
                    eprintln!("could not refresh {path}: {error}");
                }
            })?;
            app.manage(AppState::new(store, watcher));
            repos::sync_watcher(&app.state::<AppState>())?;
            startup::launch(app.handle(), start_with_windows);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            repos::list_repos,
            repos::list_roots,
            repos::suggest_roots,
            repos::add_root,
            repos::remove_root,
            repos::scan_roots,
            repos::refresh_repo,
            repos::watch_repo,
            history::get_history,
            history::get_commit,
            history::get_diff,
            changes::get_changes,
            changes::stage,
            changes::unstage,
            changes::commit,
            changes::get_identity,
            changes::set_identity,
            rewrite::preview_rewrite,
            rewrite::rewrite_message,
            rewrite::get_undo,
            rewrite::undo_rewrite,
            rewrite::push_rewritten,
            ci::refresh_ci,
            ci::open_ci_page,
            ci::ci_log,
            ci::ci_rerun,
            ci::notify_ci_failure,
            updates::check_update,
            updates::install_update,
            sync::resolve_accounts,
            accounts::list_ssh_aliases,
            accounts::set_ssh_alias,
            rewrite::check_message,
            init::init_check,
            init::preview_init,
            init::init_repo,
            init::remove_git,
            init::open_folder,
            settings::get_settings,
            settings::set_settings,
            settings::detect_git,
            settings::open_git_download,
            accounts::list_accounts,
            accounts::github_sign_in_start,
            accounts::github_sign_in_cancel,
            accounts::github_open_sign_in_page,
            accounts::github_sign_out,
            sync::fetch_repo,
            sync::pull_repo,
            sync::push_repo,
            sync::cancel_sync,
            sync::fetch_all,
            sync::list_repo_accounts,
            sync::set_repo_account,
            publish::preview_publish,
            publish::list_orgs,
            publish::publish_repo,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Warren");
}
