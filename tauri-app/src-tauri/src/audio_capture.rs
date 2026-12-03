// 系统音频捕获模块
// 使用 cpal 捕获音频输入

use crate::audio_processor::AudioProcessor;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

// 音频数据缓冲区
#[derive(Clone)]
pub struct AudioBuffer {
    buffer: Arc<Mutex<VecDeque<f32>>>,
    sample_rate: u32,
}

impl AudioBuffer {
    pub fn new(sample_rate: u32) -> Self {
        AudioBuffer {
            buffer: Arc::new(Mutex::new(VecDeque::with_capacity(
                (sample_rate * 2) as usize,
            ))), // 2秒缓冲
            sample_rate,
        }
    }

    pub fn push(&self, data: &[f32]) {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        for &sample in data {
            buffer.push_back(sample);
            // 保持缓冲区大小
            if buffer.len() > (self.sample_rate * 2) as usize {
                buffer.pop_front();
            }
        }
    }

    pub fn take(&self, count: usize) -> Vec<f32> {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        let mut result = Vec::with_capacity(count.min(buffer.len()));
        for _ in 0..count.min(buffer.len()) {
            if let Some(sample) = buffer.pop_front() {
                result.push(sample);
            }
        }
        result
    }

    pub fn len(&self) -> usize {
        let buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        buffer.len()
    }
}

// cpal::Stream 在部分平台未实现 Send/Sync，但 Mutex 内单线程访问是安全的
pub(crate) struct StreamHolder(Option<cpal::Stream>);
unsafe impl Send for StreamHolder {}
unsafe impl Sync for StreamHolder {}

// 音频捕获状态
pub struct AudioCaptureState {
    pub is_capturing: Arc<Mutex<bool>>,
    pub buffer: AudioBuffer,
    pub processor: Arc<Mutex<AudioProcessor>>,
    pub(crate) stream: Arc<Mutex<StreamHolder>>,
}

impl AudioCaptureState {
    pub fn new() -> Self {
        AudioCaptureState {
            is_capturing: Arc::new(Mutex::new(false)),
            buffer: AudioBuffer::new(48000), // 默认 48kHz
            processor: Arc::new(Mutex::new(AudioProcessor::default())),
            stream: Arc::new(Mutex::new(StreamHolder(None))),
        }
    }
}

