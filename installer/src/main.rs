// No console window behind the setup window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod setup;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![setup::setup_info, setup::pick_folder, setup::install, setup::finish])
        .run(tauri::generate_context!())
        .expect("Checkpoint Setup couldn't start");
}
