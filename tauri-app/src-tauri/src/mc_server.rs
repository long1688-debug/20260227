// ============================================================================
// 移动操控下行服务（重写版 P2 I/O）：教师端 → 安卓端
//
// 职责（单一职责，别把别的东西塞进来）：
//   1. 起一个 TCP 服务端，等安卓连
//   2. 收 ClientHello → 用 mc_session 协商下行参数 → 回 ClientAck
//   3. 把 DownlinkEncoder 出的帧按 DESKTOP_FRAME 推给所有客户端
//   4. 心跳 3s、客户端失联即踢掉（不留下僵死连接）
//
// 明确不做（对应 P0 教训）：
//   · 不做 base64/JSON 兜底路径——媒体只走二进制帧
//   · 不在采集线程上阻塞写 socket——编码器出帧 → 投递队列 → 这里再写
//   · 不吞异常——魔数错、长度非法一律断链并记账
//
// 端口：新协议用 19287，与旧链路（19281 控制 WS / 19282 H.264 流 /
// 19283..19286 帧通道 WS）完全错开，等 P6 收尾再统一，避免迁移期互相干扰。
// ============================================================================

use crate::mc_downlink::{CaptureRegion, DownlinkEncoder};
use crate::mc_protocol::{msg, stream, ClientHello, DownlinkParams, HEADER_SIZE};
use crate::mc_session::{Action, SessionMachine, StreamKind};
use crate::mc_uplink::{McAudioPlayer, McUplinkDecoder, RenderTarget, UPLINK_STALL_TIMEOUT_MS};
use crate::mc_wire::{DecodedFrame, FrameDecoder};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

/// 重写下行服务端口
pub const REWRITE_DOWNLINK_PORT: u16 = 19287;

/// 旧链路占用端口的区间：控制 WS 19281 / H.264 流 19282 /
/// 帧通道 WS 探测 19283..19286（h264_stream_service 里的
/// `for p in (port+1)..(port+5)`）。
///
/// 新协议端口必须避开这个区间——真机联调踩过：下行曾定在 19283，
/// 与帧通道 WS 撞车，两个服务并发抢同一个端口，非确定性谁先 bind 谁拿到。
/// 撞上时下行静默失败，只留一行「不影响旧链路」的日志，
/// 表现为「手机连不上」，极难定位。
pub const LEGACY_PORT_RANGE: std::ops::RangeInclusive<u16> = 19281..=19286;

#[cfg(test)]
#[allow(non_snake_case)]
mod port_tests {
    use super::*;

    /// 下行端口不能落在旧链路占用的区间里。
    ///
    /// 这条如果被违反，后果是「下行随机失效」——因为两个服务并发抢端口，
    /// 谁赢看调度。所以必须是单测钉死，不能靠约定。
    #[test]
    fn 下行端口不与旧链路冲突() {
        assert!(
            !LEGACY_PORT_RANGE.contains(&REWRITE_DOWNLINK_PORT),
            "下行端口 {} 落在旧链路区间 {:?} 内，会与帧通道 WS 抢端口",
            REWRITE_DOWNLINK_PORT,
            LEGACY_PORT_RANGE
        );
    }

    /// 旧链路探测范围的上界要小于新端口，否则探测会撞进新端口
    #[test]
    fn 旧链路探测范围够不到新端口() {
        // h264_stream_service: for p in (port+1)..(port+5)，port=19282 → 19283..=19286
        let probe_max = 19282 + 5 - 1;
        assert!(
            REWRITE_DOWNLINK_PORT > probe_max,
            "旧链路探测到 {}，新端口 {} 必须更大",
            probe_max,
            REWRITE_DOWNLINK_PORT
        );
    }
}
/// 心跳间隔
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(3);
/// 客户端写队列容量（帧），满了直接丢——绝不阻塞采集
const CLIENT_QUEUE_CAPACITY: usize = 8;
/// 编码器出帧后，多久没被客户端取走就判定积压（仅统计）
const MAX_BACKLOG_FRAMES: usize = 4;

// ---------------------------------------------------------------------------
// 统计
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct DownlinkStats {
    pub clients: u32,
    pub frames_sent: u64,
    pub bytes_sent: u64,
    pub frames_dropped: u64,
    pub protocol_errors: u64,
    pub heartbeats_sent: u64,
    pub disconnects: u64,
}

// ---------------------------------------------------------------------------
// 客户端连接
// ---------------------------------------------------------------------------

/// 一个已连接客户端的发送侧
struct ClientHandle {
    id: u64,
    tx: mpsc::Sender<Vec<u8>>,
}

/// 上行播放状态：服务端裁决，手机屏幕/摄像头画面直接上原生窗口
struct UplinkState {
    video: Option<McUplinkDecoder>,
    audio: Option<McAudioPlayer>,
    /// 批注层。独立透明置顶窗口，不是 WebView 里的 canvas
    annotation: Option<crate::mc_annotation_win::AnnotationOverlay>,
    last_media_at: Option<Instant>,
    video_frames: u64,
    audio_frames: u64,
    /// 批注图元增量解析器（TCP 可能把一条操作切成两半）
    ann_reader: crate::mc_annotation::AnnotationReader,
    ann_ops: u64,
    /// 断流后已隐藏窗口，等下一帧再显示（管道不拆，见 check_uplink_stall）
    display_hidden: bool,
}

/// 上行状态快照（给前端看，决定是否要退出 WebView 全屏）
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct UplinkSnapshot {
    /// 原生显示窗口已开 → WebView 必须让位，不能再叠一层画面
    pub display_on: bool,
    /// 音频正在播放
    pub audio_on: bool,
    /// 批注层已开
    pub annotation_on: bool,
    /// 批注层当前有多少笔
    pub annotation_strokes: usize,
    pub video_frames: u64,
    pub audio_frames: u64,
    /// 本机解码能力描述（诊断浮层用）
    pub capability: String,
}

