use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use tauri::{AppHandle, Emitter, Manager};

/// 视频元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMetadata {
    pub filename: String,
    pub source: String, // "ffmpeg", "mediarecorder", "canvas" 等
    pub duration_sec: f32,
    pub file_size_bytes: u64,
    pub created_at: String,
    pub context: String, // "preview" 或 "main"
    /// 录制文件的绝对路径。前端要用它 + `convertFileSrc()` 生成可播放的 asset URL，
    /// 否则 `<video src="xxx.mp4">` 会被当成相对 http 路径而 404（表现为黑屏 0:00）。
    /// 字段是后加的，旧 video_index.json 没有，因此 `serde(default)` 并读时补全。
    #[serde(default)]
    pub file_path: String,
}

/// 视频清理策略配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoCleanupPolicy {
    pub max_videos: usize,      // 最大保留视频数量
    pub max_age_days: u32,      // 最大保留天数
    pub max_total_size_mb: u64, // 最大总大小(MB)
    pub auto_cleanup: bool,     // 是否自动清理
}

impl Default for VideoCleanupPolicy {
    fn default() -> Self {
        Self {
            max_videos: 100,
            max_age_days: 30,
            max_total_size_mb: 10240, // 10GB
            auto_cleanup: true,
        }
    }
}

/// 获取录制目录路径（优先使用设置中的路径）
fn get_recordings_dir(_app: &AppHandle) -> Result<std::path::PathBuf, String> {
    // 辅助：从单个路径读取 settings
    let try_load = |path: &std::path::PathBuf| -> Option<std::path::PathBuf> {
        if !path.exists() {
            return None;
        }
        let content = fs::read_to_string(path).ok()?;
        let settings: crate::commands::AppSettings = serde_json::from_str(&content).ok()?;
        if settings.recording_path.is_empty() {
            return None;
        }
        let dir = std::path::PathBuf::from(&settings.recording_path);
        fs::create_dir_all(&dir).ok()?;
        Some(dir)
    };

    // 尝试 Tauri 标准路径 (com.training.teaching.teacher)
    if let Ok(app_data) = std::env::var("APPDATA") {
        let tauri_settings = std::path::PathBuf::from(format!(
            "{}\\com.training.teaching.teacher\\settings.json",
            app_data
        ));
        if let Some(dir) = try_load(&tauri_settings) {
            return Ok(dir);
        }
    }

    // 尝试旧路径（与 recording_manager.rs 保持一致）
    if let Ok(app_data) = std::env::var("APPDATA") {
        let legacy = std::path::PathBuf::from(format!(
            "{}\\training-teaching-system\\settings.json",
            app_data
        ));
        if let Some(dir) = try_load(&legacy) {
            return Ok(dir);
        }
    }

    // 回退到默认路径
    let app_data_dir = std::env::var("APPDATA")
        .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());
    let dir = std::path::PathBuf::from(format!(
        "{}\\training-teaching-system\\recordings",
        app_data_dir
    ));

    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// 获取录制目录路径（优先使用设置中的路径）
#[tauri::command]
pub fn get_video_dir(app: AppHandle) -> Result<String, String> {
    let dir = get_recordings_dir(&app)?;

    dir.to_str()
        .ok_or_else(|| "Invalid path".to_string())
        .map(|s| s.to_string())
}

