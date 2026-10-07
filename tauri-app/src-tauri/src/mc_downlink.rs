// ============================================================================
// 移动操控下行推流（重写版 P2）：教师端桌面 → 安卓端
//
// 实测验证过的技术路线（见规格 §7.1 的 P2 spike 结论）：
//
//   d3d11screencapturesrc      DXGI GPU 采集（比 GDI 快一个数量级）
//     → videoconvert → videoscale → videorate
//     → nvh264enc                NVENC 硬件编码（RTX 3050 实测通过）
//     → h264parse                输出 Annex-B 字节流，SPS 内联
//     → appsink                  由本模块取走，经 mc_protocol 发给手机
//
// 为什么走 GStreamer 而不是自己写 DXGI + Media Foundation FFI：
//   1. 采集与编码整条链都在 GPU 上，CPU 实测仅 11.9%（单核）
//   2. teacher 角色已链接 Rust gstreamer crate，**零新增依赖**
//   3. SPS/PPS 由 h264parse 保证内联，不会再出现安卓端「收到帧但解不出」
//   4. 编码器可按能力探测自动降级（NVENC → QSV → x264 软编）
//
// 设计约束（沿用 P0 教训）：
//   - 采集线程**不做**任何阻塞 IO，帧只做「投递到有界队列」
//   - 队列满时丢非关键帧、保关键帧
//   - 必须能报告「多久没出帧」，供上层 watchdog 判活
// ============================================================================

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::mc_protocol::{flags as f, msg, stream, DownlinkParams};

#[cfg(feature = "gstreamer-decoder")]
use gstreamer as gst;

/// 采集区域（虚拟桌面或指定显示器）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl CaptureRegion {
    /// 整个虚拟桌面（多显示器拼接）。下行分辨率协商的归一化基准就是它。
    pub fn virtual_desktop() -> Self {
        #[cfg(windows)]
        {
            let (x, y, w, h) = virtual_desktop_rect();
            Self { x, y, width: w, height: h }
        }
        #[cfg(not(windows))]
        {
            Self { x: 0, y: 0, width: 1920, height: 1080 }
        }
    }
}

/// 虚拟桌面矩形 (x, y, width, height)
#[cfg(windows)]
fn virtual_desktop_rect() -> (i32, i32, u32, u32) {
    use winapi::um::winuser::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2) as u32;
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2) as u32;
        (x, y, w, h)
    }
}

// ---------------------------------------------------------------------------
// 能力探测
// ---------------------------------------------------------------------------

/// 本机可用的采集与编码能力
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownlinkCapability {
    /// DXGI GPU 采集（首选）
    pub d3d11_capture: bool,
    /// GDI 采集（兜底，抓不到硬件覆盖层时用）
    pub gdi_capture: bool,
    /// NVIDIA NVENC 硬件编码
    pub nvenc: bool,
    /// Intel QSV 硬件编码
    pub qsv: bool,
    /// x264 软编（最终兜底）
    pub x264: bool,
}

impl DownlinkCapability {
    /// 是否具备「完全可用的下行能力」
    pub fn can_encode(&self) -> bool {
        (self.d3d11_capture || self.gdi_capture) && (self.nvenc || self.qsv || self.x264)
    }

    /// 采集源元素名：优先 DXGI
    pub fn capture_source(&self) -> Option<&'static str> {
        if self.d3d11_capture {
            Some("d3d11screencapturesrc")
        } else if self.gdi_capture {
            Some("gdiscreencapsrc")
        } else {
            None
        }
    }

    /// 编码器元素名：NVENC → QSV → x264，按可用性降级
    pub fn encoder(&self) -> Option<&'static str> {
        if self.nvenc {
            Some("nvh264enc")
        } else if self.qsv {
            Some("qsvh264enc")
        } else if self.x264 {
            Some("x264enc")
        } else {
            None
        }
    }

    /// 人类可读的降级说明（启动时打日志，避免「为什么这么卡」无从查起）
    pub fn describe(&self) -> String {
        format!(
            "采集={} 编码={}",
            self.capture_source().unwrap_or("无"),
            self.encoder().unwrap_or("无")
        )
    }
}

// ---------------------------------------------------------------------------
// 管道描述
// ---------------------------------------------------------------------------