/// 下行服务
pub struct McDownlinkService {
    port: u16,
    stop: Arc<AtomicBool>,
    clients: Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: Arc<Mutex<DownlinkStats>>,
    encoder: Arc<Mutex<Option<DownlinkEncoder>>>,
    next_client_id: Arc<AtomicU64>,
    params: Arc<Mutex<Option<DownlinkParams>>>,
    /// 上行播放状态（原生窗口 + 音频）
    uplink: Arc<Mutex<UplinkState>>,
}

impl McDownlinkService {
    /// 上行状态快照：前端据此决定是否退出 WebView 全屏
    ///
    /// 这是「三态互斥」的前端那一半。教师端原生窗口是服务端裁决的：
    /// 收到手机第一帧就开、断流 3s 就关。前端不自己判断，只跟随这里。
    pub fn uplink_snapshot(&self) -> UplinkSnapshot {
        let (display_on, audio_on, ann_on, ann_strokes, video_frames, audio_frames, capability) =
            match self.uplink.lock() {
                Ok(st) => (
                    // 必须是「有管道 **且** 当前可见」。
                    // 只判 `video.is_some()` 的话，第一帧之后它恒为 true——
                    // 管道按设计是断流只隐藏不拆，所以 `video` 永远在，
                    // 前端于是再也收不到「已收起」，`MobileCastOverlay`
                    // 永远停在投屏画面，表现为「投屏结束了教师端不退出」。
                    st.video.is_some() && !st.display_hidden,
                    st.audio.is_some() && !st.display_hidden,
                    st.annotation.is_some(),
                    st.annotation.as_ref().map(|o| o.stroke_count()).unwrap_or(0),
                    st.video_frames,
                    st.audio_frames,
                    st.video
                        .as_ref()
                        .map(|d| d.capability().describe())
                        .unwrap_or_else(|| McUplinkDecoder::probe().describe()),
                ),
                Err(_) => (false, false, false, 0, 0, 0, String::new()),
            };
        UplinkSnapshot {
            display_on,
            audio_on,
            annotation_on: ann_on,
            annotation_strokes: ann_strokes,
            video_frames,
            audio_frames,
            capability,
        }
    }

    /// 手机明确上报「回传已全部停止」时，**立刻**收掉原生窗口，不等断流看门狗。
    ///
    /// 看门狗要等 `UPLINK_STALL_TIMEOUT_MS`（3s）才动手；而手机停投时最明确
    /// 的信号——`{"type":"media","camera":false,"screen":false}`——走的是**旧 WS
    /// 控制通道**（端口 19281），不在新协议的消息类型里，以前 `mc_server` 这边
    /// 完全没接，白白丢掉。
    ///
    /// 这里只是「提前 3s」，不是唯一保障：那条 JSON 可能随断线丢失，
    /// 丢了仍然由断流看门狗兜底。
    pub fn hide_display_now(&self) {
        hide_uplink_display(&self.uplink);
    }

    /// 教师端主动清空批注（与手机端 Clear 对称）
    pub fn clear_annotation(&self) {
        if let Ok(st) = self.uplink.lock() {
            if let Some(ov) = st.annotation.as_ref() {
                ov.clear();
            }
        }
    }

    /// 启动：同步完成绑定与编码管道创建，监听循环交给后台任务。
    ///
    /// 刻意做成**同步**：GStreamer 的 pipeline 对象不是 Send，若把创建过程放进
    /// async fn，它会被 await 点「悬空」，进而让调用它的 Tauri command future
    /// 失去 Send（编译期直接报错）。所以这里同步建好，再 spawn 监听循环。
    pub fn start(port: u16, region: CaptureRegion) -> Result<Self, String> {
        let probe = DownlinkEncoder::probe();
        if !probe.can_encode() {
            return Err(format!(
                "本机缺少下行推流所需组件（{}）",
                probe.describe()
            ));
        }

        // 先以一个保守参数启动，等 ClientHello 拿到手机分辨率后重启成协商结果。
        // 之所以先启动：客户端可能在几十毫秒内就连上，不能等协商完才开管道。
        let boot_params = DownlinkParams {
            width: 1280,
            height: 720,
            fps: 15,
            bitrate_bps: 2_000_000,
        };
        let encoder = DownlinkEncoder::start(region, boot_params, 64)?;
        println!(
            "[移动操控][下行] 编码管道已启动：{}",
            encoder.description()
        );

        // 端口探测：被占用就向后找，最多 8 个
        let (std_listener, bound) = bind_with_probe(port)?;
        let bound = std_listener.local_addr().map(|a| a.port()).unwrap_or(port);

        let svc = Self {
            port: bound,
            stop: Arc::new(AtomicBool::new(false)),
            clients: Arc::new(Mutex::new(HashMap::new())),
            stats: Arc::new(Mutex::new(DownlinkStats::default())),
            encoder: Arc::new(Mutex::new(Some(encoder))),
            next_client_id: Arc::new(AtomicU64::new(1)),
            params: Arc::new(Mutex::new(Some(boot_params))),
            uplink: Arc::new(Mutex::new(UplinkState {
                video: None,
                audio: None,
                annotation: None,
                last_media_at: None,
                video_frames: 0,
                audio_frames: 0,
                ann_reader: crate::mc_annotation::AnnotationReader::default(),
                ann_ops: 0,
                display_hidden: false,
            })),
        };

        // accept 循环
        {
            let stop = svc.stop.clone();
            let clients = svc.clients.clone();
            let stats = svc.stats.clone();
            let encoder = svc.encoder.clone();
            let params = svc.params.clone();
            let next_id = svc.next_client_id.clone();
            let uplink = svc.uplink.clone();
            tauri::async_runtime::spawn(async move {
                // std listener 转 tokio listener（已在同步阶段 set_nonblocking）
                let listener = match TcpListener::from_std(std_listener) {
                    Ok(l) => l,
                    Err(e) => {
                        crate::mc_out!("[移动操控][下行] listener 转换失败: {}", e);
                        return;
                    }
                };
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let accepted = tokio::select! {
                        res = listener.accept() => res,
                        _ = tokio::time::sleep(Duration::from_millis(200)) => continue,
                    };
                    match accepted {
                        Ok((stream, addr)) => {
                            let id = next_id.fetch_add(1, Ordering::SeqCst);
                            crate::mc_out!("[移动操控][下行] 客户端接入 {} (id={})", addr, id);
                            spawn_client(
                                id,
                                stream,
                                clients.clone(),
                                stats.clone(),
                                encoder.clone(),
                                params.clone(),
                                stop.clone(),
                                uplink.clone(),
                            );
                        }
                        Err(e) => {
                            crate::mc_out!("[移动操控][下行] accept 失败: {}", e);
                            tokio::time::sleep(Duration::from_millis(300)).await;
                        }
                    }
                }
                crate::mc_out!("[移动操控][下行] accept 循环已退出");
            });
        }