/// 完成视频录制并注册到策略引擎
#[tauri::command]
pub async fn finalize_video(
    app: AppHandle,
    filename: String,
    source: String,
    duration_sec: f32,
) -> Result<VideoMetadata, String> {
    let dir = get_recordings_dir(&app)?;

    // 支持完整路径或仅文件名
    let file_path = if filename.contains('\\') || filename.contains('/') {
        // 如果是完整路径，直接使用
        std::path::PathBuf::from(&filename)
    } else {
        // 如果是文件名，拼接录制目录
        dir.join(&filename)
    };

    // 等待文件存在（最多等待 20 秒，解决后台写入竞态问题）
    // 🎯 关键修复：等待时间从 10 秒延长到 20 秒，
    // 因为 stop_recording 已改为同步等待 GStreamer 完成，正常情况下文件应该已经存在；
    // 但作为保底，仍保留轮询等待机制以应对极端情况（如 GStreamer 启动失败但进程假死）。
    let mut retries = 0;
    let max_retries = 40;
    while !file_path.exists() && retries < max_retries {
        if retries % 4 == 0 {
            println!("[Video Policy] 等待文件写入: {:?} (重试 {}/{}, 已等待 {:.1} 秒)",
                     file_path, retries + 1, max_retries, (retries as f64 * 0.5));
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        retries += 1;
    }

    if !file_path.exists() {
        // 检查目录是否存在
        if let Some(parent) = file_path.parent() {
            if !parent.exists() {
                return Err(format!("录制目录不存在: {:?}，请检查录制路径设置", parent));
            }
            // 列出目录中的文件（用于调试）
            if let Ok(entries) = fs::read_dir(parent) {
                let files: Vec<_> = entries
                    .filter_map(|e| e.ok())
                    .filter(|e| e.path().extension().map_or(false, |ext| ext == "mkv" || ext == "mp4"))
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect();
                println!("[Video Policy] 目录中的视频文件: {:?}", files);
            }
        }
        // 🎯 增强错误提示：给出可能的原因，帮助用户排查
        return Err(format!(
            "文件不存在: {:?} (已等待 {:.1} 秒)\n可能原因:\n\
             1. GStreamer 管道启动失败（请检查 gst-launch-1.0 是否安装、屏幕捕获源是否可用）\n\
             2. 录制时间太短，未产生有效帧数据\n\
             3. 录制路径权限不足或路径中包含特殊字符\n\
             4. GStreamer 进程被强制终止，文件未正常关闭",
            file_path,
            retries as f64 * 0.5
        ));
    }

    // 获取文件大小
    let file_size = fs::metadata(&file_path)
        .map_err(|e| format!("Failed to get file metadata: {}", e))?
        .len();

    // 提取纯文件名（用于元数据）
    let pure_filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&filename)
        .to_string();

    // 创建元数据
    let metadata = VideoMetadata {
        filename: pure_filename.clone(),
        source: source.clone(),
        duration_sec,
        file_size_bytes: file_size,
        created_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        context: if pure_filename.starts_with("preview_") {
            "preview".to_string()
        } else {
            "main".to_string()
        },
        file_path: file_path.to_string_lossy().to_string(),
    };

    // 保存元数据到索引文件
    save_video_index(&app, &metadata).await?;

    // 触发自动清理
    let state = app.state::<VideoPolicyState>();
    let policy = state.policy.lock().map_err(|e| e.to_string())?.clone();

    if policy.auto_cleanup {
        cleanup_old_videos(&app, &policy).await?;
    }

    // 发送事件通知前端
    let _ = app.emit("video_finalized", &metadata);

    Ok(metadata)
}

/// 保存视频索引
async fn save_video_index(app: &AppHandle, metadata: &VideoMetadata) -> Result<(), String> {
    let dir = get_recordings_dir(app)?;

    let index_path = dir.join("video_index.json");

    // 读取现有索引
    let mut videos: Vec<VideoMetadata> = if index_path.exists() {
        let content =
            fs::read_to_string(&index_path).map_err(|e| format!("Failed to read index: {}", e))?;
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    };

    // 添加新视频
    videos.push(metadata.clone());

    // 保存索引
    let json = serde_json::to_string_pretty(&videos)
        .map_err(|e| format!("Failed to serialize index: {}", e))?;

    fs::write(&index_path, json).map_err(|e| format!("Failed to write index: {}", e))?;

    Ok(())
}

