//! Checkpoint desktop shell.

mod args;
mod art;
mod autostart;
mod commands;
mod extras;
mod focus;
mod manifest_update;
mod storage;
mod autocheck;
mod batch;
mod saves;
mod scheduler;
mod second_place;
mod sessions;
mod overlay;
mod pause;
mod play;
mod power;
mod quit;
mod state;
mod uninstall;
mod updates;

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

use state::AppState;

pub(crate) fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit("main-shown", ());
    }
}

/// The window is still hidden: Windows started Checkpoint in the tray.
#[tauri::command]
fn started_hidden(app: tauri::AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| !w.is_visible().unwrap_or(true))
}

/// Checkpoint was started again while this one runs: this one answers for it.
fn started_again(app: &tauri::AppHandle, args: &[String]) {
    if args::asks_to_quit(args) {
        return quit::quit(app);
    }
    if args::starts_in_tray(args) {
        return;
    }
    show_main(app);
    if let Some(file) = args::archive_arg(args) {
        let _ = app.emit_to("main", "open-archive", file);
    }
}

/// The app's files are built in here, once for both windows it can show.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        pause::release();
        previous_hook(info);
    }));
    let own_args = args::own();
    if uninstall::handled(&own_args, context) {
        return;
    }
    tauri::Builder::default()
        // First, so a second copy ends before it touches anything.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| started_again(app, &args)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(updates::Pending::default())
        .setup(move |app| {
            if args::asks_to_quit(&own_args) {
                std::process::exit(0); // Nothing was running.
            }
            let data_dir = app.path().app_data_dir()?;
            extras::init_pictures(app.path().picture_dir().ok());
            let state = Arc::new(AppState::new(data_dir));
            app.manage(state.clone());

            // Tray icon: always present, so scheduled backups stay visible.
            let open = MenuItem::with_id(app, "open", "Open Checkpoint", true, None::<&str>)?;
            let overlay_item = MenuItem::with_id(app, "overlay", "Show overlay", true, None::<&str>)?;
            let backup = MenuItem::with_id(app, "backup", "Back up changed games", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &overlay_item, &backup, &quit])?;
            let tray_state = state.clone();
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("window icon"))
                .tooltip("Checkpoint")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "overlay" => overlay::show(app),
                    "backup" => {
                        let (a, st) = (app.clone(), tray_state.clone());
                        tauri::async_runtime::spawn_blocking(move || {
                            st.backup_changed(&a, checkpoint_core::vault::BackupKind::Manual);
                            let _ = tauri::Emitter::emit(&a, "library-updated", ());
                        });
                    }
                    "quit" => quit::quit(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            updates::start(app.handle().clone(), state.clone());
            storage::carry_over(app.handle().clone(), state.clone());
            sessions::start(app.handle().clone(), state.clone());
            pause::start(state.clone());
            second_place::start(app.handle().clone(), state.clone());
            overlay::start(app.handle().clone(), &state.settings());
            scheduler::start(app.handle().clone(), state);
            if !args::starts_in_tray(&own_args) {
                show_main(app.handle());
            }
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("art", |ctx, request, responder| {
            let state = ctx.app_handle().state::<Arc<AppState>>().inner().clone();
            art::handle(state, request, responder);
        })
        .on_window_event(|window, event| {
            if window.label() == overlay::LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    overlay::hide(window.app_handle(), true);
                }
                return;
            }
            if let WindowEvent::Focused(true) = event {
                let state = window.state::<Arc<AppState>>().inner().clone();
                scheduler::on_focus(window.app_handle(), state);
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Arc<AppState>>();
                if state.settings().tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    quit::quit(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::scan,
            commands::backup_game,
            commands::backup_all_changed,
            commands::list_backups,
            commands::set_backup_label,
            commands::set_backup_pinned,
            commands::delete_backup,
            commands::export_backup,
            storage::storage_report,
            storage::free_up_space,
            storage::check_backups,
            storage::move_backups,
            second_place::second_place_status,
            second_place::set_second_place,
            second_place::copy_to_second_place,
            commands::inspect_archive,
            commands::import_archive,
            commands::plan_restore,
            commands::apply_restore,
            commands::undo_restore,
            commands::add_custom_game,
            commands::remove_custom_game,
            commands::use_save_folder,
            commands::reject_save_folder,
            commands::remove_game,
            commands::set_cover,
            commands::reset_cover,
            updates::check_update,
            updates::pending_update,
            updates::install_update,
            updates::open_releases_page,
            uninstall::open_uninstaller,
            batch::default_backup_file,
            batch::inspect_bundle,
            batch::extract_bundle_game,
            batch::restore_bundle_settings,
            commands::list_removed,
            commands::restore_removed,
            commands::search_manifest,
            commands::get_settings,
            commands::save_settings,
            commands::mark_version_seen,
            commands::get_activity,
            commands::open_path,
            commands::app_info,
            commands::update_manifest,
            commands::startup_archive,
            started_hidden,
            autostart::get_autostart,
            autostart::set_autostart,
            saves::list_saves,
            play::play_game,
            play::stop_game,
            focus::focus_game,
            play::program_candidates_of,
            play::chosen_program,
            play::set_program,
            saves::create_save,
            saves::rename_save,
            saves::delete_save,
            saves::switch_save,
            autocheck::resolve_review,
            overlay::overlay_toggle,
            overlay::overlay_hide,
            overlay::overlay_open_main,
            overlay::overlay_screenshot,
            extras::get_playtime,
            extras::set_favorite,
            pause::set_console_mode,
            pause::set_game_pause,
            power::power,
            power::controller_battery,
            extras::list_screenshots,
            extras::screenshots_folder,
            batch::backup_games,
            batch::list_app_backups,
            batch::restore_app_backup,
        ])
        .build(context())
        .expect("error while running Checkpoint")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                pause::release_for_good();
                if let Some(state) = app.try_state::<Arc<AppState>>() {
                    state.end_open_sessions();
                }
            }
        });
}
