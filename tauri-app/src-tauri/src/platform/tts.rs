//! 文本转语音 (TTS) 模块
//!
//! 提供跨平台的 TTS 功能。

use serde::{Deserialize, Serialize};

/// TTS 语音配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceConfig {
    /// 语音名称
    pub name: String,
    /// 语言
    pub language: String,
    /// 性别 (male/female)
    pub gender: String,
}

/// TTS 引擎 trait
pub trait TtsEngine: Send {
    /// 获取可用语音列表
    fn list_voices(&self) -> Result<Vec<VoiceConfig>, String>;

    /// 设置语音
    fn set_voice(&mut self, voice_name: &str) -> Result<(), String>;

    /// 设置语速 (0.1 - 2.0)
    fn set_rate(&mut self, rate: f32) -> Result<(), String>;

    /// 设置音调 (0.5 - 2.0)
    fn set_pitch(&mut self, pitch: f32) -> Result<(), String>;

    /// 设置音量 (0.0 - 1.0)
    fn set_volume(&mut self, volume: f32) -> Result<(), String>;

    /// 朗读文本
    fn speak(&self, text: &str) -> Result<(), String>;

    /// 停止朗读
    fn stop(&self) -> Result<(), String>;

    /// 暂停朗读
    fn pause(&self) -> Result<(), String>;

    /// 恢复朗读
    fn resume(&self) -> Result<(), String>;

    /// 合成语音到文件
    fn synthesize_to_file(&self, text: &str, path: &str) -> Result<(), String>;
}

/// 创建平台特定的 TTS 引擎
pub fn create_tts_engine() -> Box<dyn TtsEngine> {
    #[cfg(target_os = "windows")]
    {
        Box::new(super::windows::tts::WindowsTtsEngine::new())
    }

    #[cfg(target_os = "linux")]
    {
        // Linux 可使用 speech-dispatcher 或 espeak
        Box::new(super::linux::tts::LinuxTtsEngine::new())
    }

    #[cfg(target_os = "macos")]
    {
        Box::new(super::macos::tts::MacosTtsEngine::new())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Box::new(NullTtsEngine)
    }
}

/// 空实现
pub struct NullTtsEngine;

impl TtsEngine for NullTtsEngine {
    fn list_voices(&self) -> Result<Vec<VoiceConfig>, String> {
        Ok(vec![])
    }

    fn set_voice(&mut self, _voice_name: &str) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn set_rate(&mut self, _rate: f32) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn set_pitch(&mut self, _pitch: f32) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn set_volume(&mut self, _volume: f32) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn speak(&self, _text: &str) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn stop(&self) -> Result<(), String> {
        Ok(())
    }

    fn pause(&self) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn resume(&self) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }

    fn synthesize_to_file(&self, _text: &str, _path: &str) -> Result<(), String> {
        Err("TTS 不支持".to_string())
    }
}
