#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn get_model_path(app_handle: tauri::AppHandle) -> String {
    let path = app_handle
        .path_resolver()
        .resolve_resource("models/qa-model")
        .expect("failed to resolve model resource");
    path.to_string_lossy().to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_app_version, get_model_path])
        .setup(|app| {
            println!("教师问答助手启动成功！");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
