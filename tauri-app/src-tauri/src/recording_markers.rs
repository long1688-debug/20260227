use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager};

/// 打点标记数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingMarker {
    pub id: String,
    pub session_id: String,
    pub file_path: String,
    pub timestamp: u64,              // 相对录制开始的秒数
    pub timestamp_formatted: String, // 格式化的时间字符串 (HH:MM:SS)
    pub absolute_time: u64,          // 绝对时间戳 (Unix timestamp)
    pub created_at: String,          // ISO 8601 格式
    pub label: String,               // 标记标签 (e.g., "标记 1")
    pub metadata: Option<HashMap<String, String>>, // 额外元数据
}

/// 录制会话的标记集合
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkerSession {
    pub session_id: String,
    pub file_path: String,
    pub markers: Vec<RecordingMarker>,
    pub created_at: String,
    pub updated_at: String,
}

/// 打点标记管理器
pub struct MarkerManager {
    /// 当前活跃会话的标记列表
    current_markers: Arc<Mutex<Vec<RecordingMarker>>>,

    /// 当前录制会话ID
    current_session_id: Arc<Mutex<Option<String>>>,

    /// 录制开始时间
    recording_start_time: Arc<Mutex<Option<u64>>>,

    /// 录制文件路径
    recording_file_path: Arc<Mutex<Option<String>>>,

    /// 所有录制会话的标记历史
    marker_history: Arc<Mutex<Vec<MarkerSession>>>,

    /// 标记计数器（用于生成标签）
    marker_counter: Arc<Mutex<u32>>,
}

impl MarkerManager {
    pub fn new() -> Self {
        Self {
            current_markers: Arc::new(Mutex::new(Vec::new())),
            current_session_id: Arc::new(Mutex::new(None)),
            recording_start_time: Arc::new(Mutex::new(None)),
            recording_file_path: Arc::new(Mutex::new(None)),
            marker_history: Arc::new(Mutex::new(Vec::new())),
            marker_counter: Arc::new(Mutex::new(0)),
        }
    }

    /// 开始新的录制会话
    pub fn start_recording_session(&self, session_id: &str, file_path: &str) {
        let mut session_id_guard = self.current_session_id.lock().unwrap();
        let mut start_time_guard = self.recording_start_time.lock().unwrap();
        let mut file_path_guard = self.recording_file_path.lock().unwrap();
        let mut markers_guard = self.current_markers.lock().unwrap();
        let mut counter_guard = self.marker_counter.lock().unwrap();

        *session_id_guard = Some(session_id.to_string());
        *start_time_guard = Some(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
        );
        *file_path_guard = Some(file_path.to_string());
        markers_guard.clear();
        *counter_guard = 0;

        println!("[打点标记] 开始新的录制会话: session_id={}, file_path={}", session_id, file_path);
    }

    /// 添加打点标记
    pub fn add_marker(&self) -> Result<RecordingMarker, String> {
        let session_id_guard = self.current_session_id.lock().unwrap();
        let start_time_guard = self.recording_start_time.lock().unwrap();
        let file_path_guard = self.recording_file_path.lock().unwrap();
        let mut markers_guard = self.current_markers.lock().unwrap();
        let mut counter_guard = self.marker_counter.lock().unwrap();

        // 检查是否在录制中
        if session_id_guard.is_none() {
            return Err("请先点击视频录制，再操作打点标记".to_string());
        }

        let session_id = session_id_guard.as_ref().unwrap().clone();
        let file_path = file_path_guard.as_ref().unwrap().clone();
        let start_time = start_time_guard.as_ref().unwrap();

        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        let elapsed_seconds = ((now - start_time) / 1000) as u64;
        let timestamp_formatted = format_timestamp(elapsed_seconds);

        *counter_guard += 1;
        let counter = *counter_guard;

        let marker = RecordingMarker {
            id: format!("marker_{}", now),
            session_id: session_id.clone(),
            file_path: file_path.clone(),
            timestamp: elapsed_seconds,
            timestamp_formatted: timestamp_formatted.clone(),
            absolute_time: now,
            created_at: chrono::Local::now().to_rfc3339(),
            label: format!("标记 {}", counter),
            metadata: None,
        };

        markers_guard.push(marker.clone());

        println!("[打点标记] 添加标记: {} at {}", marker.label, timestamp_formatted);

        Ok(marker)
    }

