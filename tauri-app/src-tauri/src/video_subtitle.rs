// 视频转字幕模块
// 1) 离线模式（原生桌面）：FFmpeg 抽取视频音轨 → 静音分段 → Whisper 逐段识别
// 2) 实时模式：复用麦克风音频缓冲区（边录边识别）

use crate::audio_capture::AudioCaptureState;
use crate::whisper_wrapper::{WhisperConfig, WhisperState};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

// 语音识别结果（实时模式）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSpeechResult {
    pub text: String,
    pub confidence: f32,
}

// 视频音频捕获状态（实时模式）
#[derive(Clone)]
pub struct VideoAudioCaptureState {
    pub is_capturing: Arc<Mutex<bool>>,
    pub video_path: Arc<Mutex<Option<String>>>,
}

impl VideoAudioCaptureState {
    pub fn new() -> Self {
        Self {
            is_capturing: Arc::new(Mutex::new(false)),
            video_path: Arc::new(Mutex::new(None)),
        }
    }
}

impl Default for VideoAudioCaptureState {
    fn default() -> Self {
        Self::new()
    }
}

// ==================== 离线视频转字幕任务 ====================

const CANCELED: &str = "__CANCELED__";
const SAMPLE_RATE: usize = 16000;
const FRAME_SAMPLES: usize = 480; // 30ms
const SPEECH_RMS: f32 = 0.012;
const MIN_GAP_SAMPLES: usize = 6400; // 0.4s 静音判定为断句
const MIN_SEG_SAMPLES: usize = 5600; // 0.35s 最短有效语音
const MAX_SEG_SAMPLES: usize = 192000; // 12s 强制切分
const PAD_SAMPLES: usize = 2400; // 前后各 0.15s 留白

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSubtitleProgress {
    pub job_id: String,
    pub stage: String,
    pub percent: f64,
    pub message: String,
    pub processed_ms: u64,
    pub total_ms: u64,
    pub segment_index: usize,
    pub segment_total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSubtitleSegment {
    pub job_id: String,
    pub index: usize,
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSubtitleDone {
    pub job_id: String,
    pub total_segments: usize,
    pub canceled: bool,
    pub duration_ms: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSubtitleError {
    pub job_id: String,
    pub message: String,
}

/// 离线视频转字幕任务状态
#[derive(Clone)]
pub struct VideoSubtitleJobState {
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    job_id: Arc<Mutex<Option<String>>>,
}

impl VideoSubtitleJobState {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
            job_id: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Default for VideoSubtitleJobState {
    fn default() -> Self {
        Self::new()
    }
}

struct JobOutcome {
    total_segments: usize,
    duration_ms: u64,
}

/// 启动离线视频转字幕任务（原生：FFmpeg 抽取音轨 + Whisper 识别）
#[tauri::command]
pub async fn start_video_subtitle_job(
    video_path: String,
    language: String,
    model_type: String,
    app_handle: AppHandle,
    whisper_state: tauri::State<'_, WhisperState>,
    job_state: tauri::State<'_, VideoSubtitleJobState>,
) -> Result<String, String> {
    if job_state.is_running() {
        return Err("已有视频转字幕任务在运行，请先停止当前任务".to_string());
    }

    let video = PathBuf::from(&video_path);
    if !video.exists() {
        return Err(format!("视频文件不存在: {}", video_path));
    }

    let ffmpeg = find_ffmpeg(&app_handle)
        .ok_or_else(|| "未找到 FFmpeg（bin/ffmpeg.exe），无法抽取视频音轨".to_string())?;

    let lang = if language.trim().is_empty() {
        "zh".to_string()
    } else {
        language.trim().to_string()
    };
    let model = if model_type.trim().is_empty() {
        "small".to_string()
    } else {
        model_type.trim().to_string()
    };

    // 准备 Whisper 识别器（模型/语言不一致时热切换）
    let whisper = whisper_state.inner().clone();
    {
        let initialized = whisper.recognizer.lock().await.is_some();
        let need_reload = {
            let cfg = whisper.config.lock().await;
            match cfg.as_ref() {
                Some(c) => c.model_type != model || c.language != lang,
                None => true,
            }
        };

        if !initialized || need_reload {
            let config = WhisperConfig {
                model_type: model.clone(),
                language: lang.clone(),
                translate: false,
                sample_rate: SAMPLE_RATE as u32,
                model_path: None,
            };
            if initialized {
                crate::whisper_wrapper::reinit_with_config(&whisper, config)
                    .await
                    .map_err(|e| format!("切换 Whisper 模型失败: {}", e))?;
            } else {
                crate::whisper_wrapper::init_whisper(config, app_handle.clone(), whisper_state)
                    .await
                    .map_err(|e| format!("初始化 Whisper 失败: {}", e))?;
            }
        }
    }
    let cancel = job_state.cancel.clone();
    let running = job_state.running.clone();
    let job_id = format!("vsub-{}", chrono::Utc::now().timestamp_millis());
    *job_state.job_id.lock().await = Some(job_id.clone());
    // 复位取消标记并置位运行标记，避免上一次任务的取消状态影响本次任务
    cancel.store(false, Ordering::SeqCst);
    running.store(true, Ordering::SeqCst);

    let app = app_handle.clone();
    let task_job_id = job_id.clone();
    let task_video = video.clone();
    let task_ffmpeg = ffmpeg.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        log::info!(
            "🎬 [VideoSubtitle] 任务开始: {} (模型={}, 语言={})",
            task_video.display(),
            model,
            lang
        );

        let result = run_video_subtitle_job(
            &app,
            &task_ffmpeg,
            &task_video,
            &task_job_id,
            &cancel,
            &whisper,
        );

        running.store(false, Ordering::SeqCst);

        match result {
            Ok(outcome) => {
                log::info!(
                    "🎬 [VideoSubtitle] 任务完成: {} 段，耗时 {}ms",
                    outcome.total_segments,
                    started.elapsed().as_millis()
                );
                let _ = app.emit(
                    "video_subtitle_done",
                    VideoSubtitleDone {
                        job_id: task_job_id.clone(),
                        total_segments: outcome.total_segments,
                        canceled: false,
                        duration_ms: outcome.duration_ms,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                    },
                );
            }
            Err(err) if err == CANCELED => {
                log::info!("🎬 [VideoSubtitle] 任务已取消: {}", task_job_id);
                let _ = app.emit(
                    "video_subtitle_done",
                    VideoSubtitleDone {
                        job_id: task_job_id.clone(),
                        total_segments: 0,
                        canceled: true,
                        duration_ms: 0,
                        elapsed_ms: started.elapsed().as_millis() as u64,
                    },
                );
            }
            Err(err) => {
                log::error!("🎬 [VideoSubtitle] 任务失败: {}", err);
                let _ = app.emit(
                    "video_subtitle_error",
                    VideoSubtitleError {
                        job_id: task_job_id.clone(),
                        message: err,
                    },
                );
            }
        }
    });

    Ok(job_id)
}

/// 取消离线视频转字幕任务
#[tauri::command]
pub fn cancel_video_subtitle_job(
    job_state: tauri::State<'_, VideoSubtitleJobState>,
) -> Result<(), String> {
    job_state.cancel.store(true, Ordering::SeqCst);
    Ok(())
}

/// 查询离线视频转字幕任务状态
#[tauri::command]
pub async fn get_video_subtitle_status(
    job_state: tauri::State<'_, VideoSubtitleJobState>,
) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "running": job_state.is_running(),
        "jobId": job_state.job_id.lock().await.clone(),
    }))
}

