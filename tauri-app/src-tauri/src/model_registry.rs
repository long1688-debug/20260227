use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelMetrics {
    pub map: f32,
    pub precision: f32,
    pub recall: f32,
    pub training_samples: u32,
    pub feedback_version: u32,
}

impl Default for ModelMetrics {
    fn default() -> Self {
        Self {
            map: 0.0,
            precision: 0.0,
            recall: 0.0,
            training_samples: 0,
            feedback_version: 0,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionEntry {
    pub filename: String,
    pub version: u32,
    pub created_at: String,
    pub metrics: ModelMetrics,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelVersion {
    pub current: String,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionInfo {
    pub name: String,
    pub current: String,
    pub versions: Vec<VersionEntry>,
}

pub struct ModelRegistry {
    models_dir: Mutex<String>,
    versions: Mutex<HashMap<String, ModelVersion>>,
}

impl Default for ModelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelRegistry {
    pub fn new() -> Self {
        Self {
            models_dir: Mutex::new(String::new()),
            versions: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_models_dir(&self, dir: &str) {
        *self.models_dir.lock().unwrap_or_else(|e| e.into_inner()) = dir.to_string();
    }

    pub fn get_models_dir(&self) -> String {
        self.models_dir.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn register_new_model(
        &self,
        name: &str,
        filename: &str,
        metrics: ModelMetrics,
    ) -> Result<u32, String> {
        let mut versions = self.versions.lock().map_err(|e| e.to_string())?;
        let entry = versions.entry(name.to_string()).or_insert(ModelVersion {
            current: filename.to_string(),
            versions: Vec::new(),
        });

        let version_num = entry.versions.len() as u32 + 1;
        entry.versions.push(VersionEntry {
            filename: filename.to_string(),
            version: version_num,
            created_at: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            metrics,
            status: "active".to_string(),
        });

        for v in entry.versions.iter_mut() {
            if v.version != version_num {
                v.status = "archived".to_string();
            }
        }

        entry.current = filename.to_string();
        Ok(version_num)
    }

    pub fn rollback(&self, name: &str, to_version: u32) -> Result<String, String> {
        let mut versions = self.versions.lock().map_err(|e| e.to_string())?;
        let entry = versions.get_mut(name).ok_or("模型不存在")?;

        let target = entry
            .versions
            .iter()
            .find(|v| v.version == to_version)
            .ok_or("版本不存在")?;
        let filename = target.filename.clone();

        for v in entry.versions.iter_mut() {
            if v.version == to_version {
                v.status = "active".to_string();
            } else if v.status == "active" {
                v.status = "archived".to_string();
            }
        }

        entry.current = filename.clone();
        Ok(filename)
    }

    pub fn get_active_path(&self, name: &str) -> String {
        let versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.models_dir.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(entry) = versions.get(name) {
            std::path::Path::new(&dir)
                .join(&entry.current)
                .to_string_lossy()
                .to_string()
        } else {
            let default_name = match name {
                "yolox_nano" => "yolox_nano.onnx",
                "rtmpose" => "rtmpose-t.onnx",
                "yolox_s" => "yolox_s.onnx",

                "rvm" => "rvm_mobilenetv3_fp32.onnx",
                "isnet" => "isnet_rmbg.onnx",
                _ => "",
            };
            std::path::Path::new(&dir)
                .join(default_name)
                .to_string_lossy()
                .to_string()
        }
    }

    pub fn list_versions(&self, name: &str) -> Vec<VersionEntry> {
        let versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
        versions
            .get(name)
            .map(|e| e.versions.clone())
            .unwrap_or_default()
    }

    pub fn get_version_info(&self, name: &str) -> VersionInfo {
        let versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = versions.get(name) {
            VersionInfo {
                name: name.to_string(),
                current: entry.current.clone(),
                versions: entry.versions.clone(),
            }
        } else {
            VersionInfo {
                name: name.to_string(),
                current: String::new(),
                versions: Vec::new(),
            }
        }
    }

    pub fn list_all_models(&self) -> Vec<VersionInfo> {
        let versions = self.versions.lock().unwrap_or_else(|e| e.into_inner());
        versions
            .iter()
            .map(|(name, entry)| VersionInfo {
                name: name.clone(),
                current: entry.current.clone(),
                versions: entry.versions.clone(),
            })
            .collect()
    }
}

#[tauri::command]
pub async fn set_models_dir(
    registry: tauri::State<'_, ModelRegistry>,
    dir: String,
) -> Result<(), String> {
    registry.set_models_dir(&dir);
    Ok(())
}

#[tauri::command]
pub async fn register_model_version(
    registry: tauri::State<'_, ModelRegistry>,
    name: String,
    filename: String,
    metrics: ModelMetrics,
) -> Result<u32, String> {
    registry.register_new_model(&name, &filename, metrics)
}

#[tauri::command]
pub async fn rollback_model(
    registry: tauri::State<'_, ModelRegistry>,
    name: String,
    to_version: u32,
) -> Result<String, String> {
    registry.rollback(&name, to_version)
}

#[tauri::command]
pub async fn get_model_versions(
    registry: tauri::State<'_, ModelRegistry>,
    name: String,
) -> Result<Vec<VersionEntry>, String> {
    Ok(registry.list_versions(&name))
}

#[tauri::command]
pub async fn get_active_model_path(
    registry: tauri::State<'_, ModelRegistry>,
    name: String,
) -> Result<String, String> {
    Ok(registry.get_active_path(&name))
}

#[tauri::command]
pub async fn list_all_model_versions(
    registry: tauri::State<'_, ModelRegistry>,
) -> Result<Vec<VersionInfo>, String> {
    Ok(registry.list_all_models())
}