/// 清理旧视频
async fn cleanup_old_videos(
    app: &AppHandle,
    policy: &VideoCleanupPolicy,
) -> Result<Vec<String>, String> {
    let dir = get_recordings_dir(app)?;

    let index_path = dir.join("video_index.json");

    if !index_path.exists() {
        return Ok(Vec::new());
    }

    // 读取索引
    let content =
        fs::read_to_string(&index_path).map_err(|e| format!("Failed to read index: {}", e))?;
    let mut videos: Vec<VideoMetadata> =
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse index: {}", e))?;

    let mut removed_files = Vec::new();
    let now = Local::now();

    // 🎯 删除视频文件时，一并删除同目录的打点标记旁车文件（<视频名>.markers.json）
    let remove_video_with_markers = |filename: &str| -> bool {
        let file_path = dir.join(filename);
        let ok = fs::remove_file(&file_path).is_ok();
        if let Some(stem) = std::path::Path::new(filename)
            .file_stem()
            .and_then(|s| s.to_str())
        {
            let markers_path = dir.join(format!("{}.markers.json", stem));
            if markers_path.exists() {
                let _ = fs::remove_file(&markers_path);
            }
        }
        ok
    };

    // 按创建时间排序（旧的在前）
    videos.sort_by(|a, b| a.created_at.cmp(&b.created_at));

    // 1. 清理超过保留天数的视频
    videos.retain(|video| {
        let created = chrono::NaiveDateTime::parse_from_str(&video.created_at, "%Y-%m-%d %H:%M:%S")
            .unwrap_or(now.naive_local());
        let age_days = (now.naive_local() - created).num_days() as u32;

        if age_days > policy.max_age_days {
            if remove_video_with_markers(&video.filename) {
                removed_files.push(video.filename.clone());
            }
            false
        } else {
            true
        }
    });

    // 2. 如果数量超限，删除最旧的
    while videos.len() > policy.max_videos {
        if let Some(video) = videos.first() {
            if remove_video_with_markers(&video.filename) {
                removed_files.push(video.filename.clone());
            }
            videos.remove(0);
        } else {
            break;
        }
    }

    // 3. 如果总大小超限，删除最旧的
    let total_size: u64 = videos.iter().map(|v| v.file_size_bytes).sum();
    let max_size_bytes = policy.max_total_size_mb * 1024 * 1024;

    while total_size > max_size_bytes && !videos.is_empty() {
        if let Some(video) = videos.first() {
            if remove_video_with_markers(&video.filename) {
                removed_files.push(video.filename.clone());
            }
            videos.remove(0);
        } else {
            break;
        }
    }

    // 更新索引
    let json = serde_json::to_string_pretty(&videos)
        .map_err(|e| format!("Failed to serialize index: {}", e))?;
    fs::write(&index_path, json).map_err(|e| format!("Failed to write index: {}", e))?;

    // 发送清理事件
    if !removed_files.is_empty() {
        let _ = app.emit("videos_cleaned", &removed_files);
    }

    Ok(removed_files)
}

/// 把当前录制目录加入 asset 协议作用域
///
/// 录制目录来自用户设置（可能是任意盘符，如 `E:\视频录制`），
/// `tauri.conf.json` 里静态配置的 scope（只有 `$APPDATA/**`）覆盖不到，
/// 不放开的话前端 `convertFileSrc()` 生成的 asset URL 会被拒绝加载，
/// 表现为「录制回放」里视频黑屏、时长 0:00。
pub fn allow_recordings_dir_in_asset_scope(app: &AppHandle) {
    match get_recordings_dir(app) {
        Ok(dir) => match app.asset_protocol_scope().allow_directory(&dir, true) {
            Ok(_) => println!("[录制] 录制目录已加入 asset 作用域: {}", dir.display()),
            Err(e) => eprintln!("[录制] 录制目录加入 asset 作用域失败: {}", e),
        },
        Err(e) => eprintln!("[录制] 获取录制目录失败，跳过 asset 作用域注册: {}", e),
    }
}

/// 获取所有录制的视频列表
#[tauri::command]
pub async fn list_recorded_videos(app: AppHandle) -> Result<Vec<VideoMetadata>, String> {
    let dir = get_recordings_dir(&app)?;

    // 每次取列表都重新放开一次（用户可能在设置里改了录制目录）
    allow_recordings_dir_in_asset_scope(&app);

    let index_path = dir.join("video_index.json");

    if !index_path.exists() {
        return Ok(Vec::new());
    }

    let content =
        fs::read_to_string(&index_path).map_err(|e| format!("Failed to read index: {}", e))?;

    let mut videos: Vec<VideoMetadata> =
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse index: {}", e))?;

    // 兼容旧索引：老记录没有 file_path，这里按录制目录补全绝对路径
    for video in videos.iter_mut() {
        if video.file_path.is_empty() {
            video.file_path = dir.join(&video.filename).to_string_lossy().to_string();
        }
    }

    Ok(videos)
}