fn run_video_subtitle_job(
    app: &AppHandle,
    ffmpeg: &Path,
    video: &Path,
    job_id: &str,
    cancel: &AtomicBool,
    whisper: &WhisperState,
) -> Result<JobOutcome, String> {
    let duration_ms = probe_duration_ms(ffmpeg, video);

    let temp_dir = tempfile::tempdir().map_err(|e| format!("创建临时目录失败: {}", e))?;
    let pcm_path = temp_dir.path().join("video_audio.pcm");

    extract_pcm(ffmpeg, video, &pcm_path, duration_ms, cancel, app, job_id)?;

    let bytes = std::fs::read(&pcm_path).map_err(|e| format!("读取抽取音频失败: {}", e))?;
    if bytes.len() < SAMPLE_RATE * 2 {
        return Err("视频中没有检测到有效音频轨道".to_string());
    }

    let regions = detect_speech_segments(&bytes);
    if regions.is_empty() {
        return Err("未在音轨中检测到有效语音片段".to_string());
    }

    let total = regions.len();
    let mut count = 0usize;

    for (idx, (start, end)) in regions.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELED.to_string());
        }

        let samples = pcm_to_f32(&bytes, *start, *end);
        let result = {
            let mut guard = whisper.recognizer.blocking_lock();
            match guard.as_mut() {
                Some(recognizer) => recognizer.process_audio(&samples)?,
                None => return Err("Whisper 识别器未初始化".to_string()),
            }
        };

        let text = result.full_text.trim().to_string();
        if !text.is_empty() {
            let chunk_start_ms = (start * 1000 / SAMPLE_RATE) as u64;
            let chunk_end_ms = (end * 1000 / SAMPLE_RATE) as u64;
            let mut start_ms = chunk_start_ms;
            let mut end_ms = chunk_end_ms;
            if let (Some(first), Some(last)) = (result.segments.first(), result.segments.last()) {
                if last.end > first.start {
                    start_ms = chunk_start_ms + (first.start.max(0.0) * 1000.0) as u64;
                    end_ms = (chunk_start_ms + (last.end * 1000.0) as u64).min(chunk_end_ms);
                }
            }
            let confidence = if result.segments.is_empty() {
                0.9
            } else {
                result.segments.iter().map(|s| s.confidence).sum::<f32>()
                    / result.segments.len() as f32
            };

            count += 1;
            let _ = app.emit(
                "video_subtitle_segment",
                VideoSubtitleSegment {
                    job_id: job_id.to_string(),
                    index: count - 1,
                    text,
                    start_ms,
                    end_ms: end_ms.max(start_ms + 200),
                    confidence,
                },
            );
        }

        let processed_ms = (end * 1000 / SAMPLE_RATE) as u64;
        let percent = ((idx + 1) as f64 / total as f64).clamp(0.0, 0.999);
        let _ = app.emit(
            "video_subtitle_progress",
            VideoSubtitleProgress {
                job_id: job_id.to_string(),
                stage: "recognizing".to_string(),
                percent,
                message: format!("正在识别语音 {}/{} 段", idx + 1, total),
                processed_ms,
                total_ms: duration_ms.max(processed_ms),
                segment_index: idx + 1,
                segment_total: total,
            },
        );
    }

    Ok(JobOutcome {
        total_segments: count,
        duration_ms,
    })
}