/// 构建下行编码管道描述
///
/// 注意：`gdiscreencapsrc` 只支持全屏或主显示器，不认 crop 参数，
/// 因此只有 DXGI 源才带裁剪属性。
pub fn build_description(
    cap: &DownlinkCapability,
    region: &CaptureRegion,
    params: &DownlinkParams,
) -> Result<String, String> {
    let source = cap.capture_source().ok_or("没有可用的屏幕采集源")?;
    let encoder = cap.encoder().ok_or("没有可用的 H.264 编码器")?;

    let capture = if source == "d3d11screencapturesrc" {
        // 属性名是 capture-api（不是 capture-mode），取值只有 dxgi / wgc：
        //   dxgi = DXGI Desktop Duplication（规格 §7.1 选定，快，零拷贝）
        //   wgc  = Windows Graphics Capture（部分场景能抓到硬件覆盖层，但更慢）
        format!(
            "{} crop-x={} crop-y={} crop-width={} crop-height={} capture-api=dxgi show-cursor=true",
            source, region.x, region.y, region.width, region.height
        )
    } else {
        source.to_string()
    };

    // 码率单位换算：kbps
    let kbps = params.bitrate_bps / 1000;
    // GOP = 2 秒（fps 固定协商值）
    let gop = params.fps * 2;

    Ok(format!(
        "{capture} ! \
         video/x-raw,framerate={fps}/1 ! \
         videoconvert ! \
         videoscale ! \
         video/x-raw,format=NV12,width={w},height={h} ! \
         videorate ! \
         video/x-raw,format=NV12,width={w},height={h},framerate={fps}/1 ! \
         {encoder} bitrate={kbps} gop-size={gop} ! \
         h264parse ! \
         appsink name=downlink_sink max-buffers=4 drop=true sync=false",
        capture = capture,
        fps = params.fps,
        w = params.width,
        h = params.height,
        encoder = encoder,
        kbps = kbps,
        gop = gop,
    ))
}

// ---------------------------------------------------------------------------
// Annex-B 访问单元分析（纯函数，可单测）
// ---------------------------------------------------------------------------

/// 判断一个 Annex-B 访问单元里是否含 IDR（NAL type 5）
///
/// 下行的关键帧标记必须**自己算**：GStreamer 的 buffer 里没有"这是 IDR"的元数据，
/// 而 Android 端必须知道哪一帧可以作为解码起点。
pub fn contains_idr(annexb: &[u8]) -> bool {
    let mut i = 0usize;
    while i + 4 < annexb.len() {
        // 00 00 00 01
        if annexb[i] == 0 && annexb[i + 1] == 0 && annexb[i + 2] == 0 && annexb[i + 3] == 1 {
            let t = annexb[i + 4] & 0x1f;
            if t == 5 {
                return true;
            }
            // 跳过 3 字节起始码变体
            i += 4;
            continue;
        }
        // 00 00 01（3 字节起始码）
        if i + 3 < annexb.len() && annexb[i] == 0 && annexb[i + 1] == 0 && annexb[i + 2] == 1 {
            let t = annexb[i + 3] & 0x1f;
            if t == 5 {
                return true;
            }
            i += 3;
            continue;
        }
        i += 1;
    }
    false
}

/// 判断访问单元里是否含参数集（SPS/PPS）
pub fn contains_param_set(annexb: &[u8]) -> bool {
    let mut has_sps = false;
    let mut has_pps = false;
    let mut i = 0usize;
    while i + 4 < annexb.len() {
        let step = if annexb[i] == 0 && annexb[i + 1] == 0 && annexb[i + 2] == 0 && annexb[i + 3] == 1
        {
            let t = annexb[i + 4] & 0x1f;
            if t == 7 {
                has_sps = true;
            }
            if t == 8 {
                has_pps = true;
            }
            if has_sps && has_pps {
                return true;
            }
            4
        } else if annexb[i] == 0 && annexb[i + 1] == 0 && annexb[i + 2] == 1 {
            let t = annexb[i + 3] & 0x1f;
            if t == 7 {
                has_sps = true;
            }
            if t == 8 {
                has_pps = true;
            }
            if has_sps && has_pps {
                return true;
            }
            3
        } else {
            1
        };
        i += step;
    }
    has_sps && has_pps
}

/// 一帧已编码的下行数据
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub is_key: bool,
    pub has_param_set: bool,
    pub pts_us: u64,
}

impl EncodedFrame {
    /// 转成协议帧头需要的 flags
    pub fn protocol_flags(&self) -> u8 {
        let mut fl = 0u8;
        if self.is_key {
            fl |= f::KEY_FRAME;
        }
        if self.has_param_set {
            fl |= f::CONFIG;
        }
        fl
    }
}

