mod commands;
mod error;
mod git;
mod model;
mod platform;
mod scanner;
mod store;
#[cfg(test)]
mod testing;

use std::sync::Mutex;

use tauri::Manager;

use commands::{repos, settings, AppState};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let folder = platform::data_dir().ok_or("APPDATA is not set")?;
            app.manage(AppState {
                store: store::Store::open(&folder)?,
                scanning: Mutex::new(()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            repos::list_repos,
            repos::list_roots,
            repos::suggest_roots,
            repos::add_root,
            repos::remove_root,
            repos::scan_roots,
            settings::get_settings,
            settings::set_settings,
            settings::detect_git,
            settings::open_git_download,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Warren");
}
