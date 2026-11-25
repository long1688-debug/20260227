use crate::distribution_channel::DistributionChannel;
use crate::distribution_types::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// 分发管理器
/// 负责媒体源注册、分发通道生命周期管理、接收端冲突管理、主画面适配及服务端会话状态追踪
pub struct DistributionManager {
    sources: HashMap<String, DistributionSource>,
    channels: HashMap<String, DistributionChannel>,
    receiver_owners: HashMap<String, String>,
    main_desired_targets: Vec<String>,
    max_channels: usize,
}

impl DistributionManager {
    pub fn new() -> Self {
        let mut manager = Self {
            sources: HashMap::new(),
            channels: HashMap::new(),
            receiver_owners: HashMap::new(),
            main_desired_targets: Vec::new(),
            max_channels: DEFAULT_MAX_CHANNELS,
        };

        // 注册主窗口源
        let main_source = DistributionSource {
            id: DISTRIBUTION_MAIN_SOURCE_ID.to_string(),
            name: "主窗口画面".to_string(),
            render_type: "main".to_string(),
            source_type: DistributionSourceType::Main,
        };
        manager.sources.insert(main_source.id.clone(), main_source);

        manager
    }

    /// 注册媒体源
    pub fn register_source(&mut self, source: DistributionSource) -> Result<(), String> {
        if source.id.is_empty() || source.id == DISTRIBUTION_MAIN_SOURCE_ID {
            return Err("无效的媒体源ID".to_string());
        }

        let source_id = source.id.clone();
        self.sources.insert(source_id.clone(), source.clone());

        // 如果通道已存在，更新源信息
        if let Some(channel) = self.channels.get_mut(&source_id) {
            channel.update_source(source);
        }

        log::info!("媒体源已注册: {}", source_id);
        Ok(())
    }

    /// 更新媒体源信息
    pub fn update_source(&mut self, id: &str, name: &str, render_type: &str) -> Result<(), String> {
        let source = self.sources.get_mut(id)
            .ok_or_else(|| format!("媒体源不存在: {}", id))?;

        source.name = name.to_string();
        if !render_type.is_empty() {
            source.render_type = render_type.to_string();
        }

        // 更新通道中的源信息
        if let Some(channel) = self.channels.get_mut(id) {
            channel.update_source(source.clone());
        }

        Ok(())
    }

    /// 注销媒体源
    pub fn unregister_source(&mut self, id: &str) -> Result<(), String> {
        if id.is_empty() || id == DISTRIBUTION_MAIN_SOURCE_ID {
            return Err("无效的媒体源ID".to_string());
        }

        self.stop(id)?;
        self.channels.remove(id);
        self.sources.remove(id);

        log::info!("媒体源已注销: {}", id);
        Ok(())
    }

    /// 获取所有媒体源
    pub fn sources(&self) -> Vec<DistributionSource> {
        let mut result = Vec::new();

        // 主窗口源排在最前面
        if let Some(main_source) = self.sources.get(DISTRIBUTION_MAIN_SOURCE_ID) {
            result.push(main_source.clone());
        }

        // 其他源
        for (id, source) in &self.sources {
            if id != DISTRIBUTION_MAIN_SOURCE_ID {
                result.push(source.clone());
            }
        }

        result
    }

    /// 应用分发目标
    pub fn apply_targets(
        &mut self,
        source_id: &str,
        targets: Vec<String>,
        override_conflicts: bool,
    ) -> Result<(), String> {
        if !self.sources.contains_key(source_id) {
            return Err(format!("画面来源不存在: {}", source_id));
        }

        if targets.is_empty() {
            return self.stop(source_id);
        }

        // 检测冲突
        let conflicts = self.conflicts(source_id, &targets);
        if !conflicts.is_empty() && !override_conflicts {
            return Err("接收端正在由其他画面分发".to_string());
        }

        // 处理冲突：释放被占用的接收端
        for conflict in &conflicts {
            if conflict.current_source_id != DISTRIBUTION_MAIN_SOURCE_ID {
                self.remove_receiver_from_small(&conflict.current_source_id, &conflict.receiver_id);
            }
            self.receiver_owners.insert(conflict.receiver_id.clone(), source_id.to_string());
        }

        // 主窗口分发
        if source_id == DISTRIBUTION_MAIN_SOURCE_ID {
            return self.apply_main_targets(targets);
        }

        // 小窗口分发
        self.apply_small_targets(source_id, targets)
    }

