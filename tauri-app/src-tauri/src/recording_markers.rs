use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager};

/// 打点标记数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingMarker {
    pub id: String,
    pub session_id: String,
    pub file_path: String,
    pub timestamp: u64,                            // 相对录制开始的秒数
    pub timestamp_formatted: String,               // 格式化的时间字符串 (HH:MM:SS)
    pub absolute_time: u64,                        // 绝对时间戳 (Unix timestamp)
    pub created_at: String,                        // ISO 8601 格式
    pub label: String,                             // 标记标签 (e.g., "标记 1")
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

        println!(
            "[打点标记] 开始新的录制会话: session_id={}, file_path={}",
            session_id, file_path
        );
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

        println!(
            "[打点标记] 添加标记: {} at {}",
            marker.label, timestamp_formatted
        );

        Ok(marker)
    }

    /// 结束当前录制会话，保存标记
    pub fn end_recording_session(&self) -> Result<(), String> {
        let session_id_guard = self.current_session_id.lock().unwrap();
        let file_path_guard = self.recording_file_path.lock().unwrap();
        let markers_guard = self.current_markers.lock().unwrap();

        let session_to_save = if let (Some(session_id), Some(file_path)) =
            (session_id_guard.as_ref(), file_path_guard.as_ref())
        {
            if !markers_guard.is_empty() {
                Some(MarkerSession {
                    session_id: session_id.clone(),
                    file_path: file_path.clone(),
                    markers: markers_guard.clone(),
                    created_at: chrono::Local::now().to_rfc3339(),
                    updated_at: chrono::Local::now().to_rfc3339(),
                })
            } else {
                None
            }
        } else {
            None
        };

        // 🎯 关键修复：先释放所有锁，再写磁盘（避免与其他锁定 marker_history 的写路径相互等待）
        drop(session_id_guard);
        drop(file_path_guard);
        drop(markers_guard);

        if let Some(session) = session_to_save {
            {
                let mut history_guard = self.marker_history.lock().unwrap();
                history_guard.push(session.clone());
                println!(
                    "[打点标记] 录制会话结束，保存 {} 个标记",
                    session.markers.len()
                );
            }
            // 🎯 持久化到「与录制文件同一目录」的旁车文件
            // 例如 E:\视频录制\canvas_20260911_113000.mkv
            //   → E:\视频录制\canvas_20260911_113000.markers.json
            // 保存失败不阻断结束流程（标记仍保留在内存历史中）
            if let Err(e) = write_session_sidecar(&session) {
                eprintln!(
                    "[打点标记] 保存标记到录制目录失败: {} (session={})",
                    e, session.session_id
                );
            }
            // 🎯 将章节标记写入视频容器（MKV/MP4 等，FFmpeg ffmetadata 格式）
            // 失败不阻断流程，旁车文件 .markers.json 仍可作为 fallback
            if let Err(e) = embed_chapters_into_video(&session.file_path, &session.markers) {
                eprintln!(
                    "[打点标记] 嵌入章节到视频失败: {} (path={})",
                    e, session.file_path
                );
            }
        }

        // 清空当前会话状态
        *self.current_session_id.lock().unwrap() = None;
        *self.recording_start_time.lock().unwrap() = None;
        *self.recording_file_path.lock().unwrap() = None;
        *self.current_markers.lock().unwrap() = Vec::new();
        *self.marker_counter.lock().unwrap() = 0;

        Ok(())
    }

    /// 获取指定文件的标记列表
    /// 支持传入完整路径、`file://` URL、Tauri asset URL 或仅文件名（会自动拼到录制目录）。
    pub fn get_markers_for_file(&self, file_path: &str) -> Vec<RecordingMarker> {
        // 1) 内存中的历史会话（按规范化路径比较，Windows 下忽略大小写）
        {
            let history_guard = self.marker_history.lock().unwrap();
            for session in history_guard.iter() {
                if same_path(&session.file_path, file_path) {
                    return session.markers.clone();
                }
            }
        }

        // 2) 读取与录制文件同目录的旁车文件（内存里没有时兜底）
        if let Some(sidecar) = sidecar_path_for_video(file_path) {
            if sidecar.exists() {
                if let Ok(content) = std::fs::read_to_string(&sidecar) {
                    if let Ok(session) = serde_json::from_str::<MarkerSession>(&content) {
                        return session.markers;
                    }
                }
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
            // 也在历史中查找并删除，并同步更新录制目录的旁车文件
            let updated_session = {
                let mut history_guard = self.marker_history.lock().unwrap();
                let mut found: Option<MarkerSession> = None;
                for session in history_guard.iter_mut() {
                    if let Some(index) = session.markers.iter().position(|m| m.id == marker_id) {
                        session.markers.remove(index);
                        session.updated_at = chrono::Local::now().to_rfc3339();
                        found = Some(session.clone());
                        break;
                    }
                }
                found
            };

            match updated_session {
                Some(session) => {
                    if let Err(e) = write_session_sidecar(&session) {
                        eprintln!(
                            "[打点标记] 更新标记文件失败: {} (session={})",
                            e, session.session_id
                        );
                    }
                    println!("[打点标记] 从历史中删除标记: {}", marker_id);
                    Ok(())
                }
                None => Err(format!("标记不存在: {}", marker_id)),
            }
        }
    }

    /// 修改指定标记的名称
    ///
    /// - 命中「当前录制会话」：只改内存，会话结束时统一写入旁车文件；
    /// - 命中「历史会话」：改完立即回写 `<视频名>.markers.json`。
    pub fn update_marker_label(&self, marker_id: &str, label: &str) -> Result<(), String> {
        let new_label = label.trim().to_string();
        if new_label.is_empty() {
            return Err("标记名称不能为空".to_string());
        }
        if new_label.chars().count() > 50 {
            return Err("标记名称不能超过 50 个字符".to_string());
        }

        // 1) 当前录制会话（内存）
        {
            let mut markers_guard = self.current_markers.lock().unwrap();
            if let Some(marker) = markers_guard.iter_mut().find(|m| m.id == marker_id) {
                marker.label = new_label.clone();
                println!(
                    "[打点标记] 重命名标记(当前会话): {} -> {}",
                    marker_id, new_label
                );
                return Ok(());
            }
        }

        // 2) 历史会话：改完回写旁车文件
        let updated_session = {
            let mut history_guard = self.marker_history.lock().unwrap();
            let mut found: Option<MarkerSession> = None;
            for session in history_guard.iter_mut() {
                if let Some(index) = session.markers.iter().position(|m| m.id == marker_id) {
                    session.markers[index].label = new_label.clone();
                    session.updated_at = chrono::Local::now().to_rfc3339();
                    found = Some(session.clone());
                    break;
                }
            }
            found
        };

        match updated_session {
            Some(session) => {
                if let Err(e) = write_session_sidecar(&session) {
                    eprintln!(
                        "[打点标记] 重命名标记后写入标记文件失败: {} (session={})",
                        e, session.session_id
                    );
                    return Err(format!("保存标记名称失败: {}", e));
                }
                println!(
                    "[打点标记] 重命名标记(历史会话): {} -> {}",
                    marker_id, new_label
                );
                Ok(())
            }
            None => Err(format!("标记不存在: {}", marker_id)),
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

    /// 从磁盘加载标记
    ///
    /// 🎯 标记与录制文件放在同一目录，文件名为 `<录制文件名>.markers.json`，
    /// 加载时扫描录制目录下所有 `*.markers.json`。同时兼容迁移旧版
    /// `%APPDATA%\training-teaching-system\markers\recording-markers.json`。
    pub fn load_markers_from_disk(&self) -> Result<(), String> {
        let mut sessions: Vec<MarkerSession> = Vec::new();

        // 1) 读取录制目录下的旁车标记文件（递归扫描子目录，兼容按教师分目录存放）
        if let Some(dir) = recordings_dir() {
            let mut files: Vec<PathBuf> = Vec::new();
            collect_marker_files(&dir, 3, &mut files);

            for path in files {
                // 🎯 检查对应的视频文件是否仍存在，若不存在则跳过并清理孤立标记文件
                if !video_exists_for_marker_file(&path) {
                    println!("[打点标记] 跳过孤立标记文件（对应视频已删除）: {:?}", path);
                    let _ = std::fs::remove_file(&path);
                    continue;
                }

                match std::fs::read_to_string(&path) {
                    Ok(content) => match serde_json::from_str::<MarkerSession>(&content) {
                        Ok(session) => sessions.push(session),
                        Err(e) => {
                            eprintln!("[打点标记] 解析标记文件失败 {:?}: {}", path, e)
                        }
                    },
                    Err(e) => eprintln!("[打点标记] 读取标记文件失败 {:?}: {}", path, e),
                }
            }
        }

        // 2) 兼容旧版集中存储：迁移到录制文件同目录（幂等，不重复写盘）
        if let Some(legacy) = legacy_markers_file() {
            if legacy.exists() {
                if let Ok(content) = std::fs::read_to_string(&legacy) {
                    if let Ok(old_sessions) = serde_json::from_str::<Vec<MarkerSession>>(&content) {
                        let mut migrated = 0usize;
                        let total_sessions = old_sessions.len();
                        let mut valid_sessions: Vec<MarkerSession> = Vec::new();
                        for session in old_sessions {
                            // 视频已被删除的会话不再迁移，并清理其孤立旁车文件
                            if !video_path_exists(&session.file_path) {
                                if let Some(p) = sidecar_path_for_video(&session.file_path) {
                                    if p.exists() {
                                        let _ = std::fs::remove_file(&p);
                                        println!(
                                            "[打点标记] 清理孤立标记文件（对应视频已删除）: {:?}",
                                            p
                                        );
                                    }
                                }
                                continue;
                            }

                            // 旁车文件已存在时直接读取（可能含用户重命名后的标签），不再覆盖写盘
                            let sidecar = sidecar_path_for_video(&session.file_path);
                            let mut resolved = session.clone();
                            if let Some(p) = sidecar.as_ref() {
                                if p.exists() {
                                    if let Ok(text) = std::fs::read_to_string(p) {
                                        if let Ok(fresh) =
                                            serde_json::from_str::<MarkerSession>(&text)
                                        {
                                            resolved = fresh;
                                        }
                                    }
                                } else if write_session_sidecar(&session).is_ok() {
                                    migrated += 1;
                                }
                            }

                            valid_sessions.push(resolved.clone());
                            sessions.push(resolved);
                        }
                        if migrated > 0 {
                            println!(
                                "[打点标记] 已从旧版标记文件迁移 {} 个会话到录制目录",
                                migrated
                            );
                        }

                        // 🎯 把已失效会话从旧版文件剔除，避免每次启动重复迁移/重建孤立标记
                        if valid_sessions.len() != total_sessions {
                            let json = serde_json::to_string_pretty(&valid_sessions)
                                .unwrap_or_else(|_| "[]".to_string());
                            if valid_sessions.is_empty() {
                                let _ = std::fs::remove_file(&legacy);
                            } else if std::fs::write(&legacy, json).is_ok() {
                                println!(
                                    "[打点标记] 旧版标记文件已清理失效会话，剩余 {} 个",
                                    valid_sessions.len()
                                );
                            }
                        }
                    }
                }
            }
        }

        // 去重（同一 session_id 只保留一份）
        let mut seen = std::collections::HashSet::new();
        sessions.retain(|s| seen.insert(s.session_id.clone()));
        sessions.sort_by(|a, b| a.created_at.cmp(&b.created_at));

        let session_count = sessions.len();
        *self.marker_history.lock().unwrap() = sessions;

        println!("[打点标记] 从磁盘加载了 {} 个标记会话", session_count);
        Ok(())
    }

    /// 删除标记文件（录制目录下的旁车文件 + 旧版集中文件）
    fn delete_markers_file(&self) -> Result<(), String> {
        if let Some(dir) = recordings_dir() {
            let mut files: Vec<PathBuf> = Vec::new();
            collect_marker_files(&dir, 3, &mut files);
            for path in files {
                let _ = std::fs::remove_file(&path);
            }
        }

        if let Some(legacy) = legacy_markers_file() {
            if legacy.exists() {
                let _ = std::fs::remove_file(&legacy);
            }
        }

        Ok(())
    }
}

// ==================== 路径与文件辅助 ====================

/// 判断是否为打点标记的旁车文件（`*.markers.json`）
fn is_marker_file(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.ends_with(".markers.json"))
        .unwrap_or(false)
}

/// 递归收集目录下的旁车标记文件（限制深度，避免扫描过深或符号链接成环）
fn collect_marker_files(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                collect_marker_files(&path, depth - 1, out);
            }
            continue;
        }
        if is_marker_file(&path) {
            out.push(path);
        }
    }
}

