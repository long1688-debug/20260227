// 实时语音识别模块
// 使用 Whisper.cpp 进行实时语音识别
// 从 AudioBuffer 中获取音频数据，定期识别并通过 Tauri 事件发送结果到前端

use crate::audio_capture::AudioCaptureState;
use crate::whisper_wrapper::{WhisperConfig, WhisperState};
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
    println!("[SpeechRecognition] 🎤 正在启动语音识别...");

    let mut is_recognizing = speech_state.is_recognizing.lock().await;

    if *is_recognizing {
        return Err("语音识别已在运行".to_string());
    }

    // 检查 Whisper 是否已初始化
    println!("[SpeechRecognition] 🔍 检查 Whisper 状态...");
    {
        let recognizer = whisper_state.recognizer.lock().await;
        if recognizer.is_none() {
            println!("[SpeechRecognition] ❌ Whisper 未初始化");
            return Err("Whisper 未初始化，请先调用 init_whisper。如果问题持续存在，请检查：\n1. 模型文件 ggml-small.bin 是否存在\n2. 模型文件是否损坏\n3. 应用是否有足够的内存加载模型".to_string());
        }
        println!("[SpeechRecognition] ✅ Whisper 已初始化");
    }

    *is_recognizing = true;
    drop(is_recognizing);

    println!("[SpeechRecognition] ✅ 语音识别状态已设置");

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
                let capturing = is_capturing.lock().unwrap_or_else(|e| e.into_inner());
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
                // 智能VAD：结合 RMS 能量 + 零交叉率(ZCR) + 静音比例
                // 单一 RMS 阈值无法区分语音和环境噪声，噪声也会产生足够 RMS 通过门槛
                // 导致 Whisper 在噪声上产生幻觉（如"(在那裡)"、"請問一下如果"）
                let n = audio_data.len() as f32;

                // 1. RMS 能量：语音能量通常 > 0.02，环境噪声通常在 0.005~0.02
                let rms = (audio_data.iter().map(|&x| x * x).sum::<f32>() / n).sqrt();

                // 2. 零交叉率(ZCR)：信号穿过零点的比例
                //    语音 ZCR 通常 < 0.15（有规律的声带振动）
                //    白噪声/环境噪声 ZCR 通常 > 0.3（随机信号频繁过零）
                let mut zcr_count = 0u32;
                for i in 1..audio_data.len() {
                    if (audio_data[i] >= 0.0) != (audio_data[i - 1] >= 0.0) {
                        zcr_count += 1;
                    }
                }
                let zcr_rate = zcr_count as f32 / n;

                // 3. 静音比例：幅度极小的样本占比
                //    纯噪声几乎无静音样本（ratio≈0），语音有停顿（ratio 0.1~0.6）
                //    但持续环境噪声的静音比例也较低，需结合 ZCR 综合判断
                let silence_threshold = 0.008;
                let silent_samples = audio_data
                    .iter()
                    .filter(|&&x| x.abs() < silence_threshold)
                    .count();
                let silence_ratio = silent_samples as f32 / n;

                // 综合判定：能量足够 + ZCR 不像噪声 + 不是全静音
                let energy_ok = rms > 0.02;
                let zcr_ok = zcr_rate < 0.25;
                let not_silent = silence_ratio < 0.95;
                let is_speech = energy_ok && zcr_ok && not_silent;

                if !is_speech {
                    // 非语音（静音或噪声），跳过 Whisper 推理，避免幻觉
                    println!(
                        "[SpeechRecognition] VAD 跳过: RMS={:.4} ZCR={:.4} 静音比={:.2} (能量{} ZCR{} 静音{})",
                        rms, zcr_rate, silence_ratio,
                        if energy_ok { "✓" } else { "✗" },
                        if zcr_ok { "✓" } else { "✗" },
                        if not_silent { "✓" } else { "✗" },
                    );
                    last_recognition_time = now;
                    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                    continue;
                }

                println!(
                    "[SpeechRecognition] VAD 触发: RMS={:.4} ZCR={:.4} 静音比={:.2}",
                    rms, zcr_rate, silence_ratio
                );

                // 用 spawn_blocking 运行 CPU 密集型 Whisper 推理，避免阻塞 tokio 异步运行时
                let recognizer_clone = whisper_recognizer.clone();
                let result = tokio::task::spawn_blocking(move || {
                    let guard = recognizer_clone.blocking_lock();
                    match guard.as_ref() {
                        Some(recognizer) => recognizer.process_audio(&audio_data),
                        None => Err("Whisper 未初始化".to_string()),
                    }
                }).await;

                match result {
                    Ok(Ok(whisper_result)) => {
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
                    Ok(Err(e)) => {
                        eprintln!("[SpeechRecognition] 识别错误: {}", e);
                    }
                    Err(e) => {
                        eprintln!("[SpeechRecognition] 推理任务失败: {}", e);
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
    println!("[SpeechRecognition] 🛑 正在停止语音识别...");
    let mut is_recognizing = state.is_recognizing.lock().await;
    *is_recognizing = false;
    println!("[SpeechRecognition] ✅ 语音识别已停止");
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

/// 更新语音识别设置（语言、模型大小、翻译开关、采样率等）
/// 接收一个 JSON 对象 settings，更新 Whisper 配置
/// 若识别器正在运行，则尝试热重载以使新配置立即生效
#[tauri::command]
pub async fn update_recognition_settings(
    settings: serde_json::Value,
    whisper_state: tauri::State<'_, WhisperState>,
) -> Result<String, String> {
    // 读取当前配置（无则使用默认值）
    let mut current_config: WhisperConfig = {
        let guard = whisper_state.config.lock().await;
        guard.clone().unwrap_or_default()
    };

    let mut changed: Vec<String> = Vec::new();

    // 语言（兼容 language）
    if let Some(language) = settings.get("language").and_then(|v| v.as_str()) {
        if current_config.language != language {
            current_config.language = language.to_string();
            changed.push(format!("language={}", language));
        }
    }

    // 模型大小/类型（兼容 modelType / model_type / modelSize / model_size）
    if let Some(model_type) = settings
        .get("modelType")
        .or_else(|| settings.get("model_type"))
        .or_else(|| settings.get("modelSize"))
        .or_else(|| settings.get("model_size"))
        .and_then(|v| v.as_str())
    {
        if current_config.model_type != model_type {
            current_config.model_type = model_type.to_string();
            // 模型类型变更后需重新解析路径
            current_config.model_path = None;
            changed.push(format!("model_type={}", model_type));
        }
    }

    // 翻译开关
    if let Some(translate) = settings.get("translate").and_then(|v| v.as_bool()) {
        if current_config.translate != translate {
            current_config.translate = translate;
            changed.push(format!("translate={}", translate));
        }
    }

    // 采样率（兼容 sampleRate / sample_rate）
    if let Some(sample_rate) = settings
        .get("sampleRate")
        .or_else(|| settings.get("sample_rate"))
        .and_then(|v| v.as_u64())
    {
        let sr = sample_rate as u32;
        if current_config.sample_rate != sr {
            current_config.sample_rate = sr;
            changed.push(format!("sample_rate={}", sr));
        }
    }

    // 自定义模型路径（兼容 modelPath / model_path）
    if let Some(model_path) = settings
        .get("modelPath")
        .or_else(|| settings.get("model_path"))
        .and_then(|v| v.as_str())
    {
        let p = model_path.to_string();
        if current_config.model_path.as_deref() != Some(p.as_str()) {
            current_config.model_path = Some(p.clone());
            changed.push(format!("model_path={}", p));
        }
    }

    if changed.is_empty() {
        return Ok("语音识别配置无变化".to_string());
    }

    // 判断识别器是否正在运行
    let is_active = whisper_state.recognizer.lock().await.is_some();

    let note = if is_active {
        // 识别器运行中：尝试热重载（失败时配置已保存，旧识别器保留）
        match crate::whisper_wrapper::reinit_with_config(whisper_state.inner(), current_config).await {
            Ok(()) => "（识别器已热重载，新配置立即生效）".to_string(),
            Err(e) => format!("（识别器热重载失败，配置已保存，将在下次 init_whisper 后生效: {}）", e),
        }
    } else {
        // 识别器未运行：仅保存配置
        let mut cfg = whisper_state.config.lock().await;
        *cfg = Some(current_config);
        "（识别器未运行，将在下次 init_whisper 后生效）".to_string()
    };

    let msg = format!("语音识别配置已更新: {}{}", changed.join(", "), note);
    println!("[SpeechRecognition] {}", msg);
    Ok(msg)
}