    /// 结束当前录制会话，保存标记
    pub fn end_recording_session(&self) -> Result<(), String> {
        let session_id_guard = self.current_session_id.lock().unwrap();
        let file_path_guard = self.recording_file_path.lock().unwrap();
        let markers_guard = self.current_markers.lock().unwrap();
        let mut history_guard = self.marker_history.lock().unwrap();

        if let (Some(session_id), Some(file_path)) = (session_id_guard.as_ref(), file_path_guard.as_ref()) {
            if !markers_guard.is_empty() {
                let session = MarkerSession {
                    session_id: session_id.clone(),
                    file_path: file_path.clone(),
                    markers: markers_guard.clone(),
                    created_at: chrono::Local::now().to_rfc3339(),
                    updated_at: chrono::Local::now().to_rfc3339(),
                };

                history_guard.push(session.clone());

                println!("[打点标记] 录制会话结束，保存 {} 个标记", session.markers.len());

                // 持久化到文件
                self.save_markers_to_disk()?;
            }
        }

        // 清空当前会话状态
        drop(session_id_guard);
        drop(file_path_guard);
        drop(markers_guard);

        *self.current_session_id.lock().unwrap() = None;
        *self.recording_start_time.lock().unwrap() = None;
        *self.recording_file_path.lock().unwrap() = None;
        *self.current_markers.lock().unwrap() = Vec::new();
        *self.marker_counter.lock().unwrap() = 0;

        Ok(())
    }

    /// 获取指定文件的标记列表
    pub fn get_markers_for_file(&self, file_path: &str) -> Vec<RecordingMarker> {
        let history_guard = self.marker_history.lock().unwrap();

        for session in history_guard.iter() {
            if session.file_path == file_path {
                return session.markers.clone();
            }
        }

        Vec::new()
    }

    /// 获取所有标记会话
    pub fn get_all_marker_sessions(&self) -> Vec<MarkerSession> {
        self.marker_history.lock().unwrap().clone()
    }

    /// 删除指定标记
    pub fn remove_marker(&self, marker_id: &str) -> Result<(), String> {
        let mut markers_guard = self.current_markers.lock().unwrap();

        if let Some(index) = markers_guard.iter().position(|m| m.id == marker_id) {
            markers_guard.remove(index);
            println!("[打点标记] 删除标记: {}", marker_id);
            Ok(())
        } else {
            // 也在历史中查找并删除
            let mut history_guard = self.marker_history.lock().unwrap();
            for session in history_guard.iter_mut() {
                if let Some(index) = session.markers.iter().position(|m| m.id == marker_id) {
                    session.markers.remove(index);
                    session.updated_at = chrono::Local::now().to_rfc3339();
                    println!("[打点标记] 从历史中删除标记: {}", marker_id);
                    return Ok(());
                }
            }
            Err(format!("标记不存在: {}", marker_id))
        }
    }

    /// 清空所有标记历史
    pub fn clear_all_markers(&self) -> Result<(), String> {
        *self.marker_history.lock().unwrap() = Vec::new();
        *self.current_markers.lock().unwrap() = Vec::new();
        *self.current_session_id.lock().unwrap() = None;
        *self.recording_start_time.lock().unwrap() = None;
        *self.recording_file_path.lock().unwrap() = None;
        *self.marker_counter.lock().unwrap() = 0;

        // 删除持久化文件
        self.delete_markers_file()?;

        println!("[打点标记] 已清空所有标记");
        Ok(())
    }