// 启动音频捕获
#[tauri::command]
pub async fn start_audio_capture(
    app_handle: AppHandle,
    state: tauri::State<'_, AudioCaptureState>,
) -> Result<(), String> {
    let mut is_capturing = state.is_capturing.lock().unwrap_or_else(|e| e.into_inner());

    if *is_capturing {
        return Err("音频捕获已在运行".to_string());
    }

    *is_capturing = true;
    drop(is_capturing);

    println!("[AudioCapture] 🎤 正在启动音频捕获...");

    // 使用 cpal 捕获音频
    let host = cpal::default_host();

    // 列出所有可用的输入设备（用于调试）
    let input_devices = host.input_devices();
    match input_devices {
        Ok(devices) => {
            let device_list: Vec<String> = devices
                .filter_map(|d| d.name().ok())
                .collect();
            println!("[AudioCapture] 📋 可用音频输入设备: {:?}", device_list);
            if device_list.is_empty() {
                return Err(
                    "未找到任何音频输入设备。请检查：\n\
                    1. 麦克风是否已正确连接\n\
                    2. 麦克风驱动程序是否已安装\n\
                    3. 在系统设置中检查麦克风是否被禁用\n\
                    4. 是否有其他程序独占麦克风".to_string()
                );
            }
        }
        Err(e) => {
            println!("[AudioCapture] ⚠️ 无法枚举音频设备: {}", e);
        }
    }

    // 获取默认输入设备
    let device = host
        .default_input_device()
        .ok_or_else(|| {
            let mut msg = "找不到默认音频输入设备。\n\n可能的原因：\n".to_string();
            msg.push_str("1. 系统没有连接麦克风\n");
            msg.push_str("2. 麦克风在系统中被禁用\n");
            msg.push_str("3. 默认音频设备设置不正确\n\n");
            msg.push_str("请尝试以下操作：\n");
            msg.push_str("• 检查麦克风物理连接\n");
            msg.push_str("• 打开系统声音设置，确认麦克风未被禁用\n");
            msg.push_str("• 在声音设置中将某个麦克风设为默认设备\n");
            msg.push_str("• 重启应用程序");
            msg
        })?;

    let device_name = device.name().unwrap_or_else(|_| "未知设备".to_string());
    println!("[AudioCapture] ✅ 使用音频设备: {}", device_name);

    // 获取支持的配置
    let config = device
        .default_input_config()
        .map_err(|e| {
            format!(
                "获取音频设备 [{}] 的配置失败: {}。\n\n这可能是因为：\n\
                1. 设备驱动程序问题\n\
                2. 设备被其他程序占用\n\
                3. 设备权限不足",
                device_name, e
            )
        })?;

    println!(
        "[AudioCapture] 📊 音频配置: 采样率={}, 格式={:?}, 通道数={}",
        config.sample_rate().0,
        config.sample_format(),
        config.channels()
    );

    // 保存输入采样率，用于回调中降采样到 16kHz（Whisper 要求）
    let input_sample_rate = config.sample_rate().0;
    let channels = config.channels();
    let downsample_ratio: u32 = if input_sample_rate > 16000 {
        input_sample_rate / 16000
    } else {
        1
    };
    println!(
        "[AudioCapture] 🔄 降采样: {}Hz × {}ch → 16000Hz mono (ratio={})",
        input_sample_rate, channels, downsample_ratio
    );

    let buffer = state.buffer.clone();
    let is_capturing_clone = state.is_capturing.clone();
    let processor = state.processor.clone();
    let stream_slot = state.stream.clone();
    let last_emit_ms = Arc::new(AtomicU64::new(0));

    // 根据采样格式创建音频流
    match config.sample_format() {
        SampleFormat::F32 => {
            let last_emit = last_emit_ms.clone();
            let stream = device
                .build_input_stream(
                    &config.into(),
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        // 检查是否仍在捕获
                        let capturing = is_capturing_clone.lock().unwrap_or_else(|e| e.into_inner());
                        if !*capturing {
                            return;
                        }
                        drop(capturing);

                        // 多通道转单声道
                        let mono_data: Vec<f32> = if channels > 1 {
                            data.chunks(channels as usize)
                                .map(|ch| ch.iter().sum::<f32>() / ch.len() as f32)
                                .collect()
                        } else {
                            data.to_vec()
                        };

                        // 处理音频数据
                        let mut processed_data = mono_data;
                        {
                            let mut proc = processor.lock().unwrap_or_else(|e| e.into_inner());
                            proc.process(&mut processed_data);
                        }

                        // 降采样到 16kHz（Whisper 要求）
                        let buffer_data: Vec<f32> = if downsample_ratio > 1 {
                            processed_data
                                .chunks(downsample_ratio as usize)
                                .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
                                .collect()
                        } else {
                            processed_data.clone()
                        };

                        // 将降采样后的音频数据存入缓冲区
                        buffer.push(&buffer_data);

                        // 限频发送电平值（每 100ms 一次，避免 IPC 瓶颈）
                        {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            if now >= last_emit.load(Ordering::Relaxed) + 100 {
                                last_emit.store(now, Ordering::Relaxed);
                                let rms = (buffer_data.iter().map(|&x| x * x).sum::<f32>()
                                    / buffer_data.len().max(1) as f32).sqrt();
                                let _ = app_handle.emit("audio_data", serde_json::json!({ "level": rms }));
                            }
                        }
                    },
                    move |err| {
                        eprintln!("音频流错误: {}", err);
                    },
                    None,
                )
                .map_err(|e| format!("创建音频流失败: {}", e))?;

            stream
                .play()
                .map_err(|e| format!("播放音频流失败: {}", e))?;
            stream_slot.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(stream);
        }
        SampleFormat::I16 => {
            let last_emit = last_emit_ms.clone();
            let stream = device
                .build_input_stream(
                    &config.into(),
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        // 检查是否仍在捕获
                        let capturing = is_capturing_clone.lock().unwrap_or_else(|e| e.into_inner());
                        if !*capturing {
                            return;
                        }
                        drop(capturing);

                        // 转换为 f32
                        let f32_raw: Vec<f32> =
                            data.iter().map(|&s| s as f32 / 32768.0).collect();

                        // 多通道转单声道
                        let mut f32_data: Vec<f32> = if channels > 1 {
                            f32_raw.chunks(channels as usize)
                                .map(|ch| ch.iter().sum::<f32>() / ch.len() as f32)
                                .collect()
                        } else {
                            f32_raw
                        };

                        // 处理音频数据
                        {
                            let mut proc = processor.lock().unwrap_or_else(|e| e.into_inner());
                            proc.process(&mut f32_data);
                        }

                        // 降采样到 16kHz（Whisper 要求）
                        let buffer_data: Vec<f32> = if downsample_ratio > 1 {
                            f32_data
                                .chunks(downsample_ratio as usize)
                                .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
                                .collect()
                        } else {
                            f32_data.clone()
                        };

                        // 将降采样后的音频数据存入缓冲区
                        buffer.push(&buffer_data);

                        // 限频发送电平值（每 100ms 一次，避免 IPC 瓶颈）
                        {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            if now >= last_emit.load(Ordering::Relaxed) + 100 {
                                last_emit.store(now, Ordering::Relaxed);
                                let rms = (buffer_data.iter().map(|&x| x * x).sum::<f32>()
                                    / buffer_data.len().max(1) as f32).sqrt();
                                let _ = app_handle.emit("audio_data", serde_json::json!({ "level": rms }));
                            }
                        }
                    },
                    move |err| {
                        eprintln!("音频流错误: {}", err);
                    },
                    None,
                )
                .map_err(|e| format!("创建音频流失败: {}", e))?;

            stream
                .play()
                .map_err(|e| format!("播放音频流失败: {}", e))?;
            stream_slot.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(stream);
        }
        SampleFormat::U16 => {
            let last_emit = last_emit_ms.clone();
            let stream = device
                .build_input_stream(
                    &config.into(),
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        // 检查是否仍在捕获
                        let capturing = is_capturing_clone.lock().unwrap_or_else(|e| e.into_inner());
                        if !*capturing {
                            return;
                        }
                        drop(capturing);

                        // 转换为 f32
                        let f32_raw: Vec<f32> = data
                            .iter()
                            .map(|&s| (s as f32 - 32768.0) / 32768.0)
                            .collect();

                        // 多通道转单声道
                        let mut f32_data: Vec<f32> = if channels > 1 {
                            f32_raw.chunks(channels as usize)
                                .map(|ch| ch.iter().sum::<f32>() / ch.len() as f32)
                                .collect()
                        } else {
                            f32_raw
                        };

                        // 处理音频数据
                        {
                            let mut proc = processor.lock().unwrap_or_else(|e| e.into_inner());
                            proc.process(&mut f32_data);
                        }

                        // 降采样到 16kHz（Whisper 要求）
                        let buffer_data: Vec<f32> = if downsample_ratio > 1 {
                            f32_data
                                .chunks(downsample_ratio as usize)
                                .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
                                .collect()
                        } else {
                            f32_data.clone()
                        };

                        // 将降采样后的音频数据存入缓冲区
                        buffer.push(&buffer_data);

                        // 限频发送电平值（每 100ms 一次，避免 IPC 瓶颈）
                        {
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            if now >= last_emit.load(Ordering::Relaxed) + 100 {
                                last_emit.store(now, Ordering::Relaxed);
                                let rms = (buffer_data.iter().map(|&x| x * x).sum::<f32>()
                                    / buffer_data.len().max(1) as f32).sqrt();
                                let _ = app_handle.emit("audio_data", serde_json::json!({ "level": rms }));
                            }
                        }
                    },
                    move |err| {
                        eprintln!("音频流错误: {}", err);
                    },
                    None,
                )
                .map_err(|e| format!("创建音频流失败: {}", e))?;

            stream
                .play()
                .map_err(|e| format!("播放音频流失败: {}", e))?;
            stream_slot.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(stream);
        }
        _ => {
            return Err(format!("不支持的采样格式: {:?}", config.sample_format()));
        }
    }

    println!("[AudioCapture] ✅ 音频捕获启动成功 (设备: {})", device_name);
    Ok(())
}

// 停止音频捕获
#[tauri::command]
pub fn stop_audio_capture(state: tauri::State<'_, AudioCaptureState>) -> Result<(), String> {
    println!("[AudioCapture] 🛑 正在停止音频捕获...");
    let mut is_capturing = state.is_capturing.lock().unwrap_or_else(|e| e.into_inner());
    *is_capturing = false;
    drop(is_capturing);

    // 停止并释放音频流
    let mut stream_guard = state.stream.lock().unwrap_or_else(|e| e.into_inner());
    if stream_guard.0.is_some() {
        stream_guard.0 = None; // drop stream -> cpal 停止音频流
        println!("[AudioCapture] ✅ 音频流已释放");
    }

    println!("[AudioCapture] ✅ 音频捕获已停止");
    Ok(())
}

// 获取音频捕获状态
#[tauri::command]
pub fn get_audio_capture_status(
    state: tauri::State<'_, AudioCaptureState>,
) -> Result<bool, String> {
    let is_capturing = state.is_capturing.lock().unwrap_or_else(|e| e.into_inner());
    Ok(*is_capturing)
}