/// 标记文件对应的视频是否仍然存在（先在标记文件同目录查找，再回退到录制目录的子目录）
fn video_exists_for_marker_file(marker_path: &std::path::Path) -> bool {
    let Some(file_name) = marker_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let Some(stem) = file_name.strip_suffix(".markers.json") else {
        return false;
    };
    let Some(dir) = marker_path.parent() else {
        return false;
    };

    const VIDEO_EXTENSIONS: [&str; 7] = ["mp4", "avi", "mkv", "mov", "wmv", "flv", "webm"];

    if VIDEO_EXTENSIONS
        .iter()
        .any(|ext| dir.join(format!("{}.{}", stem, ext)).exists())
    {
        return true;
    }

    // 🎯 视频可能被移动到录制目录下的子目录（如按教师/班级分目录），避免误删标记
    if let Some(root) = recordings_dir() {
        if dir != root && find_video_in_subdirs(&root, stem, 3) {
            return true;
        }
    }

    false
}

/// 在录制目录（含子目录）中查找指定文件名（不含扩展名）的视频
fn find_video_in_subdirs(dir: &std::path::Path, stem: &str, depth: usize) -> bool {
    const VIDEO_EXTENSIONS: [&str; 7] = ["mp4", "avi", "mkv", "mov", "wmv", "flv", "webm"];

    if VIDEO_EXTENSIONS
        .iter()
        .any(|ext| dir.join(format!("{}.{}", stem, ext)).exists())
    {
        return true;
    }
    if depth == 0 {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && find_video_in_subdirs(&path, stem, depth - 1) {
            return true;
        }
    }
    false
}

