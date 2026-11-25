use crate::distribution_types::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// 分发通道
/// 负责单个媒体源的编码、会话管理和帧推送
pub struct DistributionChannel {
    source: DistributionSource,
    route: DistributionRoute,
    sessions: HashMap<u64, DistributionSession>,
    accepting_frames: bool,
    last_video_clock: u64,
}

impl DistributionChannel {
    pub fn new(source: DistributionSource) -> Self {
        Self {
            route: DistributionRoute {
                source_id: source.id.clone(),
                session: 0,
                targets: Vec::new(),
                state: DistributionState::Idle,
                start_clock: 0,
                error: String::new(),
                has_audio: false,
                encoder: String::new(),
                video_packets: 0,
                audio_packets: 0,
            },
            source,
            sessions: HashMap::new(),
            accepting_frames: false,
            last_video_clock: 0,
        }
    }

    /// 获取当前路由信息
    pub fn route(&self) -> &DistributionRoute {
        &self.route
    }

    /// 获取媒体源信息
    pub fn source(&self) -> &DistributionSource {
        &self.source
    }

    /// 更新媒体源信息
    pub fn update_source(&mut self, source: DistributionSource) {
        self.source = source;
    }

    /// 启动分发通道
    pub fn start(&mut self, targets: Vec<String>) -> Result<(), String> {
        if targets.is_empty() {
            return Err("请选择接收端".to_string());
        }

        if self.route.state == DistributionState::Running {
            return self.update_targets(targets);
        }

        self.route.state = DistributionState::Starting;
        self.route.error.clear();
        self.route.session = generate_session_id();

        if self.route.session == 0 {
            self.route.state = DistributionState::Error;
            self.route.error = "无法创建分发 session".to_string();
            return Err(self.route.error.clone());
        }

        // 创建会话
        let session = DistributionSession {
            session: self.route.session,
            source_dev_id: String::new(),
            source_id: self.source.id.clone(),
            source_type: self.source.render_type.clone(),
            title: self.source.name.clone(),
            targets: targets.clone(),
            start_clock: get_current_time_ms(),
            media_started: false,
            distribution: true,
            video_packets: 0,
            audio_packets: 0,
        };

        self.sessions.insert(self.route.session, session);
        self.route.targets = targets.clone();
        self.route.start_clock = get_current_time_ms();
        self.accepting_frames = true;
        self.route.state = DistributionState::Running;

        log::info!(
            "分发通道已启动: source={}, session={}, targets={}",
            self.source.id,
            self.route.session,
            targets.len()
        );

        Ok(())
    }

    /// 更新分发目标
    pub fn update_targets(&mut self, targets: Vec<String>) -> Result<(), String> {
        if targets.is_empty() {
            self.stop();
            return Ok(());
        }

        if self.route.state != DistributionState::Running {
            return Err("分发通道未运行".to_string());
        }

        // 计算新增和移除的目标
        let mut removed = Vec::new();
        let mut added = Vec::new();

        for old_target in &self.route.targets {
            if !targets.contains(old_target) {
                removed.push(old_target.clone());
            }
        }

        for target in &targets {
            if !self.route.targets.contains(target) {
                added.push(target.clone());
            }
        }

        // 更新会话中的目标列表
        if let Some(session) = self.sessions.get_mut(&self.route.session) {
            session.targets = targets.clone();
        }

        self.route.targets = targets.clone();

        log::info!(
            "分发目标已更新: source={}, added={}, removed={}",
            self.source.id,
            added.len(),
            removed.len()
        );

        Ok(())
    }

    /// 停止分发通道
    pub fn stop(&mut self) {
        if self.route.state == DistributionState::Idle || self.route.state == DistributionState::Stopping {
            return;
        }

        self.route.state = DistributionState::Stopping;
        self.accepting_frames = false;

        // 停止所有会话
        for (session_id, session) in self.sessions.iter_mut() {
            session.media_started = false;
            log::info!(
                "会话已停止: session={}, video_packets={}, audio_packets={}",
                session_id,
                session.video_packets,
                session.audio_packets
            );
        }

        self.route.session = 0;
        self.route.targets.clear();
        self.route.start_clock = 0;
        self.route.state = DistributionState::Idle;
        self.route.error.clear();
        self.route.has_audio = false;
        self.last_video_clock = 0;

        log::info!("分发通道已停止: source={}", self.source.id);
    }

    /// 推送视频帧
    pub fn push_video_frame(&mut self, data: &[u8], width: u32, height: u32, stride: u32) {
        if !self.accepting_frames || data.is_empty() {
            return;
        }

        // 帧率控制
        let fps = 15; // 默认帧率
        let now = get_current_time_ms();
        if fps > 0 && self.last_video_clock != 0 && now - self.last_video_clock < 1000 / fps as u64 {
            return;
        }
        self.last_video_clock = now;

        // 更新会话统计
        if let Some(session) = self.sessions.get_mut(&self.route.session) {
            session.video_packets += 1;
            self.route.video_packets += 1;
        }
    }

    /// 推送音频帧
    pub fn push_audio_frame(&mut self, data: &[u8]) {
        if !self.accepting_frames || data.is_empty() {
            return;
        }

        // 更新会话统计
        if let Some(session) = self.sessions.get_mut(&self.route.session) {
            session.audio_packets += 1;
            self.route.audio_packets += 1;
        }
    }

    /// 获取会话信息
    pub fn get_session(&self, session_id: u64) -> Option<&DistributionSession> {
        self.sessions.get(&session_id)
    }

    /// 获取所有会话
    pub fn get_all_sessions(&self) -> Vec<&DistributionSession> {
        self.sessions.values().collect()
    }

    /// 获取分发统计
    pub fn get_stats(&self) -> DistributionStats {
        let mut total_video = 0;
        let mut total_audio = 0;

        for session in self.sessions.values() {
            total_video += session.video_packets;
            total_audio += session.audio_packets;
        }

        DistributionStats {
            total_sessions: self.sessions.len() as u32,
            active_sessions: if self.route.state == DistributionState::Running { 1 } else { 0 },
            total_video_packets: total_video,
            total_audio_packets: total_audio,
            running_sources: if self.route.state == DistributionState::Running { 1 } else { 0 },
        }
    }
}

impl Default for DistributionChannel {
    fn default() -> Self {
        Self::new(DistributionSource {
            id: String::new(),
            name: String::new(),
            render_type: String::new(),
            source_type: DistributionSourceType::SourceWindow,
        })
    }
}

/// 获取当前时间（毫秒）
fn get_current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