    /// 启动分发
    pub fn start_distribution(&mut self, source_id: &str, targets: Vec<String>) -> Result<(), String> {
        self.apply_targets(source_id, targets, false)
    }

    /// 停止分发
    pub fn stop(&mut self, source_id: &str) -> Result<(), String> {
        if source_id == DISTRIBUTION_MAIN_SOURCE_ID {
            // 停止主窗口分发
            self.main_desired_targets.clear();

            // 释放所有被主窗口占用的接收端
            self.receiver_owners.retain(|_, owner| owner != DISTRIBUTION_MAIN_SOURCE_ID);

            log::info!("主窗口分发已停止");
            return Ok(());
        }

        // 停止小窗口分发
        if let Some(channel) = self.channels.get_mut(source_id) {
            let old_targets = channel.route().targets.clone();
            channel.stop();

            // 释放接收端
            for target in old_targets {
                self.receiver_owners.remove(&target);
            }

            log::info!("小窗口分发已停止: {}", source_id);
        }

        Ok(())
    }

    /// 停止所有分发
    pub fn stop_all(&mut self) {
        for (_, channel) in self.channels.iter_mut() {
            channel.stop();
        }

        self.channels.clear();
        self.receiver_owners.clear();
        self.main_desired_targets.clear();

        log::info!("所有分发已停止");
    }

    /// 推送视频帧
    pub fn push_video_frame(&mut self, source_id: &str, data: &[u8], width: u32, height: u32, stride: u32) -> Result<(), String> {
        let channel = self.channels.get_mut(source_id)
            .ok_or_else(|| format!("分发通道不存在: {}", source_id))?;

        if channel.route().state != DistributionState::Running {
            return Err("分发通道未运行".to_string());
        }

        channel.push_video_frame(data, width, height, stride);
        Ok(())
    }

    /// 推送音频帧
    pub fn push_audio_frame(&mut self, source_id: &str, data: &[u8]) -> Result<(), String> {
        let channel = self.channels.get_mut(source_id)
            .ok_or_else(|| format!("分发通道不存在: {}", source_id))?;

        if channel.route().state != DistributionState::Running {
            return Err("分发通道未运行".to_string());
        }

        channel.push_audio_frame(data);
        Ok(())
    }

    /// 获取路由信息
    pub fn route(&self, source_id: &str) -> DistributionRoute {
        if source_id == DISTRIBUTION_MAIN_SOURCE_ID {
            return DistributionRoute {
                source_id: source_id.to_string(),
                session: self.get_main_session(),
                targets: self.main_desired_targets.clone(),
                state: if self.is_main_running() {
                    DistributionState::Running
                } else {
                    DistributionState::Idle
                },
                start_clock: 0,
                error: String::new(),
                has_audio: false,
                encoder: String::new(),
                video_packets: 0,
                audio_packets: 0,
            };
        }

        self.channels
            .get(source_id)
            .map(|c| c.route().clone())
            .unwrap_or_else(|| DistributionRoute {
                source_id: source_id.to_string(),
                session: 0,
                targets: Vec::new(),
                state: DistributionState::Idle,
                start_clock: 0,
                error: String::new(),
                has_audio: false,
                encoder: String::new(),
                video_packets: 0,
                audio_packets: 0,
            })
    }

    /// 获取期望目标
    pub fn desired_targets(&self, source_id: &str) -> Vec<String> {
        self.route(source_id).targets
    }

    /// 获取接收端所有者
    pub fn receiver_owner(&self, receiver_id: &str) -> String {
        self.receiver_owners
            .get(receiver_id)
            .cloned()
            .unwrap_or_default()
    }

    /// 获取媒体源名称
    pub fn source_name(&self, source_id: &str) -> String {
        self.sources
            .get(source_id)
            .map(|s| s.name.clone())
            .unwrap_or_default()
    }

    /// 获取运行中的媒体源数量
    pub fn running_source_count(&self) -> usize {
        self.running_small_channel_count() + (if self.is_main_running() { 1 } else { 0 })
    }

    /// 获取分发统计
    pub fn get_stats(&self) -> DistributionStats {
        let mut total_video = 0;
        let mut total_audio = 0;
        let mut active_sessions = 0;

        for channel in self.channels.values() {
            if channel.route().state == DistributionState::Running {
                active_sessions += 1;
            }
            total_video += channel.route().video_packets;
            total_audio += channel.route().audio_packets;
        }

        DistributionStats {
            total_sessions: self.channels.len() as u32,
            active_sessions,
            total_video_packets: total_video,
            total_audio_packets: total_audio,
            running_sources: self.running_source_count(),
        }
    }