/// 指定视频路径对应的文件是否仍然存在
fn video_path_exists(video_path: &str) -> bool {
    let norm = normalize_path(video_path);
    if norm.is_empty() {
        return false;
    }
    let p = PathBuf::from(&norm);
    if p.exists() {
        return true;
    }
    // 视频路径可能只有文件名，尝试在录制目录下查找
    if p.is_relative() {
        if let Some(dir) = recordings_dir() {
            return dir.join(&norm).exists();
        }
    }
    false
}

/// 旧版标记文件（集中存储于 AppData），仅用于兼容迁移
fn legacy_markers_file() -> Option<PathBuf> {
    let app_data_dir = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(format!(
        "{}\\training-teaching-system\\markers\\recording-markers.json",
        app_data_dir
    )))
}

/// 读取设置，返回录制目录（与 `video_policy.rs` / `recording_manager.rs` 保持一致）
fn recordings_dir() -> Option<PathBuf> {
    if let Ok(app_data) = std::env::var("APPDATA") {
        let candidates = [
            format!("{}\\com.training.teaching.teacher\\settings.json", app_data),
            format!("{}\\training-teaching-system\\settings.json", app_data),
        ];
        for settings_path in candidates.iter() {
            if let Ok(content) = std::fs::read_to_string(settings_path) {
                if let Ok(settings) = serde_json::from_str::<crate::commands::AppSettings>(&content)
                {
                    if !settings.recording_path.is_empty() {
                        return Some(PathBuf::from(settings.recording_path));
                    }
                }
            }
        }
        // 回退到默认录制目录
        return Some(PathBuf::from(format!(
            "{}\\training-teaching-system\\recordings",
            app_data
        )));
    }
    None
}

