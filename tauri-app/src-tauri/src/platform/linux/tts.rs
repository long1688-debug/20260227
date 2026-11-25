//! Linux TTS 引擎
//!
//! 使用 speech-dispatcher 或 espeak 实现 TTS（待实现）。

use crate::platform::tts::{TtsEngine, VoiceConfig};

pub struct LinuxTtsEngine;

impl LinuxTtsEngine {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LinuxTtsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TtsEngine for LinuxTtsEngine {
    fn list_voices(&self) -> Result<Vec<VoiceConfig>, String> {
        // TODO: 调用 spd-say --list-voices 或类似命令
        Ok(vec![])
    }

    fn set_voice(&mut self, _voice_name: &str) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn set_rate(&mut self, _rate: f32) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn set_pitch(&mut self, _pitch: f32) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn set_volume(&mut self, _volume: f32) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn speak(&self, _text: &str) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn stop(&self) -> Result<(), String> {
        Ok(())
    }

    fn pause(&self) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn resume(&self) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }

    fn synthesize_to_file(&self, _text: &str, _path: &str) -> Result<(), String> {
        Err("Linux TTS 尚未实现".to_string())
    }
}