/// 删除指定的录制视频
#[tauri::command]
pub async fn delete_recorded_video(app: AppHandle, filename: String) -> Result<(), String> {
    let dir = get_recordings_dir(&app)?;

    let file_path = dir.join(&filename);

    // 删除文件
    fs::remove_file(&file_path).map_err(|e| format!("Failed to delete file: {}", e))?;

    // 🎯 同步删除与录制文件同目录的打点标记旁车文件（<视频名>.markers.json）
    if let Some(stem) = std::path::Path::new(&filename)
        .file_stem()
        .and_then(|s| s.to_str())
    {
        let markers_path = dir.join(format!("{}.markers.json", stem));
        if markers_path.exists() {
            let _ = fs::remove_file(&markers_path);
        }
    }

    // 更新索引
    let index_path = dir.join("video_index.json");
    if index_path.exists() {
        let content =
            fs::read_to_string(&index_path).map_err(|e| format!("Failed to read index: {}", e))?;
        let mut videos: Vec<VideoMetadata> =
            serde_json::from_str(&content).map_err(|e| format!("Failed to parse index: {}", e))?;

        videos.retain(|v| v.filename != filename);

        let json = serde_json::to_string_pretty(&videos)
            .map_err(|e| format!("Failed to serialize index: {}", e))?;
        fs::write(&index_path, json).map_err(|e| format!("Failed to write index: {}", e))?;
    }

    Ok(())
}

/// 视频策略状态
pub struct VideoPolicyState {
    pub policy: std::sync::Mutex<VideoCleanupPolicy>,
}

impl VideoPolicyState {
    pub fn new() -> Self {
        Self {
            policy: std::sync::Mutex::new(VideoCleanupPolicy::default()),
        }
    }
}

/// 获取当前清理策略
#[tauri::command]
pub fn get_cleanup_policy(app: AppHandle) -> Result<VideoCleanupPolicy, String> {
    let state = app.state::<VideoPolicyState>();
    let policy = state.policy.lock().map_err(|e| e.to_string())?;
    Ok(policy.clone())
}

/// 更新清理策略
#[tauri::command]
pub fn set_cleanup_policy(
    app: AppHandle,
    max_videos: usize,
    max_age_days: u32,
    max_total_size_mb: u64,
    auto_cleanup: bool,
) -> Result<(), String> {
    let state = app.state::<VideoPolicyState>();
    let mut policy = state.policy.lock().map_err(|e| e.to_string())?;

    policy.max_videos = max_videos;
    policy.max_age_days = max_age_days;
    policy.max_total_size_mb = max_total_size_mb;
    policy.auto_cleanup = auto_cleanup;

    Ok(())
}

/// 将前端 MediaRecorder 生成的视频 Blob 数据保存到录制目录
/// base64_data: base64 编码的视频文件内容
/// filename: 目标文件名（不含路径）
/// source: 来源标识，如 "mediarecorder"
/// duration_sec: 录制时长（秒）
/// file_size_bytes: 文件大小（字节，可选，后端会自动检测）
#[tauri::command]
pub async fn save_preview_video_blob(
    app: AppHandle,
    base64_data: String,
    filename: String,
    source: String,
    duration_sec: f32,
) -> Result<VideoMetadata, String> {
    let dir = get_recordings_dir(&app)?;

    fs::create_dir_all(&dir).map_err(|e| format!("创建录制目录失败: {}", e))?;

    let file_path = dir.join(&filename);

    // 解码 base64 并写入文件
    let binary_data = base64_decode(&base64_data)
        .map_err(|e| format!("Base64 解码失败: {}", e))?;

    let mut file = fs::File::create(&file_path)
        .map_err(|e| format!("创建文件失败: {}", e))?;

    file.write_all(&binary_data)
        .map_err(|e| format!("写入文件失败: {}", e))?;

    // 获取实际文件大小
    let file_size = fs::metadata(&file_path)
        .map_err(|e| format!("获取文件元数据失败: {}", e))?
        .len();

    // 创建元数据
    let metadata = VideoMetadata {
        filename: filename.clone(),
        source,
        duration_sec,
        file_size_bytes: file_size,
        created_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        context: if filename.starts_with("preview_") {
            "preview".to_string()
        } else {
            "main".to_string()
        },
        file_path: file_path.to_string_lossy().to_string(),
    };

    // 注册到索引
    save_video_index(&app, &metadata).await?;

    // 触发自动清理
    let state = app.state::<VideoPolicyState>();
    let policy = state.policy.lock().map_err(|e| e.to_string())?.clone();
    if policy.auto_cleanup {
        cleanup_old_videos(&app, &policy).await?;
    }

    // 通知前端
    let _ = app.emit("video_finalized", &metadata);

    Ok(metadata)
}

