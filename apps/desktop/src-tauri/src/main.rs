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
            app.manage(desk::Desk::new(data, engines));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::connection,
            commands::save_connection,
            commands::check_connection,
            commands::sign_in,
            commands::sign_out,
            commands::cancel,
            commands::document_info,
            commands::projects,
            commands::create_project,
            commands::delete_project,
            commands::project,
            commands::save_info,
            commands::add_sources,
            commands::remove_source,
            commands::save_answers,
            commands::save_outline,
            commands::save_section,
            commands::approve_section,
            commands::start_job,
            commands::running_job,
            commands::export_project,
            commands::open_file,
        ])
        .run(tauri::generate_context!())
        .expect("the window could not be opened");
}