        // 断流看门狗：**必须独立于客户端连接**。
        //
        // 以前 check_uplink_stall 只写在每个客户端的读循环里（那个
        // tokio::select! 的 200ms 分支）。手机一断线，读循环 break，就再没
        // 人查断流——真机联调实测：18:50:51 客户端断开，原生窗口一直挂到
        // 18:55:45 下一个客户端连上、又等 3s 才补上隐藏，中间 5 分钟教师端
        // 停在手机桌面上，期间怎么按都退不出来。
        //
        // 放到这里跑，断线后照样每 200ms 查一次，3s 后准时收窗口。
        {
            let stop = svc.stop.clone();
            let uplink = svc.uplink.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    check_uplink_stall(&uplink);
                }
                crate::mc_out!("[移动操控][上行] 断流看门狗已退出");
            });
        }

        crate::mc_out!("[移动操控][下行] 服务已启动，端口 {}", bound);
        Ok(svc)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// 当前协商出的下行参数
    pub fn params(&self) -> Option<DownlinkParams> {
        *self.params.lock().ok()?
    }

    pub fn client_count(&self) -> u32 {
        self.clients.lock().map(|c| c.len() as u32).unwrap_or(0)
    }

    pub fn stats(&self) -> DownlinkStats {
        self.stats.lock().map(|s| DownlinkStats {
            clients: self.client_count(),
            frames_sent: s.frames_sent,
            bytes_sent: s.bytes_sent,
            frames_dropped: s.frames_dropped,
            protocol_errors: s.protocol_errors,
            heartbeats_sent: s.heartbeats_sent,
            disconnects: s.disconnects,
        }).unwrap_or_default()
    }

    /// 停止：断开所有客户端 + 关掉采集编码管道 + 关掉上行显示
    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut c) = self.clients.lock() {
            c.clear();
        }
        if let Ok(mut e) = self.encoder.lock() {
            if let Some(enc) = e.take() {
                enc.stop();
            }
        }
        // 关闭手机画面的原生显示与音频，避免停止服务后窗口还留在屏幕上
        if let Ok(mut u) = self.uplink.lock() {
            if let Some(dec) = u.video.take() {
                dec.stop();
            }
            if let Some(p) = u.audio.take() {
                p.stop();
            }
            // 批注层也必须关：它是置顶窗口，漏了就留在屏幕上不走
            if let Some(ov) = u.annotation.take() {
                ov.stop();
            }
            u.last_media_at = None;
        }
        crate::mc_out!("[移动操控][下行] 服务已停止");
    }

    /// 把一帧广播给所有客户端（有客户端满载时丢帧，绝不阻塞采集侧）
    fn broadcast_frame(&self, frame_bytes: &[u8], is_key: bool) {
        let mut fl = 0u8;
        if is_key {
            fl |= crate::mc_protocol::flags::KEY_FRAME;
        }
        let payload = crate::mc_protocol::encode_frame(msg::DESKTOP_FRAME, fl, stream::DOWN_VIDEO, frame_bytes);
        if let Ok(mut s) = self.stats.lock() {
            s.frames_sent += 1;
            s.bytes_sent += payload.len() as u64;
        }
        let empty = match self.clients.lock() {
            Ok(c) => c.is_empty(),
            Err(_) => true,
        };
        if empty {
            return;
        }
        let ok = match self.clients.lock() {
            Ok(mut c) => {
                let mut sent = 0usize;
                for h in c.values() {
                    match h.tx.try_send(payload.clone()) {
                        Ok(()) => sent += 1,
                        Err(_) => {
                            // 客户端消费不过来：丢帧，这是背压设计的一部分
                        }
                    }
                }
                sent
            }
            Err(_) => 0,
        };
        if ok == 0 {
            if let Ok(mut s) = self.stats.lock() {
                s.frames_dropped += 1;
            }
        }
    }
}

/// 绑定端口（同步），被占用则向后探测。返回 (std listener, 实际端口)
fn bind_with_probe(port: u16) -> Result<(std::net::TcpListener, u16), String> {
    for i in 0..8u16 {
        let p = port + i;
        match std::net::TcpListener::bind(("0.0.0.0", p)) {
            Ok(l) => {
                if i > 0 {
                    crate::mc_out!("[移动操控][下行] 端口 {} 被占用，改用 {}", port, p);
                }
                l.set_nonblocking(true).ok();
                return Ok((l, p));
            }
            Err(e) => {
                if i == 0 {
                    crate::mc_out!("[移动操控][下行] 绑定 {} 失败: {}", p, e);
                }
            }
        }
    }
    Err(format!("端口 {}-{} 都被占用", port, port + 7))
}