/// 解析录制文件的绝对路径（支持完整路径或仅文件名）
fn resolve_recording_file(app: &AppHandle, filename: &str) -> Result<std::path::PathBuf, String> {
    if filename.contains('\\') || filename.contains('/') {
        Ok(std::path::PathBuf::from(filename))
    } else {
        Ok(get_recordings_dir(app)?.join(filename))
    }
}

/// 开始写入录制文件（前端 MediaRecorder 分片落盘的第 1 步）
///
/// 用途：区域流录制（前端合成画布 + MediaRecorder）时长不可控，
/// 一次性把几十分钟的视频经过 base64 传给后端会撑爆 IPC / 内存，
/// 因此改为「开始 → 多次追加分片 → 结束」三段式，分片大小由 MediaRecorder 的 timeslice 决定。
#[tauri::command]
pub fn begin_video_blob_file(app: AppHandle, filename: String) -> Result<String, String> {
    println!("[录制写入] begin_video_blob_file: {}", filename);
    let dir = get_recordings_dir(&app)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建录制目录失败: {}", e))?;

    let file_path = dir.join(&filename);
    // 创建（或清空）目标文件，后续分片以追加方式写入
    fs::File::create(&file_path).map_err(|e| format!("创建文件失败: {}", e))?;

    file_path
        .to_str()
        .ok_or_else(|| "Invalid path".to_string())
        .map(|s| s.to_string())
}

/// 追加一个录制分片（前端传入 base64）
#[tauri::command]
pub fn append_video_blob_chunk(
    app: AppHandle,
    filename: String,
    base64_chunk: String,
) -> Result<u64, String> {
    let file_path = resolve_recording_file(&app, &filename)?;
    let binary_data =
        base64_decode(&base64_chunk).map_err(|e| format!("Base64 解码失败: {}", e))?;
    println!(
        "[录制写入] append_video_blob_chunk: {} +{} bytes",
        filename,
        binary_data.len()
    );

    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&file_path)
        .map_err(|e| format!("打开文件失败: {}", e))?;

    file.write_all(&binary_data)
        .map_err(|e| format!("写入分片失败: {}", e))?;

    Ok(fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0))
}

/// 结束写入并注册到视频索引（前端 MediaRecorder 分片落盘的第 3 步）
#[tauri::command]
pub async fn finish_video_blob_file(
    app: AppHandle,
    filename: String,
    source: String,
    duration_sec: f32,
) -> Result<VideoMetadata, String> {
    println!(
        "[录制写入] finish_video_blob_file: {} (source={}, duration={}s)",
        filename, source, duration_sec
    );
    let file_path = resolve_recording_file(&app, &filename)?;

    let file_size = fs::metadata(&file_path)
        .map_err(|e| format!("获取文件元数据失败: {}", e))?
        .len();

    if file_size == 0 {
        let _ = fs::remove_file(&file_path);
        return Err("录制文件为空（未收到任何视频分片）".to_string());
    }

    let metadata = VideoMetadata {
        filename: file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| filename.clone()),
        source,
        duration_sec,
        file_size_bytes: file_size,
        created_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        context: if filename.starts_with("preview_") {
            "preview".to_string()
        } else {
            "main".to_string()
        },
        file_path: file_path.to_string_lossy().to_string(),
    };

    // 注册到索引
    save_video_index(&app, &metadata).await?;

    // 触发自动清理
    let state = app.state::<VideoPolicyState>();
    let policy = state.policy.lock().map_err(|e| e.to_string())?.clone();
    if policy.auto_cleanup {
        cleanup_old_videos(&app, &policy).await?;
    }

    // 通知前端
    let _ = app.emit("video_finalized", &metadata);

    // 定稿后自动生成双冗余副本（本地兜底，保证断网时仍有完整视频）
    let _ = create_redundant_copy(app.clone(), filename.clone());

    Ok(metadata)
}