    /// 检测冲突
    pub fn conflicts(&self, source_id: &str, targets: &[String]) -> Vec<DistributionConflict> {
        let mut conflicts = Vec::new();

        for receiver in targets {
            if let Some(owner) = self.receiver_owners.get(receiver) {
                if owner != source_id {
                    conflicts.push(DistributionConflict {
                        receiver_id: receiver.clone(),
                        current_source_id: owner.clone(),
                        current_source_name: self.source_name(owner),
                    });
                }
            }
        }

        conflicts
    }

    /// 设置最大通道数
    pub fn set_max_channels(&mut self, max: usize) {
        self.max_channels = max;
    }

    // 私有方法

    fn is_main_running(&self) -> bool {
        !self.main_desired_targets.is_empty()
    }

    fn get_main_session(&self) -> u64 {
        if self.is_main_running() {
            generate_session_id()
        } else {
            0
        }
    }

    fn apply_main_targets(&mut self, targets: Vec<String>) -> Result<(), String> {
        let old_desired = self.main_desired_targets.clone();
        self.main_desired_targets = targets.clone();

        // 释放不再被主窗口占用的接收端
        for old_target in old_desired {
            if !targets.contains(&old_target) {
                if let Some(owner) = self.receiver_owners.get(&old_target) {
                    if owner == DISTRIBUTION_MAIN_SOURCE_ID {
                        self.receiver_owners.remove(&old_target);
                    }
                }
            }
        }

        // 占用新的接收端
        for target in &targets {
            self.receiver_owners.insert(target.clone(), DISTRIBUTION_MAIN_SOURCE_ID.to_string());
        }

        log::info!(
            "主窗口分发目标已更新: targets={}",
            targets.len()
        );

        Ok(())
    }

    fn apply_small_targets(&mut self, source_id: &str, targets: Vec<String>) -> Result<(), String> {
        // 检查通道数限制
        let running_count = self.running_small_channel_count();
        let channel = self.channels.get(source_id);
        let was_running = channel.map(|c| c.route().state == DistributionState::Running).unwrap_or(false);

        if !was_running && running_count >= self.max_channels {
            return Err(format!(
                "已达到最大小窗口分发路数: {}",
                self.max_channels
            ));
        }

        // 获取或创建通道
        let channel = self.channels.entry(source_id.to_string())
            .or_insert_with(|| {
                let source = self.sources.get(source_id)
                    .cloned()
                    .unwrap_or_else(|| DistributionSource {
                        id: source_id.to_string(),
                        name: source_id.to_string(),
                        render_type: String::new(),
                        source_type: DistributionSourceType::SourceWindow,
                    });
                DistributionChannel::new(source)
            });

        // 检查通道数限制（针对已存在但未运行的通道）
        if !was_running && running_count >= self.max_channels {
            return Err(format!(
                "已达到最大小窗口分发路数: {}",
                self.max_channels
            ));
        }

        let old_targets = channel.route().targets.clone();

        // 释放不再被该源占用的接收端
        for old_target in old_targets {
            if !targets.contains(&old_target) {
                if let Some(owner) = self.receiver_owners.get(&old_target) {
                    if owner == source_id {
                        self.receiver_owners.remove(&old_target);
                    }
                }
            }
        }

        // 占用新的接收端
        for target in &targets {
            self.receiver_owners.insert(target.clone(), source_id.to_string());
        }

        // 启动或更新通道
        if channel.route().state == DistributionState::Running {
            channel.update_targets(targets)?;
        } else {
            channel.start(targets)?;
        }

        log::info!(
            "小窗口分发目标已更新: source={}, targets={}",
            source_id,
            channel.route().targets.len()
        );

        Ok(())
    }

    fn remove_receiver_from_small(&mut self, source_id: &str, receiver_id: &str) {
        if let Some(channel) = self.channels.get_mut(source_id) {
            let mut next_targets = channel.route().targets.clone();
            next_targets.retain(|t| t != receiver_id);
            self.receiver_owners.remove(receiver_id);

            if next_targets.is_empty() {
                channel.stop();
            } else {
                let _ = channel.update_targets(next_targets);
            }
        }
    }

    fn running_small_channel_count(&self) -> usize {
        self.channels.values()
            .filter(|c| c.route().state == DistributionState::Running)
            .count()
    }
}

impl Default for DistributionManager {
    fn default() -> Self {
        Self::new()
    }
}
