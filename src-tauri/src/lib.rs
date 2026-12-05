mod commands;
mod error;
mod git;
mod model;
mod platform;
mod scanner;
mod store;
#[cfg(test)]
mod testing;
mod trailers;
mod watcher;

use tauri::Manager;

use commands::{changes, history, init, repos, rewrite, settings, AppState};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let folder = platform::data_dir().ok_or("APPDATA is not set")?;
            let store = store::Store::open(&folder)?;
            let handle = app.handle().clone();
            let watcher = watcher::Watcher::start(move |path| {
                if let Err(error) = repos::refresh(&handle, path) {
                    eprintln!("could not refresh {path}: {error}");
                }
            })?;
            app.manage(AppState::new(store, watcher));
            repos::sync_watcher(&app.state::<AppState>())?;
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
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Warren");
}
