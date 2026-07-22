// 视频转字幕模块
// 监听视频文件的音频流，实时转换为字幕

use crate::audio_capture::AudioCaptureState;
use crate::whisper_wrapper::WhisperState;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::AppHandle;
use tauri::Emitter;
use tokio::sync::Mutex;

// 语音识别结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSpeechResult {
    pub text: String,
    pub confidence: f32,
}

// 视频音频捕获状态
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

/**
 * 启动视频音频捕获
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