// ---------------------------------------------------------------------------
// 帧队列（有界 + 丢帧保关键帧 + 判活）
// ---------------------------------------------------------------------------

/// 下行帧队列：采集侧只往这里丢，消费侧（协议层）取
///
/// 与安卓端 `McSendQueue` 同一个思路：队列满时丢非关键帧、保关键帧，
/// 否则丢掉的正是 IDR，接收端会一直黑屏到下一个 IDR。
pub struct FrameQueue {
    inner: Mutex<VecDeque<EncodedFrame>>,
    capacity: usize,
    key_reserve: usize,
    /// 最近一次入队时间（毫秒），watchdog 据此判活
    last_push_ms: AtomicU64,
    frames_in: AtomicU64,
    frames_out: AtomicU64,
    frames_dropped: AtomicU64,
}

impl FrameQueue {
    pub fn new(capacity: usize, key_reserve: usize) -> Self {
        Self {
            inner: Mutex::new(VecDeque::with_capacity(capacity)),
            capacity,
            key_reserve: key_reserve,
            last_push_ms: AtomicU64::new(0),
            frames_in: AtomicU64::new(0),
            frames_out: AtomicU64::new(0),
            frames_dropped: AtomicU64::new(0),
        }
    }

    /// 投递一帧（非阻塞，永不等待消费者）
    pub fn push(&self, frame: EncodedFrame) {
        let mut q = match self.inner.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        if q.len() >= self.capacity {
            // 腾位置：优先丢非关键帧
            let to_drop = self.capacity.saturating_sub(self.key_reserve).max(1);
            let mut dropped = 0usize;
            for _ in 0..to_drop {
                // 从后往前找第一个非关键帧
                if let Some(pos) = q.iter().rposition(|f| !f.is_key) {
                    q.remove(pos);
                    dropped += 1;
                } else {
                    break;
                }
            }
            self.frames_dropped
                .fetch_add(dropped as u64, Ordering::Relaxed);
        }
        q.push_back(frame);
        self.frames_in.fetch_add(1, Ordering::Relaxed);
        self.last_push_ms
            .store(now_ms(), Ordering::Relaxed);
    }

    /// 取出一帧
    pub fn pop(&self) -> Option<EncodedFrame> {
        let mut q = match self.inner.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        let f = q.pop_front();
        if f.is_some() {
            self.frames_out.fetch_add(1, Ordering::Relaxed);
        }
        f
    }

    pub fn backlog(&self) -> usize {
        self.inner.lock().map(|q| q.len()).unwrap_or(0)
    }

    pub fn last_push_ms(&self) -> u64 {
        self.last_push_ms.load(Ordering::Relaxed)
    }

    /// 看门狗：`timeout_ms` 内没有新帧进来即判定下行卡住
    pub fn is_stalled(&self, timeout_ms: u64) -> bool {
        let last = self.last_push_ms();
        if last == 0 {
            return false; // 还没开始推，不算卡
        }
        now_ms().saturating_sub(last) > timeout_ms
    }

    pub fn stats(&self) -> (u64, u64, u64) {
        (
            self.frames_in.load(Ordering::Relaxed),
            self.frames_out.load(Ordering::Relaxed),
            self.frames_dropped.load(Ordering::Relaxed),
        )
    }
}

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// GStreamer 编码器（仅在启用 gstreamer-decoder 时编译）
// ---------------------------------------------------------------------------

/// 下行编码器：持有 GStreamer 管道，把编码后的 Annex-B 帧塞进 [FrameQueue]
#[cfg(feature = "gstreamer-decoder")]
pub struct DownlinkEncoder {
    /// 0.22 的 `gst::parse::launch` 返回的是 Element，这里 downcast 成 Bin
    /// 以便用 `by_name` 取到我们挂回调的 appsink
    pipeline: gst::Bin,
    queue: Arc<FrameQueue>,
    description: String,
    capability: DownlinkCapability,
}

#[cfg(feature = "gstreamer-decoder")]
mod gst_impl {
    use super::*;
    use gstreamer as gst;
    use gstreamer::prelude::*;
    use gstreamer_app as gst_app;

    impl DownlinkEncoder {
        /// 探测本机可用的采集源与编码器
        pub fn probe() -> DownlinkCapability {
            let _ = gst::init();
            DownlinkCapability {
                d3d11_capture: gst::ElementFactory::find("d3d11screencapturesrc").is_some(),
                gdi_capture: gst::ElementFactory::find("gdiscreencapsrc").is_some(),
                nvenc: gst::ElementFactory::find("nvh264enc").is_some(),
                qsv: gst::ElementFactory::find("qsvh264enc").is_some(),
                x264: gst::ElementFactory::find("x264enc").is_some(),
            }
        }

