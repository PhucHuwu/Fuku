//! The desktop app. The user interface is in `../src`; everything that matters happens in the crates.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod awake;
mod commands;
mod connection;
mod desk;
mod journal;
mod notice;
mod preferences;
mod release;
mod window;

use tauri::Manager;

/// Lets a test control the web view on Windows, which ignores the usual environment variables for that.
fn open_debug_port(config: &mut tauri::Config) {
    let port = std::env::var("FUKU_DEBUG_PORT").ok();
    let Some(port) = port.and_then(|port| port.parse::<u16>().ok()) else {
        return;
    };
    for window in &mut config.app.windows {
        // The first part is what Tauri sets by itself.
        window.additional_browser_args = Some(format!(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
        ));
    }
}

fn main() {
    let mut context = tauri::generate_context!();
    open_debug_port(context.config_mut());
    #[cfg(any(debug_assertions, feature = "webdriver"))]
    release::trust_test(context.config_mut());
    let builder = tauri::Builder::default();
    #[cfg(all(target_os = "macos", feature = "webdriver"))]
    let builder = builder.plugin(tauri_plugin_webdriver::init());
    builder
        // Two windows of Fuku would work on the same files.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            notice::front(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Tests use a folder of their own.
            let data = match std::env::var_os("FUKU_DATA") {
                Some(folder) => folder.into(),
                None => app.path().app_local_data_dir()?,
            };
            journal::begin(&data, &app.package_info().version.to_string());
            let mut engines = app.path().resource_dir()?.join("engines");
            if cfg!(debug_assertions) {
                engines = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../engines").into();
            }
            app.manage(std::sync::Arc::new(desk::Desk::new(data.clone(), engines)));
            app.manage(release::Renewal::default());
            notice::listen(app.handle())?;
            window::open(app, &data)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::connections,
            commands::services,
            commands::connect,
            commands::switch_connection,
            commands::delete_connection,
            commands::models,
            commands::detect,
            commands::claude_state,
            commands::install_claude,
            commands::open_claude,
            commands::sign_in,
            commands::open_page,
            commands::open_own_page,
            commands::cancel,
            commands::recent_projects,
            commands::open_project,
            commands::sample_project,
            commands::forget_project,
            commands::overview,
            commands::conversation,
            commands::delete_conversation,
            commands::rename_conversation,
            commands::pin_conversation,
            commands::archive_conversation,
            commands::search_conversations,
            commands::search_documents,
            commands::search_files,
            commands::instructions,
            commands::save_instructions,
            commands::send,
            commands::decide,
            commands::files,
            commands::read_file,
            commands::view_file,
            commands::api_call,
            commands::open_source,
            commands::attach,
            commands::document,
            commands::preview_document,
            commands::view_document,
            commands::slides,
            commands::draw_slides,
            commands::backdrops,
            commands::restore_document,
            commands::delete_document,
            commands::save_document,
            commands::rename_document,
            commands::duplicate_document,
            commands::readiness,
            commands::draw_diagram,
            commands::save_diagram,
            commands::accept_findings,
            commands::baselines,
            commands::make_baseline,
            commands::change_baseline,
            commands::delete_baseline,
            commands::compare_baseline,
            commands::export_changes,
            commands::export_baseline,
            commands::terms,
            commands::save_terms,
            commands::misused_words,
            commands::places,
            commands::replace_text,
            commands::qualities,
            commands::tracing,
            commands::traced_text,
            commands::confirm_links,
            commands::export_tracing,
            commands::export_document,
            commands::export_review,
            commands::front,
            commands::show_front,
            commands::save_front,
            commands::add_template,
            commands::delete_template,
            commands::holds,
            commands::hand_over,
            commands::export_latex,
            commands::skills,
            commands::extensions,
            commands::add_extension,
            commands::add_files,
            commands::add_from_github,
            commands::add_service,
            commands::add_library,
            commands::references,
            commands::refer,
            commands::delete_references,
            commands::drop_reference,
            commands::switch_extension,
            commands::remove_extension,
            commands::connect_service,
            commands::sign_in_service,
            commands::bring_client,
            commands::let_service_write,
            commands::allow_ability,
            commands::open_extension,
            commands::delete_skill,
            commands::open_file,
            commands::fork_conversation,
            commands::changes_since,
            commands::revert,
            commands::unrevert,
            commands::compact,
            commands::export_conversation,
            commands::keep_answer,
            commands::picture,
            commands::capture,
            commands::paste_picture,
            commands::paste_text,
            commands::comments,
            commands::save_comments,
            commands::change_comments,
            commands::take_corrections,
            commands::returned,
            commands::take_returned,
            commands::questions,
            commands::keep_answers,
            commands::forget_answer,
            commands::conflicts,
            commands::settle_conflicts,
            commands::testable,
            commands::runs,
            commands::run,
            commands::start_run,
            commands::retest,
            commands::impact,
            commands::refresh_run,
            commands::mark_tests,
            commands::change_run,
            commands::delete_run,
            commands::take_evidence,
            commands::report_run,
            commands::export_run,
            commands::export_questions,
            commands::read_replies,
            commands::documents,
            commands::open_points,
            commands::facts,
            commands::set_stage,
            commands::outdated,
            commands::outdated_sources,
            commands::confirm_sources,
            commands::follow_sources,
            commands::trash,
            commands::bring_back,
            commands::delete_for_good,
            commands::empty_trash,
            commands::export_all,
            commands::export_skill,
            commands::preferences,
            commands::save_preferences,
            commands::usage,
            commands::forget_usage,
            commands::save_table,
            commands::about_app,
            commands::newer_version,
            commands::fetch_update,
            commands::install_update,
            commands::notify,
            commands::open_folder,
            commands::set_developer,
            commands::log_lines,
            commands::write_log,
            commands::clear_log,
            commands::export_log,
            commands::open_log,
            commands::renew_latex,
            commands::show_file,
            commands::export_settings,
            commands::import_settings,
        ])
        .run(context)
        .expect("the window could not be opened");
}
