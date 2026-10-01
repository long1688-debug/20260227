// ============================================================================
// 移动操控会话状态机（重写版 P1）
//
// 服务端是**唯一权威**：状态只在这里流转，两端都从服务端状态派生显示内容。
// 这一条直接针对 P0 查出的根因——旧实现里手机单方面推一条 fire-and-forget
// 的文本消息，丢了教师端就永久僵在投屏画面上，只能靠「N 秒无帧」启发式猜。
//
//   Idle ──握手──► Pulling ──Ack+首帧──► Streaming
//     ▲                │                    │
//     │            握手超时/断开          StopPull / 超时无帧 / 断开
//     │                ▼                    ▼
//     └──────────── Stopping ◄──────────────┘
//
// 本模块纯逻辑、无 I/O，时间由调用方通过 tick(now) 注入，便于单测。
// ============================================================================

use crate::mc_protocol::{ClientHello, DownlinkParams};
use std::time::Duration;

/// 回传种类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Camera,
    Screen,
}

impl StreamKind {
    pub fn as_str(self) -> &'static str {
        match self {
            StreamKind::Camera => "camera",
            StreamKind::Screen => "screen",
        }
    }
}

/// 会话状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    /// 无客户端
    Idle,
    /// 已连上，等客户端能力；或已发 StartPull，等 Ack
    Pulling,
    /// 媒体正在流动
    Streaming {
        kind: StreamKind,
        downlink: DownlinkParams,
    },
    /// 正在收尾，等 StopPullAck 或释放资源
    Stopping {
        reason: String,
    },
}

impl SessionState {
    pub fn name(&self) -> &'static str {
        match self {
            SessionState::Idle => "Idle",
            SessionState::Pulling => "Pulling",
            SessionState::Streaming { .. } => "Streaming",
            SessionState::Stopping { .. } => "Stopping",
        }
    }

    /// 当前是否处于「应在教师端显示手机画面」的状态
    pub fn is_casting(&self) -> bool {
        matches!(self, SessionState::Streaming { .. })
    }
}

/// 超时参数
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// 等 ClientHello 的超时
    pub hello_timeout: Duration,
    /// 等 StartPullAck 的超时
    pub ack_timeout: Duration,
    /// Streaming 状态下「多久没收到任何数据」判为断链（≈3 个心跳）
    pub heartbeat_timeout: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            hello_timeout: Duration::from_secs(5),
            ack_timeout: Duration::from_secs(5),
            heartbeat_timeout: Duration::from_secs(10),
        }
    }
}

/// 状态机要产出的动作，由调用方（I/O 层）执行
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// 回 ClientAck（携带协商后的下行参数）
    SendClientAck {
        accepted: bool,
        downlink: DownlinkParams,
        reason: Option<String>,
    },
    /// 下发 StartPull
    SendStartPull {
        kind: StreamKind,
        downlink: DownlinkParams,
    },
    /// 下发 StopPull
    SendStopPull { reason: String },
    /// 打开教师端投屏显示层（原生窗口）
    OpenDisplay,
    /// 关闭教师端投屏显示层，回主界面
    CloseDisplay,
    /// 释放会话（清状态、回 Idle）
    ReleaseSession,
}

/// 会话状态机
pub struct SessionMachine {
    state: SessionState,
    timeouts: Timeouts,
    /// 客户端能力（握手后有效）
    hello: Option<ClientHello>,
    /// 最近一次收到任何数据的时间
    last_rx_at: Option<std::time::Instant>,
    /// Streaming 状态下最近一次收到**媒体**的时间
    last_media_at: Option<std::time::Instant>,
    /// 进入当前状态的时间
    state_since: std::time::Instant,
    /// 协商出的下行参数
    downlink: Option<DownlinkParams>,
    /// request_pull 暂存「这次要拉什么」，供 on_start_pull_ack 进入 Streaming 时使用
    pending_kind: Option<StreamKind>,
    /// 统计
    pub frames_rx: u64,
    pub frames_dropped: u64,
}