/// 简单的 base64 解码（不依赖外部 crate）
fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    // 移除可能的 data URL 前缀
    let data = if let Some(idx) = input.find(";base64,") {
        &input[idx + 8..]
    } else {
        input
    };

    // 移除换行和空白字符
    let data = data
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();

    // 确保长度是 4 的倍数
    let padding_len = (4 - (data.len() % 4)) % 4;
    let data = data + &"=".repeat(padding_len);

    let mut result = Vec::new();
    let bytes: Vec<u8> = data.bytes().collect();

    for chunk in bytes.chunks(4) {
        if chunk.len() < 4 {
            continue;
        }

        let decode_char = |c: u8| -> Result<u8, String> {
            match c {
                b'A'..=b'Z' => Ok(c - b'A'),
                b'a'..=b'z' => Ok(c - b'a' + 26),
                b'0'..=b'9' => Ok(c - b'0' + 52),
                b'+' => Ok(62),
                b'/' => Ok(63),
                b'=' => Ok(0), // padding
                _ => Err(format!("无效的 base64 字符: {}", c as char)),
            }
        };

        let a = decode_char(chunk[0])?;
        let b = decode_char(chunk[1])?;
        let c = decode_char(chunk[2])?;
        let d = decode_char(chunk[3])?;

        result.push((a << 2) | (b >> 4));

        if chunk[2] != b'=' {
            result.push((b << 4) | (c >> 2));
        }
        if chunk[3] != b'=' {
            result.push((c << 6) | d);
        }
    }

    Ok(result)
}

/// 冗余副本元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedundantCopyInfo {
    pub redundant_path: String,
    pub redundant_exists: bool,
    pub redundant_size_bytes: u64,
    pub checksum_matches: bool,
    pub checksum_sha256: String,
}

/// 计算文件 SHA-256 校验和
fn file_sha256(file_path: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(file_path).map_err(|e| format!("读取文件失败: {}", e))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash = hasher.finalize();
    Ok(hash.iter().map(|b| format!("{:02x}", b)).collect())
}

/// 公开命令：计算指定文件路径的 SHA-256（供前端整文件校验使用）
#[tauri::command]
pub fn compute_file_sha256(file_path: String) -> Result<String, String> {
    let path = std::path::Path::new(&file_path);
    file_sha256(path)
}

/// 校验文件的 SHA-256 是否与给定的十六进制校验和一致
fn verify_file_sha256(file_path: &std::path::Path, expected: &str) -> bool {
    match file_sha256(file_path) {
        Ok(actual) => actual.eq_ignore_ascii_case(expected),
        Err(_) => false,
    }
}

/// 为录制文件创建双冗余（本地冗余副本）
///
/// 学生端考试操作视频除主文件外，在 `redundant` 子目录保存第二份副本，
/// 双份 SHA-256 一致即判定「双冗余可用」。网络中断时，主文件仍持续增长、
/// 冗余副本在录制最终定稿后刷新，保证断网时本地仍有完整视频兜底。
#[tauri::command]
pub fn create_redundant_copy(
    app: AppHandle,
    filename: String,
) -> Result<RedundantCopyInfo, String> {
    let dir = get_recordings_dir(&app)?;
    let file_path = resolve_recording_file(&app, &filename)?;

    if !file_path.exists() {
        return Err(format!("源文件不存在: {}", filename));
    }

    let redundant_dir = dir.join("redundant");
    fs::create_dir_all(&redundant_dir).map_err(|e| format!("创建冗余目录失败: {}", e))?;

    let redundant_path = redundant_dir.join(format!("{}.redundant.bin", filename));

    // 复制主文件到冗余副本
    let copied = fs::copy(&file_path, &redundant_path)
        .map_err(|e| format!("复制冗余副本失败: {}", e))?;

    // 双份 SHA-256 校验
    let main_sha = file_sha256(&file_path)?;
    let redundant_sha = file_sha256(&redundant_path)?;
    let checksum_matches = main_sha.eq_ignore_ascii_case(&redundant_sha);

    let redundant_size = fs::metadata(&redundant_path)
        .map(|m| m.len())
        .unwrap_or(0);

    // 通知前端
    let _ = app.emit(
        "video_redundant_created",
        &RedundantCopyInfo {
            redundant_path: redundant_path.to_string_lossy().to_string(),
            redundant_exists: true,
            redundant_size_bytes: redundant_size,
            checksum_matches,
            checksum_sha256: main_sha.clone(),
        },
    );

    println!(
        "[录制写入] create_redundant_copy: {} -> {} ({} 字节, 校验和一致={})",
        filename, copied as i128, redundant_size, checksum_matches
    );

    Ok(RedundantCopyInfo {
        redundant_path: redundant_path.to_string_lossy().to_string(),
        redundant_exists: true,
        redundant_size_bytes: redundant_size,
        checksum_matches,
        checksum_sha256: main_sha,
    })
}
