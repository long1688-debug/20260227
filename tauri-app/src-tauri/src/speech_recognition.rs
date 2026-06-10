// 实时语音识别模块
// 使用 Whisper.cpp 进行实时语音识别
// 从 AudioBuffer 中获取音频数据，定期识别并通过 Tauri 事件发送结果到前端

use crate::audio_capture::AudioCaptureState;
use crate::whisper_wrapper::WhisperState;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

// 语音识别状态
#[derive(Clone)]
pub struct SpeechRecognitionState {
    pub is_recognizing: Arc<Mutex<bool>>,
}

impl SpeechRecognitionState {
    pub fn new() -> Self {
        SpeechRecognitionState {
            is_recognizing: Arc::new(Mutex::new(false)),
        }
    }
}

/// 启动语音识别
/// 启动后台任务：每 3 秒从音频缓冲区取数据，通过 Whisper 识别，发送字幕事件到前端
#[tauri::command]
pub async fn start_speech_recognition(
    app_handle: AppHandle,
    speech_state: tauri::State<'_, SpeechRecognitionState>,
    audio_state: tauri::State<'_, AudioCaptureState>,
    whisper_state: tauri::State<'_, WhisperState>,
) -> Result<(), String> {
    let mut is_recognizing = speech_state.is_recognizing.lock().await;

    if *is_recognizing {
        return Err("语音识别已在运行".to_string());
    }

    // 检查 Whisper 是否已初始化
    {
        let recognizer = whisper_state.recognizer.lock().await;
        if recognizer.is_none() {
            return Err("Whisper 未初始化，请先调用 init_whisper".to_string());
        }
    }

    *is_recognizing = true;
    drop(is_recognizing);

    // 克隆需要移入 tokio 任务的资源
    let is_capturing = audio_state.is_capturing.clone();
    let buffer = audio_state.buffer.clone();
    let is_recognizing_clone = speech_state.is_recognizing.clone();
    let whisper_recognizer = whisper_state.recognizer.clone();
    let app_handle_clone = app_handle.clone();

    // 启动后台识别任务
    tokio::spawn(async move {
        let mut last_recognition_time = std::time::Instant::now();
        let recognition_interval = std::time::Duration::from_secs(3); // 每3秒识别一次

        println!("[SpeechRecognition] ✅ 后台识别任务已启动");

        loop {
            // 检查是否应停止
            {
                let recognizing = is_recognizing_clone.lock().await;
                if !*recognizing {
                    println!("[SpeechRecognition] 识别任务已停止");
                    break;
                }
            }

            // 检查音频捕获是否在运行
            let is_capturing_active = {
                let capturing = is_capturing.lock().unwrap();
                *capturing
            };

            if !is_capturing_active {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                continue;
            }

            // 检查是否到达识别间隔
            let now = std::time::Instant::now();
            if now.duration_since(last_recognition_time) < recognition_interval {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                continue;
            }

            // 从缓冲区获取音频数据（3秒 = 16000 * 3 样本）
            let audio_data = buffer.take(16000 * 3);

            if audio_data.len() >= 16000 {
                // 至少1秒的音频数据才进行识别
                let audio_len = audio_data.len();

                // 获取 Whisper 识别器引用
                let result = {
                    let mut guard = whisper_recognizer.lock().await;
                    match guard.as_ref() {
                        Some(recognizer) => recognizer.process_audio(&audio_data),
                        None => {
                            println!("[SpeechRecognition] Whisper 未初始化，跳过识别");
                            break;
                        }
                    }
                };

                match result {
                    Ok(whisper_result) => {
                        if !whisper_result.full_text.is_empty() {
                            println!(
                                "[SpeechRecognition] 识别结果 ({}ms): {}",
                                whisper_result.processing_time_ms, whisper_result.full_text
                            );

                            // 发送实时字幕事件到前端
                            let _ = app_handle_clone.emit(
                                "speech_result",
                                serde_json::json!({
                                    "text": whisper_result.full_text,
                                    "segments": whisper_result.segments,
                                    "processing_time_ms": whisper_result.processing_time_ms,
                                    "timestamp": chrono::Utc::now().to_rfc3339()
                                }),
                            );

                            // 同时发送到 subtitle_result 通道（兼容视频字幕）
                            let _ = app_handle_clone.emit(
                                "subtitle_result",
                                &whisper_result.full_text,
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!("[SpeechRecognition] 识别错误: {}", e);
                    }
                }

                last_recognition_time = now;
            }

            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }
    });

    Ok(())
}

/// 处理音频数据（用于视频转字幕）
#[tauri::command]
pub async fn process_audio_data(
    app_handle: AppHandle,
    audio_data: Vec<i16>,
    whisper_state: tauri::State<'_, WhisperState>,
) -> Result<String, String> {
    // 将 Int16 音频数据转换为 Float32
    let float_data: Vec<f32> = audio_data
        .iter()
        .map(|&sample| sample as f32 / 32768.0)
        .collect();

    // 调用 Whisper 识别器
    let mut guard = whisper_state.recognizer.lock().await;

    let recognizer = match guard.as_mut() {
        Some(rec) => rec,
        None => {
            return Ok(String::new()); // 静默返回空字符串
        }
    };

    let results = match recognizer.process_audio(&float_data) {
        Ok(results) => results,
        Err(e) => {
            eprintln!("[Whisper] 音频处理失败: {}", e);
            return Ok(String::new());
        }
    };

    let text = results
        .segments
        .iter()
        .map(|s| s.text.clone())
        .collect::<Vec<String>>()
        .join(" ");

    if !text.is_empty() {
        let _ = app_handle.emit("subtitle_result", &text);
    }

    Ok(text)
}

/// 停止语音识别
#[tauri::command]
pub async fn stop_speech_recognition(
    state: tauri::State<'_, SpeechRecognitionState>,
) -> Result<(), String> {
    let mut is_recognizing = state.is_recognizing.lock().await;
    *is_recognizing = false;
    println!("[SpeechRecognition] 停止语音识别");
    Ok(())
}

/// 获取语音识别状态
#[tauri::command]
pub async fn get_speech_recognition_status(
    state: tauri::State<'_, SpeechRecognitionState>,
) -> Result<bool, String> {
    let is_recognizing = state.is_recognizing.lock().await;
    Ok(*is_recognizing)
}