impl SessionMachine {
    pub fn new(now: std::time::Instant) -> Self {
        Self {
            state: SessionState::Idle,
            timeouts: Timeouts::default(),
            hello: None,
            last_rx_at: None,
            last_media_at: None,
            state_since: now,
            downlink: None,
            pending_kind: None,
            frames_rx: 0,
            frames_dropped: 0,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    pub fn downlink(&self) -> Option<DownlinkParams> {
        self.downlink
    }

    // -- 事件 -------------------------------------------------------------

    /// 收到 TCP 连接建立（尚未收到 ClientHello）
    pub fn on_connected(&mut self, now: std::time::Instant) {
        self.state = SessionState::Pulling;
        self.state_since = now;
        self.last_rx_at = Some(now);
    }

    /// 收到 ClientHello：校验能力、协商下行参数
    pub fn on_client_hello(
        &mut self,
        hello: ClientHello,
        src_w: u32,
        src_h: u32,
        now: std::time::Instant,
    ) -> Vec<Action> {
        self.hello = Some(hello);
        self.last_rx_at = Some(now);

        // 至少要支持一种回传，否则拒绝
        if !hello.supports_camera && !hello.supports_screen {
            self.state = SessionState::Idle;
            self.state_since = now;
            return vec![Action::SendClientAck {
                accepted: false,
                downlink: DownlinkParams {
                    width: 0,
                    height: 0,
                    fps: 0,
                    bitrate_bps: 0,
                },
                reason: Some("客户端不支持任何回传类型".into()),
            }];
        }

        let downlink = DownlinkParams::negotiate(src_w, src_h, &hello);
        self.downlink = Some(downlink);
        self.state = SessionState::Pulling;
        self.state_since = now;

        vec![Action::SendClientAck {
            accepted: true,
            downlink,
            reason: None,
        }]
    }

    /// 服务端决定开始拉流（用户点了摄像直播 / 桌面投屏）
    pub fn request_pull(
        &mut self,
        kind: StreamKind,
        now: std::time::Instant,
    ) -> Result<Vec<Action>, String> {
        // 能力校验：不能推客户端不支持的类型
        if let Some(h) = &self.hello {
            let ok = match kind {
                StreamKind::Camera => h.supports_camera,
                StreamKind::Screen => h.supports_screen,
            };
            if !ok {
                return Err(format!("客户端不支持 {} 回传", kind.as_str()));
            }
        } else {
            return Err("客户端尚未握手".into());
        }

        let downlink = self
            .downlink
            .ok_or_else(|| "下行参数尚未协商".to_string())?;

        // 互斥：切kind 时先停掉正在跑的
        let mut actions = Vec::new();
        if self.state.is_casting() {
            self.state = SessionState::Stopping {
                reason: "切换回传类型".into(),
            };
            actions.push(Action::SendStopPull {
                reason: "切换回传类型".into(),
            });
            actions.push(Action::CloseDisplay);
        }

        self.state = SessionState::Pulling;
        self.state_since = now;
        self.last_rx_at = Some(now);
        self.pending_kind = Some(kind);
        actions.push(Action::SendStartPull { kind, downlink });
        Ok(actions)
    }

    /// 收到 StartPullAck
    pub fn on_start_pull_ack(&mut self, now: std::time::Instant) -> Vec<Action> {
        let downlink = match self.downlink {
            Some(d) => d,
            None => return Vec::new(),
        };
        // Pulling 状态下收到 Ack 才进入 Streaming；Streaming 下的重复 Ack 忽略
        match self.state {
            SessionState::Pulling => {
                // 种类来自最近一次 request_pull，这里用 pending_kind 传递
                let kind = self.pending_kind.take().unwrap_or(StreamKind::Camera);
                self.state = SessionState::Streaming { kind, downlink };
                self.state_since = now;
                self.last_media_at = Some(now);
                vec![Action::OpenDisplay]
            }
            _ => Vec::new(),
        }
    }

    /// 收到上行媒体帧
    pub fn on_media_frame(&mut self, now: std::time::Instant) {
        self.last_rx_at = Some(now);
        self.last_media_at = Some(now);
        self.frames_rx += 1;
    }

    /// 收到任意数据（心跳 / Ack / 输入事件都算存活）
    pub fn on_any_data(&mut self, now: std::time::Instant) {
        self.last_rx_at = Some(now);
    }

    /// 服务端决定停止（用户点了停止，或切换到控制模式）
    pub fn request_stop(&mut self, reason: &str, now: std::time::Instant) -> Vec<Action> {
        if !matches!(
            self.state,
            SessionState::Streaming { .. } | SessionState::Pulling
        ) {
            return Vec::new();
        }
        self.state = SessionState::Stopping {
            reason: reason.to_string(),
        };
        self.state_since = now;
        vec![
            Action::SendStopPull {
                reason: reason.to_string(),
            },
            Action::CloseDisplay,
        ]
    }

    /// 收到 StopPullAck
    pub fn on_stop_pull_ack(&mut self, now: std::time::Instant) -> Vec<Action> {
        if matches!(self.state, SessionState::Stopping { .. }) {
            self.state = SessionState::Idle;
            self.state_since = now;
            return vec![Action::ReleaseSession];
        }
        Vec::new()
    }

    /// 连接断开
    pub fn on_disconnected(&mut self, now: std::time::Instant) -> Vec<Action> {
        let was_casting = self.state.is_casting();
        self.state = SessionState::Idle;
        self.state_since = now;
        self.hello = None;
        self.last_rx_at = None;
        self.last_media_at = None;
        self.downlink = None;
        if was_casting {
            vec![Action::CloseDisplay, Action::ReleaseSession]
        } else {
            vec![Action::ReleaseSession]
        }
    }

    /// 周期性驱动：处理各类超时。调用方负责按 HEARTBEAT_INTERVAL 频率调用。
    pub fn tick(&mut self, now: std::time::Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        match self.state.clone() {
            SessionState::Pulling => {
                let elapsed = now.saturating_duration_since(self.state_since);
                if elapsed > self.timeouts.ack_timeout {
                    actions.push(Action::SendStopPull {
                        reason: "启动回传超时".into(),
                    });
                    self.state = SessionState::Idle;
                    self.state_since = now;
                    actions.push(Action::ReleaseSession);
                }
            }
            SessionState::Streaming { .. } => {
                let last_rx = self.last_rx_at.unwrap_or(self.state_since);
                if now.saturating_duration_since(last_rx) > self.timeouts.heartbeat_timeout {
                    // 心跳超时：断链。这条是旧实现最缺的东西——
                    // 旧版没有看门狗，卡住后既不恢复也不上报。
                    actions.push(Action::CloseDisplay);
                    actions.push(Action::ReleaseSession);
                    self.state = SessionState::Idle;
                    self.state_since = now;
                    self.hello = None;
                    self.last_media_at = None;
                    self.downlink = None;
                }
            }
            _ => {}
        }
        actions
    }

    /// 记录一次丢弃（背压丢帧），仅统计
    pub fn note_drop(&mut self) {
        self.frames_dropped += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn hello(camera: bool, screen: bool, w: u32, h: u32, landscape: bool) -> ClientHello {
        ClientHello {
            device_id: 1,
            supports_camera: camera,
            supports_screen: screen,
            supports_audio: true,
            supports_hevc: false,
            screen_width: w,
            screen_height: h,
            screen_density: 480,
            landscape,
        }
    }

    fn streaming(m: &mut SessionMachine, kind: StreamKind) {
        let t0 = Instant::now();
        m.on_connected(t0);
        m.on_client_hello(hello(true, true, 2400, 1080, true), 1920, 1080, t0);
        m.request_pull(kind, t0).unwrap();
        m.on_start_pull_ack(t0);
    }

    #[test]
    fn 完整流程_idle到streaming再回idle() {
        let mut m = SessionMachine::new(Instant::now());
        assert_eq!(m.state().name(), "Idle");

        streaming(&mut m, StreamKind::Camera);
        assert_eq!(m.state().name(), "Streaming");
        assert!(m.state().is_casting());

        let now = Instant::now();
        let acts = m.request_stop("用户停止", now);
        assert!(acts.contains(&Action::SendStopPull {
            reason: "用户停止".into()
        }));
        assert!(acts.contains(&Action::CloseDisplay));
        assert_eq!(m.state().name(), "Stopping");

        let acts = m.on_stop_pull_ack(now);
        assert!(acts.contains(&Action::ReleaseSession));
        assert_eq!(m.state().name(), "Idle");
        assert!(!m.state().is_casting());
    }

    #[test]
    fn 握手必须回clientack并带上协商后的下行参数() {
        let mut m = SessionMachine::new(Instant::now());
        let now = Instant::now();
        m.on_connected(now);
        let acts = m.on_client_hello(hello(true, true, 2400, 1080, true), 1920, 1080, now);
        assert_eq!(acts.len(), 1);
        match &acts[0] {
            Action::SendClientAck {
                accepted,
                downlink,
                reason,
            } => {
                assert!(accepted);
                assert!(reason.is_none());
                assert_eq!(downlink.width, 1920);
                assert_eq!(downlink.height, 1080);
            }
            other => panic!("期望 SendClientAck，实际 {:?}", other),
        }
    }

    #[test]
    fn 客户端不支持任何回传要拒绝() {
        let mut m = SessionMachine::new(Instant::now());
        let now = Instant::now();
        m.on_connected(now);
        let acts = m.on_client_hello(hello(false, false, 2400, 1080, true), 1920, 1080, now);
        match &acts[0] {
            Action::SendClientAck {
                accepted, reason, ..
            } => {
                assert!(!accepted);
                assert!(reason.is_some());
            }
            other => panic!("期望 SendClientAck，实际 {:?}", other),
        }
        assert_eq!(m.state().name(), "Idle");
    }

    #[test]
    fn 推送客户端不支持的类型要被拒() {
        let mut m = SessionMachine::new(Instant::now());
        let now = Instant::now();
        m.on_connected(now);
        m.on_client_hello(hello(true, false, 2400, 1080, true), 1920, 1080, now);
        let err = m.request_pull(StreamKind::Screen, now).unwrap_err();
        assert!(err.contains("screen"));
        assert!(m.request_pull(StreamKind::Camera, now).is_ok());
    }

    #[test]
    fn 三态互斥_切换回传类型要先停旧的() {
        let mut m = SessionMachine::new(Instant::now());
        streaming(&mut m, StreamKind::Camera);
        let now = Instant::now();
        let acts = m.request_pull(StreamKind::Screen, now).unwrap();
        assert!(acts.contains(&Action::SendStopPull {
            reason: "切换回传类型".into()
        }));
        assert!(acts.contains(&Action::CloseDisplay));
        assert!(acts
            .iter()
            .any(|a| matches!(a, Action::SendStartPull { kind: StreamKind::Screen, .. })));
    }

    #[test]
    fn 心跳超时必须自动断链回idle并关显示() {
        let mut m = SessionMachine::new(Instant::now());
        streaming(&mut m, StreamKind::Screen);
        assert!(m.state().is_casting());

        // 模拟 11 秒没有任何数据
        let later = Instant::now() + Duration::from_secs(11);
        let acts = m.tick(later);
        assert!(acts.contains(&Action::CloseDisplay));
        assert!(acts.contains(&Action::ReleaseSession));
        assert_eq!(m.state().name(), "Idle");
    }

    #[test]
    fn 有心跳就不算超时() {
        let mut m = SessionMachine::new(Instant::now());
        streaming(&mut m, StreamKind::Camera);
        let mut t = Instant::now();
        for _ in 0..6 {
            t += Duration::from_secs(3);
            m.on_any_data(t);
            assert!(m.tick(t).is_empty(), "有心跳时不该断链");
        }
        assert_eq!(m.state().name(), "Streaming");
    }

    #[test]
    fn ack超时回到idle() {
        let mut m = SessionMachine::new(Instant::now());
        let now = Instant::now();
        m.on_connected(now);
        m.on_client_hello(hello(true, true, 2400, 1080, true), 1920, 1080, now);
        m.request_pull(StreamKind::Camera, now).unwrap();
        assert_eq!(m.state().name(), "Pulling");

        let later = now + Duration::from_secs(6);
        let acts = m.tick(later);
        assert!(acts.iter().any(|a| matches!(a, Action::ReleaseSession)));
        assert_eq!(m.state().name(), "Idle");
    }

    #[test]
    fn 断开连接要关显示并清协商状态() {
        let mut m = SessionMachine::new(Instant::now());
        streaming(&mut m, StreamKind::Camera);
        assert!(m.downlink().is_some());
        let acts = m.on_disconnected(Instant::now());
        assert!(acts.contains(&Action::CloseDisplay));
        assert_eq!(m.state().name(), "Idle");
        assert!(m.downlink().is_none(), "断开后必须清掉协商参数");
    }

    #[test]
    fn 控制模式下停止是无操作() {
        let mut m = SessionMachine::new(Instant::now());
        let acts = m.request_stop("停止", Instant::now());
        assert!(acts.is_empty(), "本来就没在推，不该发 StopPull");
        assert_eq!(m.state().name(), "Idle");
    }

    #[test]
    fn 媒体帧计数正确() {
        let mut m = SessionMachine::new(Instant::now());
        streaming(&mut m, StreamKind::Screen);
        let now = Instant::now();
        for _ in 0..35 {
            m.on_media_frame(now);
        }
        assert_eq!(m.frames_rx, 35);
        m.note_drop();
        m.note_drop();
        assert_eq!(m.frames_dropped, 2);
    }
}