/// UTF-8 百分号解码（处理 asset URL 中的中文/空格等）
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// 规范化路径：兼容完整路径 / `file://` URL / Tauri asset URL / URL 编码 / 混合分隔符
fn normalize_path(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return s;
    }

    // 去掉 file:// 前缀（file:///E:/x → /E:/x）
    if let Some(rest) = s.strip_prefix("file://") {
        s = rest.to_string();
    }

    // Tauri asset 协议：http(s)://asset.localhost/<编码后的路径>
    if let Some(idx) = s.find("asset.localhost/") {
        s = s[idx + "asset.localhost/".len()..].to_string();
    }

    // dev 模式资产：http://127.0.0.1:5181/asset/<编码后的路径>
    if let Some(idx) = s.find("/asset/") {
        s = s[idx + "/asset/".len()..].to_string();
    }

    // URL 解码（中文路径、空格等）
    s = percent_decode(&s);

    // 统一分隔符为反斜杠（Windows）
    s = s.replace('/', "\\");

    // file:///E:/x 会产生前导反斜杠，去掉它（保留 UNC 的 \\server\share）
    let bytes = s.as_bytes();
    if bytes.first() == Some(&b'\\')
        && bytes.len() >= 3
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        s = s[1..].to_string();
    }

    s
}

/// 两个路径是否指向同一文件（Windows 下忽略大小写）
fn same_path(a: &str, b: &str) -> bool {
    normalize_path(a).eq_ignore_ascii_case(&normalize_path(b))
}

