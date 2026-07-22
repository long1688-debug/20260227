
use tauri::State;
use crate::onvif_service::OnvifDevice;
use crate::AppState;
use std::sync::Arc;
use tokio::sync::Mutex;

#[tauri::command]
pub async fn init_device(
    state: State<'_, AppState>,
    host: String,
    username: String,
    password: String,
    profile_token: String,
) -> Result<String, String> {
    let device = OnvifDevice::new(&host, &username, &password, &profile_token);
    let mut dev_lock = state.device.lock().await;
    *dev_lock = Some(device);
    Ok("Device initialized".to_string())
}

#[tauri::command]
pub async fn move_ptz(
    state: State<'_, AppState>,
    pan: f64,
    tilt: f64,
    zoom: f64,
    speed: f64,
) -> Result<String, String> {
    let dev_lock = state.device.lock().await;
    if let Some(device) = dev_lock.as_ref() {
        match device.absolute_move(pan, tilt, zoom, speed).await {
            Ok(_) => Ok("Move command sent".to_string()),
            Err(e) => Err(format!("Failed to move: {}", e)),
        }
    } else {
        Err("Device not initialized".to_string())
    }
}

#[tauri::command]
pub async fn get_ptz_status(state: State<'_, AppState>) -> Result<Vec<f64>, String> {
    let dev_lock = state.device.lock().await;
    if let Some(device) = dev_lock.as_ref() {
        match device.get_status().await {
            Ok((p, t, z)) => Ok(vec![p, t, z]),
            Err(e) => Err(format!("Failed to get status: {}", e)),
        }
    } else {
        Err("Device not initialized".to_string())
    }
}