    /// 保存标记到磁盘
    fn save_markers_to_disk(&self) -> Result<(), String> {
        let history_guard = self.marker_history.lock().unwrap();

        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let markers_dir = format!("{}\\training-teaching-system\\markers", app_data_dir);
        std::fs::create_dir_all(&markers_dir)
            .map_err(|e| format!("创建标记目录失败: {}", e))?;

        let markers_file = format!("{}\\recording-markers.json", markers_dir);
        let json = serde_json::to_string_pretty(&*history_guard)
            .map_err(|e| format!("序列化标记失败: {}", e))?;

        std::fs::write(&markers_file, json)
            .map_err(|e| format!("写入标记文件失败: {}", e))?;

        println!("[打点标记] 标记已保存到磁盘: {}", markers_file);
        Ok(())
    }

    /// 从磁盘加载标记
    pub fn load_markers_from_disk(&self) -> Result<(), String> {
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let markers_file = format!("{}\\training-teaching-system\\markers\\recording-markers.json", app_data_dir);

        if std::path::Path::new(&markers_file).exists() {
            let content = std::fs::read_to_string(&markers_file)
                .map_err(|e| format!("读取标记文件失败: {}", e))?;

            let sessions: Vec<MarkerSession> = serde_json::from_str(&content)
                .map_err(|e| format!("解析标记文件失败: {}", e))?;

            let session_count = sessions.len();
            *self.marker_history.lock().unwrap() = sessions;

            println!("[打点标记] 从磁盘加载了 {} 个标记会话", session_count);
        }

        Ok(())
    }

    /// 删除标记文件
    fn delete_markers_file(&self) -> Result<(), String> {
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let markers_file = format!("{}\\training-teaching-system\\markers\\recording-markers.json", app_data_dir);

        if std::path::Path::new(&markers_file).exists() {
            std::fs::remove_file(&markers_file)
                .map_err(|e| format!("删除标记文件失败: {}", e))?;
        }

        Ok(())
    }
}

/// 格式化时间戳（秒 -> HH:MM:SS）
fn format_timestamp(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

// ==================== Tauri 命令 ====================

/// 开始录制会话
#[tauri::command]
pub fn start_marker_session(
    app_handle: AppHandle,
    session_id: String,
    file_path: String,
) -> Result<(), String> {
    if session_id.is_empty() {
        return Err("会话ID不能为空".to_string());
    }

    let state = app_handle.state::<MarkerManager>();
    state.start_recording_session(&session_id, &file_path);

    println!("[打点标记] 录制会话已启动: session_id={}, file_path={}", session_id, file_path);
    Ok(())
}

/// 添加打点标记
#[tauri::command]
pub fn add_recording_marker(
    app_handle: AppHandle,
) -> Result<RecordingMarker, String> {
    let state = app_handle.state::<MarkerManager>();

    // 检查当前会话状态
    {
        let session_id = state.current_session_id.lock().unwrap();
        println!("[打点标记] add_recording_marker 调用, current_session_id: {:?}", session_id);
    }

    let marker = state.add_marker()?;

    // 通知前端标记已添加
    let _ = app_handle.emit("marker-added", &marker);

    println!("[打点标记] 标记已成功添加: {}", marker.label);
    Ok(marker)
}

/// 结束录制会话
#[tauri::command]
pub fn end_marker_session(
    app_handle: AppHandle,
) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.end_recording_session()
}

/// 获取指定文件的标记
#[tauri::command]
pub fn get_markers_for_file(
    app_handle: AppHandle,
    file_path: String,
) -> Result<Vec<RecordingMarker>, String> {
    let state = app_handle.state::<MarkerManager>();
    Ok(state.get_markers_for_file(&file_path))
}

/// 获取所有标记会话
#[tauri::command]
pub fn get_all_marker_sessions(
    app_handle: AppHandle,
) -> Result<Vec<MarkerSession>, String> {
    let state = app_handle.state::<MarkerManager>();
    Ok(state.get_all_marker_sessions())
}

/// 删除标记
#[tauri::command]
pub fn remove_recording_marker(
    app_handle: AppHandle,
    marker_id: String,
) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.remove_marker(&marker_id)
}

/// 清空所有标记
#[tauri::command]
pub fn clear_all_markers(
    app_handle: AppHandle,
) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.clear_all_markers()
}

/// 加载标记（从磁盘）
#[tauri::command]
pub fn load_markers(
    app_handle: AppHandle,
) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.load_markers_from_disk()
}