/// 抽取视频音轨为 16kHz 单声道 s16le PCM，并上报进度
fn extract_pcm(
    ffmpeg: &Path,
    video: &Path,
    out_path: &Path,
    duration_ms: u64,
    cancel: &AtomicBool,
    app: &AppHandle,
    job_id: &str,
) -> Result<(), String> {
    let mut cmd = hidden_command(ffmpeg);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(video)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg(SAMPLE_RATE.to_string())
        .arg("-f")
        .arg("s16le")
        .arg("-acodec")
        .arg("pcm_s16le")
        .arg("-progress")
        .arg("pipe:1")
        .arg("-nostats")
        .arg(out_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?;

    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let mut reader = std::io::BufReader::new(err);
            let _ = reader.read_to_string(&mut buf);
            buf
        })
    });

    if let Some(stdout) = child.stdout.take() {
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => break,
            }

            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CANCELED.to_string());
            }

            if let Some(rest) = line.trim().strip_prefix("out_time_us=") {
                if let Ok(us) = rest.parse::<u64>() {
                    let processed_ms = us / 1000;
                    let percent = if duration_ms > 0 {
                        (processed_ms as f64 / duration_ms as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let _ = app.emit(
                        "video_subtitle_progress",
                        VideoSubtitleProgress {
                            job_id: job_id.to_string(),
                            stage: "extracting".to_string(),
                            percent,
                            message: format!("正在抽取音轨 {:.0}%", percent * 100.0),
                            processed_ms,
                            total_ms: duration_ms,
                            segment_index: 0,
                            segment_total: 0,
                        },
                    );
                }
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("等待 FFmpeg 结束失败: {}", e))?;
    let stderr_text = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if cancel.load(Ordering::SeqCst) {
        return Err(CANCELED.to_string());
    }
    if !status.success() {
        let detail = stderr_text.trim();
        return Err(format!(
            "FFmpeg 抽取音轨失败{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {}", detail)
            }
        ));
    }

    Ok(())
}