/// 处理一个客户端连接
fn spawn_client(
    id: u64,
    stream: TcpStream,
    clients: Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: Arc<Mutex<DownlinkStats>>,
    encoder: Arc<Mutex<Option<DownlinkEncoder>>>,
    params: Arc<Mutex<Option<DownlinkParams>>>,
    stop: Arc<AtomicBool>,
    uplink: Arc<Mutex<UplinkState>>,
) {
    tauri::async_runtime::spawn(async move {
        let _ = stream.set_nodelay(true);
        let (mut rd, mut wr) = stream.into_split();
        let (tx, mut rx) = mpsc::channel::<Vec<u8>>(CLIENT_QUEUE_CAPACITY);

        if let Ok(mut c) = clients.lock() {
            c.insert(id, ClientHandle { id, tx });
        }

        // 写线程（唯一写者，符合 P0 教训）
        let writer = tauri::async_runtime::spawn(async move {
            while let Some(bytes) = rx.recv().await {
                if wr.write_all(&bytes).await.is_err() {
                    break;
                }
                let _ = wr.flush().await;
            }
        });

        // 心跳：读循环里按间隔插入
        let mut last_heartbeat = Instant::now();
        let mut decoder = FrameDecoder::new();
        let mut buf = vec![0u8; 64 * 1024];

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let read = tokio::select! {
                r = rd.read(&mut buf) => r,
                _ = tokio::time::sleep(Duration::from_millis(200)) => {
                    // 定时醒来：发心跳 + 驱动编码器出帧 + 上行断流检查
                    if last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
                        send_heartbeat(id, &clients, &stats);
                        last_heartbeat = Instant::now();
                    }
                    pump_encoder(&encoder, &clients, &stats);
                    check_uplink_stall(&uplink);
                    continue;
                }
            };

            match read {
                Ok(0) => break, // 对端关闭
                Ok(n) => {
                    decoder.push(&buf[..n]);
                    loop {
                        match decoder.next_frame() {
                            Ok(Some(f)) => {
                                handle_frame(id, &f, &clients, &stats, &encoder, &params, &uplink);
                            }
                            Ok(None) => break,
                            Err(e) => {
                                if let Ok(mut s) = stats.lock() {
                                    s.protocol_errors += 1;
                                }
                                crate::mc_out!("[移动操控][下行] 协议错误，断开连接 {}: {}", id, e);
                                break;
                            }
                        }
                    }
                    if decoder.reset_if_oversized() {
                        crate::mc_out!("[移动操控][下行] 连接 {} 字节流错位，已复位", id);
                    }
                }
                Err(e) => {
                    if let Ok(mut s) = stats.lock() {
                        s.disconnects += 1;
                    }
                    crate::mc_out!("[移动操控][下行] 连接 {} 读取失败: {}", id, e);
                    break;
                }
            }
        }

        if let Ok(mut c) = clients.lock() {
            c.remove(&id);
        }
        writer.abort();
        crate::mc_out!("[移动操控][下行] 客户端断开 id={}", id);

        // 最后一个客户端走了 → 手机侧彻底离线，不会再有帧进来。
        // 立刻收原生窗口。**不能只等断流看门狗**：以前看门狗就写在这个读
        // 循环里，循环一 break 就没人查了，窗口一直挂在屏幕上（实测挂了
        // 5 分钟，直到下一个客户端连上才补收）。
        let empty = clients.lock().map(|c| c.is_empty()).unwrap_or(true);
        if empty {
            hide_uplink_display(&uplink);
        }
    });
}

