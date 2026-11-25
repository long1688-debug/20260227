use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// 媒体源类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DistributionSourceType {
    Main,         // 主窗口
    SourceWindow, // 源窗口
}

/// 分发状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DistributionState {
    Idle,     // 空闲
    Starting, // 启动中
    Running,  // 运行中
    Stopping, // 停止中
    Error,    // 错误
}

/// 媒体源信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionSource {
    pub id: String,
    pub name: String,
    pub render_type: String,
    pub source_type: DistributionSourceType,
}

/// 分发路由信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionRoute {
    pub source_id: String,
    pub session: u64,
    pub targets: Vec<String>,
    pub state: DistributionState,
    pub start_clock: u64,
    pub error: String,
    pub has_audio: bool,
    pub encoder: String,
    pub video_packets: u64,
    pub audio_packets: u64,
}

/// 分发冲突信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionConflict {
    pub receiver_id: String,
    pub current_source_id: String,
    pub current_source_name: String,
}

/// 服务端会话信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionSession {
    pub session: u64,
    pub source_dev_id: String,
    pub source_id: String,
    pub source_type: String,
    pub title: String,
    pub targets: Vec<String>,
    pub start_clock: u64,
    pub media_started: bool,
    pub distribution: bool,
    pub video_packets: u64,
    pub audio_packets: u64,
}

/// 分发统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionStats {
    pub total_sessions: u32,
    pub active_sessions: u32,
    pub total_video_packets: u64,
    pub total_audio_packets: u64,
    pub running_sources: usize,
}

/// 生成唯一会话ID
pub fn generate_session_id() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

/// 主窗口源ID
pub const DISTRIBUTION_MAIN_SOURCE_ID: &str = "distribution-main";

/// 默认最大分发通道数
pub const DEFAULT_MAX_CHANNELS: usize = 3;

/// 默认分发分辨率
pub const DEFAULT_DISTRIBUTION_WIDTH: u32 = 1280;
pub const DEFAULT_DISTRIBUTION_HEIGHT: u32 = 720;

/// 默认分发帧率
pub const DEFAULT_DISTRIBUTION_FPS: u32 = 15;

/// 默认分发码率（bps）
pub const DEFAULT_DISTRIBUTION_BITRATE: u32 = 2_000_000;