        /// 启动下行编码
        pub fn start(
            region: CaptureRegion,
            params: DownlinkParams,
            queue_capacity: usize,
        ) -> Result<Self, String> {
            let cap = Self::probe();
            if !cap.can_encode() {
                return Err(format!(
                    "本机缺少下行推流所需组件（{}）：需要屏幕采集源与 H.264 编码器",
                    cap.describe()
                ));
            }
            gst::init().map_err(|e| format!("GStreamer 初始化失败: {}", e))?;

            let desc = build_description(&cap, &region, &params)?;
            let pipeline_el = gst::parse::launch(&desc)
                .map_err(|e| format!("下行管道构建失败: {}\n管道: {}", e, desc))?;
            let pipeline = pipeline_el
                .clone()
                .downcast::<gst::Bin>()
                .map_err(|_| "下行管道不是 Bin，无法取元素")?;

            let sink_el = pipeline
                .by_name("downlink_sink")
                .ok_or("管道里找不到 downlink_sink")?;
            let appsink = sink_el
                .downcast::<gst_app::AppSink>()
                .map_err(|_| "downlink_sink 不是 AppSink")?;

            // 消费端只管往队列里塞，队列满就丢非关键帧（见 FrameQueue::push），
            // 绝不在这里阻塞——否则会反压到采集，整条链路停摆。
            let queue = Arc::new(FrameQueue::new(queue_capacity, 4));
            let q = queue.clone();
            appsink.set_callbacks(
                gst_app::AppSinkCallbacks::builder()
                    .new_sample(move |sink| {
                        // 0.22 里 pull_sample 返回 Result 而不是 Option
                        let sample = match sink.pull_sample() {
                            Ok(s) => s,
                            Err(_) => return Ok(gst::FlowSuccess::Ok),
                        };
                        if let Some(buf) = sample.buffer() {
                            if let Ok(map) = buf.map_readable() {
                                let data = map.as_slice().to_vec();
                                let is_key = contains_idr(&data);
                                let has_ps = contains_param_set(&data);
                                q.push(EncodedFrame {
                                    data,
                                    is_key,
                                    has_param_set: has_ps,
                                    pts_us: now_ms(),
                                });
                            }
                        }
                        Ok(gst::FlowSuccess::Ok)
                    })
                    .build(),
            );

            pipeline
                .set_state(gst::State::Playing)
                .map_err(|e| format!("管道启动失败: {}", e))?;

            Ok(Self {
                pipeline,
                queue,
                description: desc,
                capability: cap,
            })
        }

        /// 取出下一帧（供协议层发送）
        pub fn next_frame(&self) -> Option<EncodedFrame> {
            self.queue.pop()
        }

        /// 队列积压
        pub fn backlog(&self) -> usize {
            self.queue.backlog()
        }

        /// 看门狗：超时没出帧即判定下行卡住
        pub fn is_stalled(&self, timeout_ms: u64) -> bool {
            self.queue.is_stalled(timeout_ms)
        }

        /// 统计 (入队, 出队, 丢弃)
        pub fn stats(&self) -> (u64, u64, u64) {
            self.queue.stats()
        }

        pub fn description(&self) -> &str {
            &self.description
        }

        pub fn capability(&self) -> &DownlinkCapability {
            &self.capability
        }

        /// 停止
        pub fn stop(self) {
            let _ = self.pipeline.set_state(gst::State::Null);
        }
    }
}

