use training_teaching_system_tauri::ptz::PtzDeviceManager;

#[tokio::test]
async fn test_ptz_device_manager_new() {
    let manager = PtzDeviceManager::new();
    let devices = manager.list_devices().await;
    assert!(devices.is_empty(), "新创建的设备管理器应该没有设备");
}