/// 由录制文件路径推导「同目录」的标记文件路径
///
/// `E:\视频录制\canvas_20260911_113000.mkv`
///   → `E:\视频录制\canvas_20260911_113000.markers.json`
///
/// 若传入的只有文件名（无目录分隔符），会自动拼到设置里的录制目录下。
fn sidecar_path_for_video(video_path: &str) -> Option<PathBuf> {
    let norm = normalize_path(video_path);
    if norm.is_empty() {
        return None;
    }

    let mut p = PathBuf::from(&norm);
    if p.is_relative() {
        let dir = recordings_dir()?;
        p = dir.join(&norm);
    }

    let stem = p.file_stem()?.to_string_lossy().to_string();
    let parent = p.parent()?;
    Some(parent.join(format!("{}.markers.json", stem)))
}

/// 将单个会话的标记写入「与录制文件同目录」的旁车文件
fn write_session_sidecar(session: &MarkerSession) -> Result<(), String> {
    let sidecar = sidecar_path_for_video(&session.file_path)
        .ok_or_else(|| format!("无法推导标记文件路径: {}", session.file_path))?;

    if let Some(parent) = sidecar.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建标记目录失败: {}", e))?;
    }

    let json =
        serde_json::to_string_pretty(session).map_err(|e| format!("序列化标记失败: {}", e))?;

    std::fs::write(&sidecar, json).map_err(|e| format!("写入标记文件失败: {}", e))?;

    println!("[打点标记] 标记已保存到录制目录: {}", sidecar.display());
    Ok(())
}