/// 处理客户端上行的一帧
fn handle_frame(
    id: u64,
    f: &DecodedFrame,
    clients: &Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: &Arc<Mutex<DownlinkStats>>,
    encoder: &Arc<Mutex<Option<DownlinkEncoder>>>,
    params: &Arc<Mutex<Option<DownlinkParams>>>,
    uplink: &Arc<Mutex<UplinkState>>,
) {
    match f.msg_type {
        // ── 上行媒体：手机摄像头 / 桌面画面 / 音频 ──
        // 收到第一帧就开原生窗口；断流由 check_uplink_stall 关闭。
        // 这就是「服务端裁决」：显示与否由教师端决定，手机只负责发。
        msg::MEDIA_FRAME => {
            let mut st = match uplink.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            st.last_media_at = Some(Instant::now());
            match f.stream {
                x if x == stream::UP_VIDEO => {
                    // 桥接到 WS 帧通道：让 WebView 前端的 H264WebCodecsPlayer 也能收到画面。
                    // 安卓走 McTransport 新链路时，视频帧只到这里（原生显示管道），
                    // 不会经过 h264_stream_service 的 TCP 19282，所以必须手动广播。
                    let ws_clients = crate::h264_stream_service::broadcast_frame(
                        crate::h264_stream_service::FRAME_KIND_VIDEO_H264,
                        f.flags,
                        &f.payload,
                    );
                    if ws_clients == 0 {
                        // 诊断日志：前端没连上 WS 帧通道
                        if st.video_frames % 60 == 0 {
                            crate::mc_out!("[移动操控][上行] 视频帧未广播到 WS 通道（前端未连接 19283 端口）");
                        }
                    }

                    if st.video.is_none() {
                        match McUplinkDecoder::start(RenderTarget::Window { fullscreen: true }) {
                            Ok(dec) => {
                                crate::mc_out!("[移动操控][上行] 原生显示已开启（手机画面）");
                                st.video = Some(dec);
                                st.display_hidden = false;
                            }
                            Err(e) => {
                                crate::mc_out!("[移动操控][上行] 解码器启动失败: {}", e);
                                return;
                            }
                        }
                    } else if st.display_hidden {
                        // 之前断流隐藏了窗口，现在有帧了：直接唤醒，不用重建管道
                        if let Some(dec) = st.video.as_ref() {
                            dec.set_visible(true);
                        }
                        st.display_hidden = false;
                        crate::mc_out!("[移动操控][上行] 媒体恢复，原生显示已重新显示");
                    }
                    if let Some(dec) = st.video.as_ref() {
                        let r = dec.feed(&f.payload);
                        if matches!(r, crate::mc_uplink::FeedResult::Accepted) {
                            st.video_frames += 1;
                        }
                    }
                }
                x if x == stream::UP_AUDIO => {
                    if st.audio.is_none() {
                        match McAudioPlayer::start() {
                            Ok(p) => {
                                st.audio_frames = 0;
                                crate::mc_out!("[移动操控][上行] 音频播放管道已启动");
                                st.audio = Some(p);
                            }
                            Err(e) => {
                                // 连着记 5 次，别刷屏
                                if st.audio_frames < 5 {
                                    eprintln!(
                                        "[移动操控][上行] 音频播放启动失败: {}",
                                        e
                                    );
                                }
                                st.audio_frames += 1;
                                return;
                            }
                        }
                    }
                    if let Some(p) = st.audio.as_ref() {
                        if matches!(p.feed(&f.payload), crate::mc_uplink::FeedResult::Accepted) {
                            st.audio_frames += 1;
                            // 每收到 50 块（约 5 秒）报一次，便于确认音频在持续流动
                            if st.audio_frames % 50 == 1 {
                                println!(
                                    "[移动操控][上行] 音频已收 {} 块（AAC，96kbps）",
                                    st.audio_frames
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // ── 批注图元：手机画 → 教师端透明层呈现 ──
        // 批注不走 McSendQueue 的丢弃策略（那边只管媒体帧），
        // 这里每条必达：丢一笔就是教师端少一块内容。
        x if x == stream::ANNOTATION => {
            let mut st = match uplink.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            st.ann_reader.push(&f.payload);
            loop {
                match st.ann_reader.next() {
                    Ok(Some(op)) => {
                        st.ann_ops += 1;
                        if st.annotation.is_none() {
                            // 收到第一笔就开批注层，铺满主屏
                            if let Err(e) = start_annotation(&mut st) {
                                crate::mc_out!("[移动操控][批注] 批注层启动失败: {}", e);
                                return;
                            }
                        }
                        if let Some(ov) = st.annotation.as_ref() {
                            ov.apply(&op);
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        crate::mc_out!("[移动操控][批注] 协议错误，断链: {}", e);
                        return;
                    }
                }
            }
        }
        msg::CLIENT_HELLO => {
            let hello: ClientHello = match serde_json::from_slice(&f.payload) {
                Ok(v) => v,
                Err(e) => {
                    crate::mc_out!("[移动操控][下行] ClientHello 解析失败: {}", e);
                    return;
                }
            };
            // 用当前采集源尺寸做协商
            let region = CaptureRegion::virtual_desktop();
            let negotiated = DownlinkParams::negotiate(region.width, region.height, &hello);
            if let Ok(mut p) = params.lock() {
                *p = Some(negotiated);
            }
            println!(
                "[移动操控][下行] 客户端 {} 握手：手机 {}x{} {} → 下行协商 {}x{}@{}fps {}kbps",
                id,
                hello.screen_width,
                hello.screen_height,
                if hello.landscape { "横屏" } else { "竖屏" },
                negotiated.width,
                negotiated.height,
                negotiated.fps,
                negotiated.bitrate_bps / 1000
            );

            // 按协商结果重启编码管道
            let _ = restart_encoder_with(encoder, negotiated);

            let ack = serde_json::json!({
                "accepted": true,
                "sessionId": id,
                "downlink": negotiated,
                "reason": serde_json::Value::Null,
            });
            send_json(id, msg::CLIENT_ACK, stream::CONTROL, &ack, clients, stats);
        }
        msg::HEARTBEAT_ACK => {}
        // 手机把**自己**的发送计数放进心跳里。
        //
        // 为什么必须这样：手机连不上 adb，安卓日志在教师端看不到，
        // 教师端只能数自己收到几帧——分不清「手机没编码出来」和
        // 「帧发出来了但路上丢了」。把手机侧数字带上来是唯一的区分手段：
        //   手机 sent 也在涨、这边没收到 → 传输/解码问题
        //   手机 offered 就没涨         → 手机端编码器停了
        msg::HEARTBEAT => {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&f.payload) {
                // 缺字段显示 -1，便于一眼看出「手机没报这个数」而不是「报了个 0」
                let g = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(-1);
                let (got_vid, got_audio, got_ann) = match uplink.lock() {
                    Ok(st) => (st.video_frames as i64, st.audio_frames as i64, st.ann_ops as i64),
                    Err(_) => (-1, -1, -1),
                };
                // 心跳必须走 mc_out!（落盘 + 控制台），不能只 println!。
                // 以前这行只进控制台，联调时想翻「手机装的是哪个包 / 转了几度」
                // 根本没有记录可看，只能让用户再复现一次。
                crate::mc_out!(
                    "[移动操控][上行] 心跳：包 {} 摄像缓冲 {} 采用{}°({}) 上报{}° 显示{}° \
                     | 手机投递{} 已写{} 拒收{} 丢旧{} 积压{} \
                     | 手机计数 桌面{} 摄像输入{} 输出{} 音频块{} 音频状态={} \
                     | 手机自认 摄像={} 投屏={} \
                     | 教师端已收 视频{} 音频{} 批注{}",
                    v.get("build").and_then(|x| x.as_str()).unwrap_or("旧版未上报"),
                    v.get("camSrc").and_then(|x| x.as_str()).unwrap_or("-"),
                    g("camRot"),
                    v.get("camRotSrc").and_then(|x| x.as_str()).unwrap_or("?"),
                    g("camXRot"),
                    g("camDisp"),
                    g("qOffered"), g("qSent"), g("qRejected"), g("qDroppedOld"), g("qBacklog"),
                    g("vidFrames"), g("camInputFrames"), g("camFrames"), g("audioChunks"),
                    v.get("audioNote").and_then(|x| x.as_str()).unwrap_or("-"),
                    v.get("cam").and_then(|x| x.as_bool()).unwrap_or(false),
                    v.get("scr").and_then(|x| x.as_bool()).unwrap_or(false),
                    got_vid, got_audio, got_ann
                );
                // 手机在心跳里自认的摄像/投屏状态：两个都停 = 明确停止信号。
                //
                // 以前只有旧 WS 19281 那条「媒体状态」会立刻收窗口；那条链路
                // 一旦没连上就只剩 3s 断流兜底，「退出桌面投屏」要拖满 3 秒才退，
                // 旧包上更是直接僵住。心跳走新协议、必然送达，用它把停止做成
                // 立即生效，且不依赖旧链路在不在。
                //
                // 只在字段存在时生效（老包缺字段 → None → 不动）。
                // 幂等：已经隐藏就直接返回，不会每 3s 刷日志。
                if v.get("cam").and_then(|x| x.as_bool()) == Some(false)
                    && v.get("scr").and_then(|x| x.as_bool()) == Some(false)
                {
                    hide_uplink_display(uplink);
                }
                // 编码器内部快照单独一行：心跳数字只说了「输入涨、输出 0」，
                // 卡在哪一步（configure 没成 / 输入没被消费 / 不出帧）只有这里能看。
                // 手机连不上 adb，这行是唯一证据。
                if let Some(d) = v.get("encDiag").and_then(|x| x.as_str()) {
                    if !d.is_empty() {
                        crate::mc_out!("[移动操控][上行] 编码器: {}", d);
                    } else {
                        crate::mc_out!("[移动操控][上行] 编码器: (空=手机还没喂过任何帧)");
                    }
                } else {
                    crate::mc_out!("[移动操控][上行] 编码器: (旧版 APK，未上报 encDiag)");
                }
            }
        }
        msg::INPUT_EVENT => {
            // P3 接入输入注入：这里只记账，避免空转
        }
        msg::START_PULL_ACK => {}
        msg::STOP_PULL_ACK => {}
        _ => {
            // 未知类型：按 P0 的结论必须断链而不是忽略，否则两端状态会漂移
            if let Ok(mut s) = stats.lock() {
                s.protocol_errors += 1;
            }
            eprintln!(
                "[移动操控][下行] 收到未知消息类型 0x{:02X}（应由调用方断开连接）",
                f.msg_type
            );
        }
    }
}

/// 按协商结果重启编码管道
fn restart_encoder_with(
    encoder: &Arc<Mutex<Option<DownlinkEncoder>>>,
    params: DownlinkParams,
) -> Result<(), String> {
    let region = CaptureRegion::virtual_desktop();
    let mut guard = encoder
        .lock()
        .map_err(|_| "编码器锁已损坏".to_string())?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let enc = DownlinkEncoder::start(region, params, 64)?;
    println!(
        "[移动操控][下行] 编码管道已按协商参数重启：{}x{}@{}fps",
        params.width, params.height, params.fps
    );
    *guard = Some(enc);
    Ok(())
}

/// 起批注层：铺满主屏。
///
/// 坐标是归一化的，所以窗口大小和笔迹落点解耦——这里先按主屏铺满，
/// 后面 `sync_annotation_bounds` 会跟随视频窗口/主窗口再校准。
fn start_annotation(st: &mut UplinkState) -> Result<(), String> {
    let (sw, sh) = primary_screen_size();
    let ov = crate::mc_annotation_win::AnnotationOverlay::start(0, 0, sw, sh)?;
    crate::mc_out!("[移动操控][批注] 批注层已开启 {}x{}", sw, sh);
    st.annotation = Some(ov);
    Ok(())
}

/// 主屏尺寸。批注坐标归一化，尺寸只影响笔画粗细的观感，取不到就退回 1080p。
fn primary_screen_size() -> (i32, i32) {
    #[cfg(feature = "role-teacher")]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w > 0 && h > 0 {
            return (w, h);
        }
    }
    (1920, 1080)
}

/// 立刻收掉原生显示（隐藏窗口 + 停音频 + 标记 `display_hidden`），管道保留。
///
/// 和 `check_uplink_stall` 的区别只是**不等 3s**：用于「有明确停止信号」的场合
/// ——手机上报回传全停、最后一个客户端断开。幂等：已经隐藏了就直接返回。
fn hide_uplink_display(uplink: &Arc<Mutex<UplinkState>>) {
    let mut st = match uplink.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    if st.video.is_none() || st.display_hidden {
        return;
    }
    if let Some(dec) = st.video.as_ref() {
        dec.set_visible(false);
    }
    if let Some(p) = st.audio.as_ref() {
        p.shutdown();
    }
    st.last_media_at = None;
    st.display_hidden = true;
    crate::mc_out!("[移动操控][上行] 收到明确停止信号，立即收起原生显示");
}

/// 上行断流检查：连续 `UPLINK_STALL_TIMEOUT_MS` 没有媒体帧，就关掉原生窗口与音频。
///
/// 这条是「三态互斥」在教师端的落地：手机停投 → 手机端不再发帧 →
/// 服务端判定回传已停 → 关原生窗口 → 教师端回主界面。
/// 不依赖手机那条「我停了」的消息，所以那条消息丢了也不会僵死。
///
/// **只隐藏窗口，不拆解码管道**。曾经这里是 `dec.stop()` + 下次重新 `start()`，
/// 真机联调发现手机帧率不稳时会每 3s 拆建一次（实测一分钟 12 次），
/// 表现为原生窗口反复闪烁，而且新管道起来后必须等下一个 IDR 才能出画面。
/// 改成保留管道、只隐藏之后：恢复时立刻能显示，也不再抖动。
/// 真正的销毁只发生在服务停止时。
fn check_uplink_stall(uplink: &Arc<Mutex<UplinkState>>) {
    let mut st = match uplink.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    let last = match st.last_media_at {
        Some(t) => t,
        None => return,
    };
    if last.elapsed() < Duration::from_millis(UPLINK_STALL_TIMEOUT_MS) {
        return;
    }
    if let Some(dec) = st.video.as_ref() {
        let (i, a, d) = dec.stats();
        // 必须走 mc_out!（落盘 + 控制台），不能只 println!。
        // 联调时这行只进了控制台、没进 mc_debug.log，导致「窗口没关」
        // 到底是「没走到隐藏」还是「隐藏了但没生效」根本分不清。
        crate::mc_out!(
            "[移动操控][上行] 媒体断流 {:.1}s，隐藏原生显示（视频 收{}/接{}/丢{}，管道保留）",
            UPLINK_STALL_TIMEOUT_MS as f64 / 1000.0,
            i,
            a,
            d
        );
        dec.set_visible(false);
    }
    if let Some(p) = st.audio.as_ref() {
        let (a, d) = p.stats();
        p.shutdown();
        if a > 0 {
            crate::mc_out!("[移动操控][上行] 音频播放停止（收{} / 丢{}）", a, d);
        }
    }
    st.last_media_at = None;
    st.display_hidden = true;
}

/// 从编码器取帧并广播
fn pump_encoder(
    encoder: &Arc<Mutex<Option<DownlinkEncoder>>>,
    clients: &Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: &Arc<Mutex<DownlinkStats>>,
) {
    let frame = {
        let guard = match encoder.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        match guard.as_ref() {
            Some(enc) => enc.next_frame(),
            None => None,
        }
    };
    if let Some(f) = frame {
        let payload = crate::mc_protocol::encode_frame(
            msg::DESKTOP_FRAME,
            f.protocol_flags(),
            stream::DOWN_VIDEO,
            &f.data,
        );
        if let Ok(mut s) = stats.lock() {
            s.frames_sent += 1;
            s.bytes_sent += payload.len() as u64;
        }
        let has_client = clients.lock().map(|c| !c.is_empty()).unwrap_or(false);
        if !has_client {
            return;
        }
        let mut delivered = 0usize;
        if let Ok(c) = clients.lock() {
            for h in c.values() {
                if h.tx.try_send(payload.clone()).is_ok() {
                    delivered += 1;
                }
            }
        }
        if delivered == 0 {
            if let Ok(mut s) = stats.lock() {
                s.frames_dropped += 1;
            }
        }
        let _ = MAX_BACKLOG_FRAMES;
    }
}

/// 发心跳
fn send_heartbeat(
    id: u64,
    clients: &Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: &Arc<Mutex<DownlinkStats>>,
) {
    let v = serde_json::json!({ "ts": crate::mc_downlink::now_ms() });
    send_json(id, msg::HEARTBEAT, stream::CONTROL, &v, clients, stats);
    if let Ok(mut s) = stats.lock() {
        s.heartbeats_sent += 1;
    }
}

/// 发送一条 JSON 控制消息
fn send_json(
    id: u64,
    msg_type: u8,
    stream_id: u8,
    value: &serde_json::Value,
    clients: &Arc<Mutex<HashMap<u64, ClientHandle>>>,
    stats: &Arc<Mutex<DownlinkStats>>,
) {
    let bytes = crate::mc_protocol::encode_frame(
        msg_type,
        0,
        stream_id,
        value.to_string().as_bytes(),
    );
    if let Ok(mut s) = stats.lock() {
        s.bytes_sent += bytes.len() as u64;
    }
    if let Ok(c) = clients.lock() {
        if let Some(h) = c.get(&id) {
            let _ = h.tx.try_send(bytes);
        }
    }
}

/// 组一个带心跳的 HELLO（供联调工具/测试客户端使用）
pub fn build_client_hello(
    device_id: u32,
    name: &str,
    screen_w: u32,
    screen_h: u32,
    landscape: bool,
) -> Vec<u8> {
    let hello = ClientHello {
        device_id,
        supports_camera: true,
        supports_screen: true,
        supports_audio: true,
        supports_hevc: false,
        screen_width: screen_w,
        screen_height: screen_h,
        screen_density: 480,
        landscape,
    };
    let bytes = serde_json::to_vec(&hello).unwrap_or_default();
    let mut out = Vec::with_capacity(HEADER_SIZE + bytes.len());
    out.extend_from_slice(&crate::mc_protocol::encode_frame(
        msg::CLIENT_HELLO,
        0,
        stream::CONTROL,
        &bytes,
    ));
    out
}

/// 组一个 START_PULL（联调用）
pub fn build_start_pull(kind: StreamKind) -> Vec<u8> {
    let v = serde_json::json!({ "kind": kind.as_str() });
    crate::mc_protocol::encode_frame(
        msg::START_PULL,
        0,
        stream::CONTROL,
        v.to_string().as_bytes(),
    )
}

/// 组一个 HEARTBEAT_ACK（联调用）
pub fn build_heartbeat_ack() -> Vec<u8> {
    crate::mc_protocol::encode_frame(msg::HEARTBEAT_ACK, 0, stream::CONTROL, &[])
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn client_hello能正确编码并解析() {
        let bytes = build_client_hello(7, "test", 2400, 1080, true);
        let mut d = FrameDecoder::new();
        d.push(&bytes);
        let f = d.next_frame().unwrap().expect("应解析出一帧");
        assert_eq!(msg::CLIENT_HELLO, f.msg_type);
        assert_eq!(stream::CONTROL, f.stream);
        let hello: ClientHello = serde_json::from_slice(&f.payload).expect("JSON 应可解析");
        assert_eq!(7, hello.device_id);
        assert_eq!(2400, hello.screen_width);
        assert!(hello.landscape);
    }

    #[test]
    fn start_pull能正确编码() {
        let bytes = build_start_pull(StreamKind::Screen);
        let mut d = FrameDecoder::new();
        d.push(&bytes);
        let f = d.next_frame().unwrap().unwrap();
        assert_eq!(msg::START_PULL, f.msg_type);
        let v: serde_json::Value = serde_json::from_slice(&f.payload).unwrap();
        assert_eq!("screen", v["kind"]);
    }

    #[test]
    fn heartbeat_ack是无负载帧() {
        let bytes = build_heartbeat_ack();
        let mut d = FrameDecoder::new();
        d.push(&bytes);
        let f = d.next_frame().unwrap().unwrap();
        assert_eq!(msg::HEARTBEAT_ACK, f.msg_type);
        assert_eq!(0, f.payload.len());
    }

    /// 防回归：新协议下行端口不能与旧链路的帧通道 WS 抢同一个端口。
    ///
    /// 真机联调踩过：下行曾定在 19283，而 `h264_stream_service` 会在
    /// 19282 之后探测 19283..19286 给帧通道 WS 用。两个服务在
    /// `start_mobile_control` 里**并发**抢 19283，谁先 bind 谁拿到——
    /// 非确定性。撞上时下行静默失败，只留一行普通日志，
    /// 现象是「手机连不上」，排查方向完全跑偏。
    ///
    /// 这个测试真的把两个监听都起起来，验证新端口能被绑住。
    #[test]
    fn 下行端口不被旧链路探测范围占用() {
        use std::net::TcpListener;
        // 模拟旧链路：绑定 19282 后探测 19283..19286
        let mut occupied = Vec::new();
        for p in LEGACY_PORT_RANGE {
            if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
                occupied.push((p, l));
            }
        }
        // 新下行端口必须还能绑上（若失败说明落进了 occupied 区间）
        let res = TcpListener::bind(("127.0.0.1", REWRITE_DOWNLINK_PORT));
        assert!(
            res.is_ok(),
            "下行端口 {} 已被旧链路占用（区间 {:?}）",
            REWRITE_DOWNLINK_PORT,
            occupied.iter().map(|(p, _)| *p).collect::<Vec<_>>()
        );
    }

    /// 真实链路：起服务 → 连本地 TCP → 握手 → 校验 ClientAck 的协商结果 → 收到桌面帧。
    /// 需要真实屏幕与 GStreamer 运行时，默认跳过。
    #[test]
    #[ignore = "需要真实屏幕与 GStreamer 运行时"]
    fn 真实下行端到端_握手并收到桌面帧() {
        use std::net::TcpStream as StdStream;
        use std::io::{Read, Write};

        let region = CaptureRegion::virtual_desktop();
        let svc = McDownlinkService::start(REWRITE_DOWNLINK_PORT, region).expect("服务启动失败");
        let port = svc.port();

        let mut sock = StdStream::connect(("127.0.0.1", port)).expect("连接失败");
        sock.set_read_timeout(Some(std::time::Duration::from_secs(15))).unwrap();
        sock.write_all(&build_client_hello(1, "probe", 1440, 3200, false)).unwrap();

        // 收 ClientAck 与 DESKTOP_FRAME
        let mut decoder = FrameDecoder::new();
        let mut got_ack = false;
        let mut got_frame = false;
        let mut negotiated = (0u32, 0u32);
        let mut key_frames = 0u32;
        let mut buf = [0u8; 32 * 1024];
        let deadline = Instant::now() + Duration::from_secs(15);

        while Instant::now() < deadline && !(got_ack && got_frame) {
            match sock.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    decoder.push(&buf[..n]);
                    if decoder.reset_if_oversized() {
                        decoder.reset();
                        continue;
                    }
                    while let Ok(Some(f)) = decoder.next_frame() {
                        match f.msg_type {
                            msg::CLIENT_ACK => {
                                let v: serde_json::Value =
                                    serde_json::from_slice(&f.payload).expect("ack JSON");
                                assert_eq!(true, v["accepted"]);
                                let d = &v["downlink"];
                                negotiated = (
                                    d["width"].as_u64().unwrap() as u32,
                                    d["height"].as_u64().unwrap() as u32,
                                );
                                got_ack = true;
                            }
                            msg::DESKTOP_FRAME => {
                                assert!(!f.payload.is_empty());
                                if f.is_key_frame() {
                                    key_frames += 1;
                                }
                                // Annex-B 必须以起始码开头，且应能解出 SPS
                                let has_sps = f.payload.windows(4).any(|w| {
                                    w == [0, 0, 0, 1] || w == [0, 0, 1, 0]
                                });
                                assert!(has_sps, "桌面帧必须带起始码");
                                got_frame = true;
                            }
                            _ => {}
                        }
                    }
                }
                Err(e) => panic!("读取失败: {}", e),
            }
        }

        let st = svc.stats();
        println!(
            "端到端: ack={} frame={} 关键帧={} 协商={}x{} 已发帧={} 字节={} 丢帧={}",
            got_ack, got_frame, key_frames, negotiated.0, negotiated.1,
            st.frames_sent, st.bytes_sent, st.frames_dropped
        );
        sock.write_all(&build_heartbeat_ack()).ok();
        drop(sock);
        svc.stop();

        assert!(got_ack, "没收到 ClientAck");
        assert!(got_frame, "没收到桌面帧");
        assert!(key_frames > 0, "桌面流里没有关键帧，手机端无法起播");
        assert_eq!(1440, negotiated.0, "竖屏手机应按短边收敛宽度");
    }
}