/// 便捷函数：按参数生成协议帧（供 I/O 层直接使用）
pub fn wrap_protocol_frame(frame: &EncodedFrame) -> (u8, u8, Vec<u8>) {
    (
        msg::DESKTOP_FRAME,
        stream::DOWN_VIDEO,
        frame.data.clone(),
    )
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn cap(d3d: bool, gdi: bool, nvenc: bool, qsv: bool, x264: bool) -> DownlinkCapability {
        DownlinkCapability { d3d11_capture: d3d, gdi_capture: gdi, nvenc, qsv, x264 }
    }

    #[test]
    fn 能力探测_优先NVENC和DXGI() {
        let c = cap(true, true, true, true, true);
        assert_eq!(c.capture_source(), Some("d3d11screencapturesrc"));
        assert_eq!(c.encoder(), Some("nvh264enc"));
        assert!(c.can_encode());
    }

    #[test]
    fn 能力探测_无NVENC时降级到QSV() {
        let c = cap(true, true, false, true, true);
        assert_eq!(c.encoder(), Some("qsvh264enc"));
    }

    #[test]
    fn 能力探测_只有软编时降级到x264() {
        let c = cap(true, false, false, false, true);
        assert_eq!(c.encoder(), Some("x264enc"));
    }

    #[test]
    fn 能力探测_没有DXGI时用GDI兜底() {
        let c = cap(false, true, true, false, false);
        assert_eq!(c.capture_source(), Some("gdiscreencapsrc"));
        assert!(c.can_encode());
    }

    #[test]
    fn 能力探测_缺采集源或编码器都不能用() {
        assert!(!cap(false, false, true, true, true).can_encode());
        assert!(!cap(true, true, false, false, false).can_encode());
    }

    fn params() -> DownlinkParams {
        DownlinkParams { width: 1920, height: 1080, fps: 15, bitrate_bps: 3_000_000 }
    }

    #[test]
    fn 管道描述含DXGI采集与NVENC编码() {
        let d = build_description(&cap(true, true, true, false, false), &CaptureRegion { x: 0, y: 0, width: 1920, height: 1080 }, &params()).unwrap();
        assert!(d.contains("d3d11screencapturesrc"));
        assert!(d.contains("nvh264enc"));
        assert!(d.contains("h264parse"));
        assert!(d.contains("appsink"));
        assert!(d.contains("width=1920"), "目标分辨率必须写进管道: {}", d);
        assert!(d.contains("height=1080"));
        assert!(d.contains("framerate=15/1"));
        assert!(d.contains("bitrate=3000"), "码率 kbps: {}", d);
        assert!(d.contains("gop-size=30"), "GOP 应为 2 秒: {}", d);
    }

    #[test]
    fn 管道描述_带裁剪坐标() {
        let r = CaptureRegion { x: -1920, y: 0, width: 1280, height: 720 };
        let d = build_description(&cap(true, true, true, false, false), &r, &params()).unwrap();
        assert!(d.contains("crop-x=-1920"), "{}", d);
        assert!(d.contains("crop-width=1280"));
    }

    #[test]
    fn 管道描述_GDI源不带裁剪参数() {
        let d = build_description(
            &cap(false, true, true, false, false),
            &CaptureRegion { x: 100, y: 200, width: 800, height: 600 },
            &params(),
        )
        .unwrap();
        assert!(d.contains("gdiscreencapsrc"));
        assert!(!d.contains("crop-x"), "GDI 源不认 crop 参数: {}", d);
    }

    #[test]
    fn 管道描述_缺少组件要报错而不是静默降级() {
        assert!(build_description(&cap(false, false, false, false, false), &CaptureRegion { x: 0, y: 0, width: 1920, height: 1080 }, &params()).is_err());
    }

    // ---- Annex-B 分析 ----

    #[test]
    fn 识别IDR() {
        // 00 00 00 01 65 ... （NAL type 5）
        let idr: Vec<u8> = vec![0, 0, 0, 1, 0x65, 0x88, 0x84];
        assert!(contains_idr(&idr));
        let p: Vec<u8> = vec![0, 0, 0, 1, 0x41, 0x9a];
        assert!(!contains_idr(&p));
    }

    #[test]
    fn 识别三字节起始码的IDR() {
        let idr: Vec<u8> = vec![0, 0, 1, 0x65, 0x88];
        assert!(contains_idr(&idr));
    }

    #[test]
    fn 识别参数集() {
        // SPS + PPS
        let au: Vec<u8> = vec![
            0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x1f, // SPS (type 7)
            0, 0, 0, 1, 0x68, 0xce, 0x06, 0xe2, // PPS (type 8)
            0, 0, 0, 1, 0x65, 0x88, // IDR
        ];
        assert!(contains_param_set(&au));
        assert!(contains_idr(&au));
        let no_ps: Vec<u8> = vec![0, 0, 0, 1, 0x41, 0x9a, 0x01];
        assert!(!contains_param_set(&no_ps));
    }

    #[test]
    fn 空数据不能误判() {
        assert!(!contains_idr(&[]));
        assert!(!contains_param_set(&[]));
        assert!(!contains_idr(&[0, 0, 0]));
    }

    #[test]
    fn 协议标志位映射() {
        let f = EncodedFrame { data: vec![1], is_key: true, has_param_set: true, pts_us: 0 };
        assert_eq!(f.protocol_flags(), f::KEY_FRAME | f::CONFIG);
        let f2 = EncodedFrame { data: vec![1], is_key: false, has_param_set: false, pts_us: 0 };
        assert_eq!(f2.protocol_flags(), 0);
    }

    // ---- 帧队列 ----

    fn ef(key: bool) -> EncodedFrame {
        EncodedFrame { data: vec![0u8; 16], is_key: key, has_param_set: false, pts_us: 0 }
    }

    #[test]
    fn 队列先进先出() {
        let q = FrameQueue::new(8, 2);
        q.push(ef(false));
        q.push(ef(true));
        assert!(q.pop().unwrap().is_key == false);
        assert!(q.pop().unwrap().is_key == true);
        assert!(q.pop().is_none());
    }

    #[test]
    fn 队列满时丢非关键帧保关键帧() {
        let q = FrameQueue::new(8, 4);
        for _ in 0..8 {
            q.push(ef(false));
        }
        q.push(ef(true));
        let (_, _, dropped) = q.stats();
        assert!(dropped > 0, "应丢弃若干旧帧");
        assert!(q.backlog() <= 8, "队列必须有界");
        // 关键帧必须还在队列里
        let mut found_key = false;
        while let Some(f) = q.pop() {
            if f.is_key {
                found_key = true;
            }
        }
        assert!(found_key, "关键帧不能被丢掉，否则接收端会黑屏到下一个 IDR");
    }

    #[test]
    fn 队列统计正确() {
        let q = FrameQueue::new(8, 2);
        q.push(ef(false));
        q.push(ef(false));
        q.pop();
        let (i, o, _) = q.stats();
        assert_eq!(2, i);
        assert_eq!(1, o);
    }

    #[test]
    fn 看门狗_没推过不算卡() {
        let q = FrameQueue::new(8, 2);
        assert!(!q.is_stalled(1000));
    }

    #[test]
    fn 虚拟桌面区域应为正尺寸() {
        let r = CaptureRegion::virtual_desktop();
        assert!(r.width >= 2 && r.height >= 2, "虚拟桌面尺寸异常: {:?}", r);
    }

    /// 真实跑一次下行管道：确认 DXGI 采集 + NVENC 硬编在本机确实能出帧。
    ///
    /// 默认跳过（需要真实屏幕与 GStreamer 运行时），手动执行：
    /// ```text
    /// cargo test -p training-teaching-system --features role-teacher \
    ///     --bin training-teaching-system mc_downlink::tests::真实下行编码 -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "需要真实屏幕与 GStreamer 运行时"]
    fn 真实下行编码能产出帧() {
        let cap = DownlinkEncoder::probe();
        println!("能力: {}", cap.describe());
        if !cap.can_encode() {
            panic!("本机不具备下行编码能力，无法验证");
        }

        let region = CaptureRegion::virtual_desktop();
        // 用协商结果的典型值即可，这里只验证链路通不通
        let params = DownlinkParams {
            width: 1280,
            height: 720,
            fps: 15,
            bitrate_bps: 2_000_000,
        };
        let enc = DownlinkEncoder::start(region, params, 32).expect("下行编码器启动失败");
        println!("管道: {}", enc.description());

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut frames = 0u32;
        let mut keys = 0u32;
        let mut bytes = 0usize;
        let mut first_at: Option<std::time::Duration> = None;
        let t0 = std::time::Instant::now();

        while std::time::Instant::now() < deadline && frames < 60 {
            match enc.next_frame() {
                Some(f) => {
                    if first_at.is_none() {
                        first_at = Some(t0.elapsed());
                    }
                    if f.is_key {
                        keys += 1;
                    }
                    bytes += f.data.len();
                    frames += 1;
                }
                None => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }

        let (qin, qout, qdrop) = enc.stats();
        println!(
            "10 秒内取到 {} 帧（关键帧 {}），共 {} KB；首帧耗时 {:?}；队列 入/出/丢 = {}/{}/{}；积压 {}",
            frames,
            keys,
            bytes / 1024,
            first_at,
            qin,
            qout,
            qdrop,
            enc.backlog()
        );
        enc.stop();

        assert!(frames > 0, "10 秒内一帧都没产出，下行管道没有工作");
        assert!(
            keys > 0,
            "没有关键帧，手机端无法起播（会一直黑屏到下一个 IDR）"
        );
    }
}
