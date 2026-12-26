//! ThorBro – files, games and saves between your PC and the AYN Thor.
//!
//! Entry point. With command line arguments it runs the CLI (`cli.rs`), otherwise it starts the
//! Tauri window: registers the state (`commands::AppState`), all commands the UI may call
//! (`generate_handler!`) and closes the mirroring windows when the app exits (window destroyed or
//! `RunEvent::Exit`).
//!
//! The UI lives in `ui/` (HTML/CSS/JS); see `docs/ARCHITECTURE.md` for the overall picture.

// On Windows release builds: don't open a console window next to the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Each `mod` line pulls in `src/<name>.rs` (or `src/<name>/mod.rs`) as a module.
mod adb;
mod art;
mod bioscheck;
mod catalog;
mod cleanup;
mod compare;
mod cli;
mod commands;
mod debuginfo;
mod emulators;
mod emuoverview;
mod esde_import;
mod files;
mod library;
mod media;
mod logcat;
mod movelog;
mod props;
mod protection;
mod padmap;
mod pcstream;
mod saves;
mod scan;
mod shots;
mod settings;
mod spacecheck;
mod status;
mod stream;
mod systems;
mod toolsetup;
mod trash;
mod unpack;
mod update;
mod util;
mod lansend;
mod wifi;

use commands::AppState;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        std::process::exit(cli::run(&args));
    }
    files::remove_legacy_drag_cache();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Covers from the PC cache (art.rs): <img src="thorart://localhost/<key>"> (the UI builds the
        // URL with convertFileSrc, which also handles Windows' http://thorart.localhost form).
        .register_uri_scheme_protocol("thorart", |_ctx, request| {
            let (status, mime, body) = art::serve(request.uri().path());
            tauri::http::Response::builder()
                .status(status)
                .header("Content-Type", mime)
                .header("Cache-Control", "max-age=31536000, immutable")
                .body(body)
                .unwrap()
        })
        // Makes `AppState` available to every command as `State<'_, AppState>`.
        .manage(AppState::default())
        // Every function the UI may call with `invoke(...)` must be listed here.
        .invoke_handler(tauri::generate_handler![
            commands::device,
            commands::thor_status,
            commands::places,
            commands::refresh_libs,
            commands::add_library,
            commands::remove_library,
            commands::known_systems,
            commands::create_game_folders,
            commands::common_systems,
            commands::set_folder_system,
            commands::pins,
            commands::add_pin,
            commands::remove_pin,
            commands::pins_found,
            commands::esde_preview,
            commands::esde_import,
            commands::list_dir,
            commands::remember_dir,
            commands::move_paths,
            commands::protection_warnings,
            commands::begin_batch,
            commands::undo_batch,
            commands::trash_paths,
            commands::trash_list,
            commands::trash_restore,
            commands::trash_delete,
            commands::delete_paths,
            commands::make_dir,
            commands::rename,
            commands::delete,
            commands::remote_sizes,
            commands::paths_exist,
            commands::local_sizes,
            commands::classify,
            commands::scan_folder,
            commands::search_files,
            commands::setup_check,
            commands::setup_download,
            commands::lansend_discover,
            commands::lansend_check,
            commands::lansend_send,
            commands::lansend_cancel,
            commands::wifi_saves_compare,
            commands::wifi_saves_pull,
            commands::wifi_saves_push,
            commands::media_defaults,
            commands::media_plan,
            commands::media_start,
            commands::setup_candidates,
            commands::setup_backups,
            commands::setup_backup,
            commands::setup_preview,
            commands::setup_restore,
            commands::bios_check,
            commands::cleanup_scan,
            commands::debug_info,
            commands::log_start,
            commands::log_stop,
            commands::log_read,
            commands::log_save,
            commands::app_logs,
            commands::app_log,
            commands::thumbnails,
            commands::scan_move,
            commands::enqueue,
            commands::cancel_transfer,
            commands::games,
            commands::game_status,
            commands::plan_sync,
            commands::wifi_address,
            commands::compare_plan,
            commands::shots_list,
            commands::shots_displays,
            commands::shots_take,
            commands::device_choose,
            commands::adb_restart,
            commands::wifi_switch,
            commands::wifi_pair,
            commands::wifi_connect,
            commands::wifi_forget,
            commands::check_updates,
            commands::open_release,
            commands::install_update,
            commands::properties,
            commands::folder_totals,
            commands::emulator_overview,
            commands::move_history,
            commands::watch_new_games,
            commands::scan_defaults,
            commands::set_default_scan,
            commands::set_start_in_scan,
            commands::resolve_scan_folder,
            commands::open_guide,
            commands::ps2_cards,
            commands::run_sync,
            commands::scan_game,
            commands::peek,
            commands::save_game,
            commands::remove_game,
            commands::emulator_profiles,
            commands::open_profiles_dir,
            commands::game_catalog,
            commands::fetch_art,
            commands::find_save,
            commands::browse_emulator,
            commands::add_save,
            commands::set_save_folder,
            commands::scan_pc_for,
            commands::open_backups,
            commands::list_backups,
            commands::restore_backup,
            commands::scan_thor_sources,
            commands::prepare_import,
            commands::check_root,
            commands::do_import,
            commands::cleanup_import,
            commands::is_dir,
            commands::log,
            commands::stream_displays,
            commands::stream_start_displays,
            commands::stream_start,
            commands::stream_stop_display,
            commands::stream_stop,
            commands::stream_pad_get,
            commands::stream_pad_set,
            commands::stream_status,
            commands::pc_stream_detect,
            commands::pc_stream_open_link,
            commands::pc_stream_open_web_ui,
            commands::pc_stream_thor_apps,
            commands::pc_stream_login_status,
            commands::pc_stream_save_login,
            commands::pc_stream_forget_login,
            commands::pc_stream_create_login,
            commands::pc_stream_restart_sunshine,
            commands::pc_stream_pairings,
            commands::pc_stream_submit_pin,
            commands::pc_stream_apps,
            commands::pc_stream_scan_library,
            commands::pc_stream_add_games,
            commands::pc_stream_play,
            commands::pc_stream_profile,
            commands::pc_stream_send_profile
        ])
        .on_window_event(|window, event| {
            // Close the scrcpy windows together with ThorBro.
            if let tauri::WindowEvent::Destroyed = event {
                use tauri::Manager;
                window.app_handle().state::<AppState>().streams.stop();
            }
        })
        .build(tauri::generate_context!())
        .expect("ThorBro failed to start")
        .run(|app, event| {
            // Also close the scrcpy windows if the app exits without destroying the window first.
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                app.state::<AppState>().streams.stop();
            }
        });
}