/// 解析 ffmpeg -i 输出中的视频时长（毫秒）
fn probe_duration_ms(ffmpeg: &Path, video: &Path) -> u64 {
    let mut cmd = hidden_command(ffmpeg);
    cmd.arg("-hide_banner")
        .arg("-i")
        .arg(video)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    match cmd.output() {
        Ok(out) => parse_ffmpeg_duration(&String::from_utf8_lossy(&out.stderr)),
        Err(_) => 0,
    }
}

fn parse_ffmpeg_duration(stderr: &str) -> u64 {
    let idx = match stderr.find("Duration: ") {
        Some(i) => i + "Duration: ".len(),
        None => return 0,
    };
    let rest = &stderr[idx..];
    let ts = match rest.split(',').next() {
        Some(t) => t.trim(),
        None => return 0,
    };
    let parts: Vec<&str> = ts.split(':').collect();
    if parts.len() != 3 {
        return 0;
    }
    let h: u64 = parts[0].parse().unwrap_or(0);
    let m: u64 = parts[1].parse().unwrap_or(0);
    let s: f64 = parts[2].parse().unwrap_or(0.0);
    (((h * 3600 + m * 60) as f64 + s) * 1000.0) as u64
}

/// 基于帧能量检测语音片段（返回样本区间）
fn detect_speech_segments(bytes: &[u8]) -> Vec<(usize, usize)> {
    let total = bytes.len() / 2;
    let mut regions: Vec<(usize, usize)> = Vec::new();
    let mut seg_start: Option<usize> = None;
    let mut last_speech_end = 0usize;
    let mut pos = 0usize;

    while pos < total {
        let len = FRAME_SAMPLES.min(total - pos);
        let rms = frame_rms(bytes, pos, len);

        if rms > SPEECH_RMS {
            if seg_start.is_none() {
                seg_start = Some(pos);
            }
            last_speech_end = pos + len;
            if let Some(s) = seg_start {
                if last_speech_end - s >= MAX_SEG_SAMPLES {
                    regions.push((s, last_speech_end));
                    seg_start = None;
                }
            }
        } else if let Some(s) = seg_start {
            if pos.saturating_sub(last_speech_end) >= MIN_GAP_SAMPLES {
                if last_speech_end - s >= MIN_SEG_SAMPLES {
                    regions.push((s, last_speech_end));
                }
                seg_start = None;
            }
        }

        pos += len;
    }

    if let Some(s) = seg_start {
        if last_speech_end > s && last_speech_end - s >= MIN_SEG_SAMPLES {
            regions.push((s, last_speech_end));
        }
    }

    regions
        .into_iter()
        .map(|(s, e)| (s.saturating_sub(PAD_SAMPLES), (e + PAD_SAMPLES).min(total)))
        .collect()
}

fn frame_rms(bytes: &[u8], start: usize, len: usize) -> f32 {
    let total = bytes.len() / 2;
    let end = (start + len).min(total);
    if end <= start {
        return 0.0;
    }
    let mut sum = 0f64;
    for i in start..end {
        let v = i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]) as f32 / 32768.0;
        sum += (v as f64) * (v as f64);
    }
    (sum / (end - start) as f64).sqrt() as f32
}

fn pcm_to_f32(bytes: &[u8], start: usize, end: usize) -> Vec<f32> {
    let total = bytes.len() / 2;
    let s = start.min(total);
    let e = end.min(total).max(s);
    let mut out = Vec::with_capacity(e - s);
    for i in s..e {
        out.push(i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]) as f32 / 32768.0);
    }
    out
}

/// 定位 FFmpeg：资源目录 → 可执行文件同级 → 源码目录 → PATH
fn find_ffmpeg(app_handle: &AppHandle) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(resource_dir) = app_handle.path().resource_dir() {
        candidates.push(resource_dir.join("bin").join(exe_name));
        candidates.push(resource_dir.join(exe_name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("bin").join(exe_name));
            candidates.push(dir.join(exe_name));
            candidates.push(dir.join("resources").join("bin").join(exe_name));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("bin")
            .join(exe_name),
    );

    if let Some(p) = candidates.iter().find(|p| p.exists()) {
        return Some(p.clone());
    }

    let ok = hidden_command(Path::new("ffmpeg"))
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        return Some(PathBuf::from("ffmpeg"));
    }

    None
}

