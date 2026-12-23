//! The desktop app. The user interface is in `../src`; everything that matters happens in the crates.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod connection;
mod desk;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        // Two windows of Fuku would work on the same files.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Tests use a folder of their own.
            let data = match std::env::var_os("FUKU_DATA") {
                Some(folder) => folder.into(),
                None => app.path().app_local_data_dir()?,
            };
            let mut engines = app.path().resource_dir()?.join("engines");
            if cfg!(debug_assertions) {
                engines = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../engines").into();
            }
            app.manage(std::sync::Arc::new(desk::Desk::new(data, engines)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::connection,
            commands::save_connection,
            commands::check_connection,
            commands::sign_in,
            commands::sign_out,
            commands::cancel,
            commands::recent_projects,
            commands::open_project,
            commands::forget_project,
            commands::overview,
            commands::conversation,
            commands::delete_conversation,
            commands::send,
            commands::files,
            commands::read_file,
            commands::attach,
            commands::document,
            commands::restore_document,
            commands::delete_document,
            commands::export_document,
            commands::skills,
            commands::install_skills,
            commands::delete_skill,
            commands::open_file,
        ])
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
