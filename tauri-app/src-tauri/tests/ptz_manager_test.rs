use training_teaching_system_tauri::ptz::PtzDeviceManager;

#[tokio::test]
async fn test_ptz_device_manager_new() {
    let manager = PtzDeviceManager::new();
    let devices = manager.list_devices().await;
    assert!(devices.is_empty(), "新创建的设备管理器应该没有设备");
}

#[tokio::test]
async fn test_register_vendor_defaults() {
    let manager = PtzDeviceManager::new();
    manager.register_vendor_defaults().await;
    let defaults = manager.get_vendor_defaults().await;
    assert!(!defaults.is_empty(), "注册后应有厂商默认配置");
    assert!(defaults.len() >= 4, "应至少包含4个厂商配置");

    let brands: Vec<&str> = defaults.iter().map(|d| d.brand.as_str()).collect();
    assert!(brands.contains(&"Hikvision"), "应包含海康威视");
    assert!(brands.contains(&"Dahua"), "应包含大华");
    assert!(brands.contains(&"Uniview"), "应包含宇视");
}

#[tokio::test]
async fn test_vendor_defaults_have_valid_ports() {
    let manager = PtzDeviceManager::new();
    manager.register_vendor_defaults().await;
    let defaults = manager.get_vendor_defaults().await;
    for d in &defaults {
        assert!(d.default_port > 0, "端口应大于0: {}", d.brand);
        assert!(!d.default_username.is_empty(), "用户名不应为空: {}", d.brand);
        assert!(!d.onvif_path.is_empty(), "ONVIF路径不应为空: {}", d.brand);
    }
}