fn hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

// ==================== 实时模式（麦克风缓冲区） ====================

/**
 * 启动视频音频捕获（实时模式）
 */
#[tauri::command]
pub async fn start_video_audio_capture(
    video_path: String,
    _language: String,
    _model_type: String,
    _app_handle: AppHandle,
    audio_state: tauri::State<'_, AudioCaptureState>,
    whisper_state: tauri::State<'_, WhisperState>,
    video_state: tauri::State<'_, VideoAudioCaptureState>,
) -> Result<(), String> {
    let mut is_capturing = video_state.is_capturing.lock().await;

    if *is_capturing {
        return Err("视频音频捕获已在运行".to_string());
    }

    *is_capturing = true;
    drop(is_capturing);

    // 保存视频路径
    {
        let mut path = video_state.video_path.lock().await;
        *path = Some(video_path.clone());
    }

    // 检查 Whisper 是否已初始化
    let whisper_initialized = {
        let recognizer = whisper_state.recognizer.lock().await;
        recognizer.is_some()
    };

    if !whisper_initialized {
        return Err("Whisper 未初始化，请先调用 init_whisper".to_string());
    }

    let is_capturing_clone = video_state.is_capturing.clone();
    let audio_buffer = audio_state.buffer.clone();
    let whisper_recognizer = whisper_state.recognizer.clone();
    let app_handle_clone = _app_handle.clone();

    tokio::spawn(async move {
        let mut last_recognition_time = std::time::Instant::now();
        let recognition_interval = std::time::Duration::from_secs(3); // 每3秒识别一次

        loop {
            {
                let capturing = is_capturing_clone.lock().await;
                if !*capturing {
                    break;
                }
            }

            // 检查是否到达识别间隔
            let now = std::time::Instant::now();
            if now.duration_since(last_recognition_time) < recognition_interval {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                continue;
            }

            // 获取音频缓冲区中的数据
            let audio_data = {
                let len = audio_buffer.len();
                if len > 0 {
                    audio_buffer.take(len)
                } else {
                    vec![]
                }
            };

            if !audio_data.is_empty() {
                log::debug!("🎤 [VideoSubtitle] 收到音频数据: {} 样本", audio_data.len());

                // 使用 Whisper 识别音频
                let recognition_result = {
                    let mut guard = whisper_recognizer.lock().await;
                    if let Some(ref mut recognizer) = *guard {
                        match recognizer.process_audio(&audio_data) {
                            Ok(result) => Some(result),
                            Err(e) => {
                                log::error!("🎤 [VideoSubtitle] Whisper 识别失败: {}", e);
                                None
                            }
                        }
                    } else {
                        log::warn!("🎤 [VideoSubtitle] Whisper 识别器未初始化");
                        None
                    }
                };

                // 发送识别结果到前端
                if let Some(result) = recognition_result {
                    if !result.full_text.is_empty() {
                        log::info!("🎤 [VideoSubtitle] 识别结果: {}", result.full_text);
                        let _ = app_handle_clone.emit("subtitle_result", &result.full_text);
                        let _ = app_handle_clone.emit(
                            "video_speech_result",
                            VideoSpeechResult {
                                text: result.full_text.clone(),
                                confidence: 0.9,
                            },
                        );
                    }
                }

                last_recognition_time = now;
            }
        }
    });

    Ok(())
}

/**
 * 停止视频音频捕获
 */
#[tauri::command]
pub async fn stop_video_audio_capture(
    video_state: tauri::State<'_, VideoAudioCaptureState>,
) -> Result<(), String> {
    let mut is_capturing = video_state.is_capturing.lock().await;
    *is_capturing = false;
    Ok(())
}

/**
 * 识别音频数据（内部辅助函数）
 */
#[allow(dead_code)]
async fn recognize_video_audio(
    audio_data: &[f32],
    whisper_state: tauri::State<'_, WhisperState>,
) -> Result<crate::whisper_wrapper::WhisperResult, String> {
    // 调用 Whisper 识别器
    let mut guard = whisper_state.recognizer.lock().await;
    let recognizer = guard.as_mut().ok_or("Whisper 识别器未初始化")?;

    recognizer.process_audio(audio_data)
}
