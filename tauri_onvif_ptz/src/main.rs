
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use tauri::{Manager, State};
use tokio::sync::Mutex;

// 引入自定义模块
mod onvif_service;
mod commands;

use onvif_service::OnvifDevice;
use commands::{move_ptz, get_ptz_status, init_device};

// 全局状态管理，存储ONVIF设备实例
struct AppState {
    device: Arc<Mutex<Option<OnvifDevice>>>,
}

fn main() {
    tauri::Builder::default()
        .manage(AppState {
            device: Arc::new(Mutex::new(None)),
        })
        .invoke_handler(tauri::generate_handler![
            init_device,
            move_ptz,
            get_ptz_status
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
