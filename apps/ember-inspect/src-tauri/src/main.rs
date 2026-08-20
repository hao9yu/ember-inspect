#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ember_model::Snapshot;

#[tauri::command]
fn get_snapshot() -> Snapshot {
    let raw = ember_collect::collect_all();
    ember_normalize::normalize(&raw)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_snapshot])
        .run(tauri::generate_context!())
        .expect("failed to start Ember Inspect");
}