/// 格式化时间戳（秒 -> HH:MM:SS）
fn format_timestamp(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

/// 把标记列表转换为 FFmpeg ffmetadata CHAPTER 格式
fn build_ffmetadata(markers: &[RecordingMarker]) -> String {
    let mut s = String::from(";FFMETADATA1\n");
    let count = markers.len();
    for (i, marker) in markers.iter().enumerate() {
        let start_ms = marker.timestamp * 1000;
        let end_ms = if i + 1 < count {
            markers[i + 1].timestamp * 1000
        } else {
            // 最后一个 chapter 给一个足够大的值（1 小时），确保播放器能跳转
            start_ms + 3_600_000
        };
        s.push_str(&format!(
            "\n[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n",
            start_ms, end_ms, marker.label
        ));
    }
    s
}

/// 调用 FFmpeg 将 ffmetadata 章节嵌入视频容器（MKV/MP4 等）
/// 原文件会被临时文件覆盖；失败时保留原文件不变。
fn embed_chapters_into_video(video_path: &str, markers: &[RecordingMarker]) -> Result<(), String> {
    if markers.is_empty() {
        return Ok(());
    }

    let video_path_norm = normalize_path(video_path);
    let path = PathBuf::from(&video_path_norm);

    // 仅对已知支持 metadata 的容器执行嵌入
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "mkv" && ext != "mp4" && ext != "webm" && ext != "m4v" {
        println!("[打点标记] 跳过嵌入，不支持的容器格式: {}", ext);
        return Ok(());
    }

    // 确认原文件存在
    if !path.exists() {
        return Err(format!("视频文件不存在: {}", video_path_norm));
    }

    // 生成临时 ffmetadata 文件
    let meta_content = build_ffmetadata(markers);
    let temp_meta = std::env::temp_dir().join(format!("chapters_{}.ffmeta", std::process::id()));
    std::fs::write(&temp_meta, meta_content).map_err(|e| format!("写 ffmetadata 失败: {}", e))?;

    // 临时输出文件（原扩展名）
    let temp_output = path.with_extension("temp");

    // FFmpeg: -map 0 保留所有流，-map_metadata 1 加载章节，-c copy 不重新编码
    let ffmpeg_cmd = format!(
        "ffmpeg -y -i \"{}\" -i \"{}\" -map 0 -map_metadata 1 -c copy \"{}\"",
        video_path_norm,
        temp_meta.display(),
        temp_output.display()
    );

    #[cfg(windows)]
    let status = {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", &ffmpeg_cmd])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.status()
            .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?
    };

    #[cfg(not(windows))]
    let status = Command::new("sh")
        .args(["-c", &ffmpeg_cmd])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?;

    // 清理临时文件
    let _ = std::fs::remove_file(&temp_meta);

    if !status.success() {
        let _ = std::fs::remove_file(&temp_output);
        return Err(format!("FFmpeg 退出码: {:?}", status.code()));
    }

    // 用临时输出替换原文件
    std::fs::rename(&temp_output, &path).map_err(|e| format!("替换原文件失败: {}", e))?;

    println!("[打点标记] 章节已嵌入视频: {}", video_path_norm);
    Ok(())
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

    println!(
        "[打点标记] 录制会话已启动: session_id={}, file_path={}",
        session_id, file_path
    );
    Ok(())
}

/// 添加打点标记
#[tauri::command]
pub fn add_recording_marker(app_handle: AppHandle) -> Result<RecordingMarker, String> {
    let state = app_handle.state::<MarkerManager>();

    // 检查当前会话状态
    {
        let session_id = state.current_session_id.lock().unwrap();
        println!(
            "[打点标记] add_recording_marker 调用, current_session_id: {:?}",
            session_id
        );
    }

    let marker = state.add_marker()?;

    // 通知前端标记已添加
    let _ = app_handle.emit("marker-added", &marker);

    println!("[打点标记] 标记已成功添加: {}", marker.label);
    Ok(marker)
}

/// 结束录制会话
#[tauri::command]
pub fn end_marker_session(app_handle: AppHandle) -> Result<(), String> {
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
pub fn get_all_marker_sessions(app_handle: AppHandle) -> Result<Vec<MarkerSession>, String> {
    let state = app_handle.state::<MarkerManager>();
    Ok(state.get_all_marker_sessions())
}

/// 删除标记
#[tauri::command]
pub fn remove_recording_marker(app_handle: AppHandle, marker_id: String) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.remove_marker(&marker_id)
}

/// 修改标记名称（自定义标记名）
#[tauri::command]
pub fn update_recording_marker_label(
    app_handle: AppHandle,
    marker_id: String,
    label: String,
) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.update_marker_label(&marker_id, &label)
}

/// 清空所有标记
#[tauri::command]
pub fn clear_all_markers(app_handle: AppHandle) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.clear_all_markers()
}

/// 加载标记（从磁盘）
#[tauri::command]
pub fn load_markers(app_handle: AppHandle) -> Result<(), String> {
    let state = app_handle.state::<MarkerManager>();
    state.load_markers_from_disk()
}
