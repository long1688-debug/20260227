// ============================================================================
// 移动操控上行解码（重写版 P3）：安卓端 H.264 → 教师端原生窗口
//
// 与旧链路的根本区别：解码与渲染**完全脱离 WebView 主线程**。
//
// 旧版：Rust 转发 → Tauri IPC → WebView → WebCodecs 在主线程解码 → canvas
//       每一帧都要过一遍 JS 与 DOM，是「教师端投屏时卡顿」的主因
// 新版：Rust 收到帧 → GStreamer 硬解 → 原生窗口直接上屏，WebView 完全不参与
//
// 技术路线（P3 spike 实测结论）：
//   本机可用 nvh264dec（NVDEC 硬解）/ avdec_h264（软编兜底）/ d3d11videosink 渲染，
//   因此**零新增依赖**即可完成解码与显示。
//
//   注意：d3d11videosink 在本机 GStreamer 里**没有 window-handle 属性**，
//   无法渲染进我们自己创建的 HWND。因此 P3 采用 GStreamer 自建的原生窗口
//   （它是真正的 Win32 窗口，只是不受我们直接控制）。
//   代价：无法往同一窗口里叠加笔迹 —— 批注（P5）改用独立的透明置顶层窗口实现。
// ============================================================================

use crate::mc_downlink::now_ms;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "gstreamer-decoder")]
use gstreamer as gst;

/// 渲染目标
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderTarget {
    /// 原生窗口（生产用）
    Window { fullscreen: bool },
    /// 丢弃（测试/探针用，不弹窗）
    Fake,
}

/// 上行解码能力
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UplinkCapability {
    /// NVDEC 硬件解码
    pub nvdec: bool,
    /// QSV 硬件解码
    pub qsv: bool,
    /// 软解兜底
    pub software: bool,
    /// 原生渲染 sink
    pub d3d11sink: bool,
}

impl UplinkCapability {
    pub fn can_decode(&self) -> bool {
        self.nvdec || self.qsv || self.software
    }

    pub fn decoder(&self) -> Option<&'static str> {
        if self.nvdec {
            Some("nvh264dec")
        } else if self.qsv {
            Some("qsvh264dec")
        } else if self.software {
            Some("avdec_h264")
        } else {
            None
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "解码={} 渲染={}",
            self.decoder().unwrap_or("无"),
            if self.d3d11sink { "d3d11videosink" } else { "无" }
        )
    }
}

/// 构建上行解码管道描述
pub fn build_description(cap: &UplinkCapability, target: RenderTarget) -> Result<String, String> {
    let dec = cap
        .decoder()
        .ok_or_else(|| format!("本机没有可用的 H.264 解码器（{}）", cap.describe()))?;
    if matches!(target, RenderTarget::Window { .. }) && !cap.d3d11sink {
        return Err("本机缺少 d3d11videosink，无法做原生渲染".to_string());
    }
    let sink = match target {
        RenderTarget::Window { fullscreen } => {
            // 给 sink 命名，便于后续切换全屏时直接 by_name 取到
            if fullscreen {
                "d3d11videosink name=sink fullscreen=true force-aspect-ratio=true"
            } else {
                "d3d11videosink name=sink force-aspect-ratio=true"
            }
        }
        RenderTarget::Fake => "fakesink sync=false",
    };
    Ok(format!(
        "appsrc name=upstream_src is-live=true format=time do-timestamp=true ! \
         h264parse ! \
         {dec} ! \
         videoconvert ! \
         {sink}"
    ))
}

/// 一帧上行媒体的入队结果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedResult {
    /// 已投递给解码器
    Accepted,
    /// 队列满，丢弃（保关键帧的设计见 mc_downlink::FrameQueue）
    Dropped,
    /// 解码器未就绪
    NotReady,
}

/// 上行解码器
#[cfg(feature = "gstreamer-decoder")]
pub struct McUplinkDecoder {
    pipeline: gst::Bin,
    src: gstreamer_app::AppSrc,
    stop: Arc<AtomicBool>,
    description: String,
    capability: UplinkCapability,
    frames_in: AtomicU64,
    frames_accepted: AtomicU64,
    frames_dropped: AtomicU64,
    last_feed_ms: AtomicU64,
}

#[cfg(feature = "gstreamer-decoder")]
mod gst_impl {
    use super::*;
    use gstreamer as gst;
    use gstreamer::prelude::*;

    impl McUplinkDecoder {
        /// 探测解码与渲染能力
        pub fn probe() -> UplinkCapability {
            let _ = gst::init();
            UplinkCapability {
                nvdec: gst::ElementFactory::find("nvh264dec").is_some(),
                qsv: gst::ElementFactory::find("qsvh264dec").is_some(),
                software: gst::ElementFactory::find("avdec_h264").is_some(),
                d3d11sink: gst::ElementFactory::find("d3d11videosink").is_some(),
            }
        }

        /// 启动解码器
        pub fn start(target: RenderTarget) -> Result<Self, String> {
            let cap = Self::probe();
            if !cap.can_decode() {
                return Err(format!("本机没有可用的 H.264 解码器（{}）", cap.describe()));
            }
            gst::init().map_err(|e| format!("GStreamer 初始化失败: {}", e))?;

            let desc = build_description(&cap, target)?;
            let pipeline = gst::parse::launch(&desc)
                .map_err(|e| format!("上行解码管道构建失败: {}\n管道: {}", e, desc))?;
            let bin = pipeline
                .clone()
                .downcast::<gst::Bin>()
                .map_err(|_| "上行管道不是 Bin")?;
            let src = bin
                .by_name("upstream_src")
                .ok_or("管道里找不到 appsrc")?
                .downcast::<gstreamer_app::AppSrc>()
                .map_err(|_| "upstream_src 不是 AppSrc")?;

            // 有界队列：解码跟不上时丢帧，而不是无限攒内存
            src.set_max_bytes(8 * 1024 * 1024);
            src.set_format(gst::Format::Time);

            pipeline
                .set_state(gst::State::Playing)
                .map_err(|e| format!("上行管道启动失败: {}", e))?;

            println!(
                "[移动操控][上行] 解码管道已启动（{}）: {}",
                cap.describe(),
                desc
            );

            Ok(Self {
                pipeline: bin,
                src,
                stop: Arc::new(AtomicBool::new(false)),
                description: desc,
                capability: cap,
                frames_in: AtomicU64::new(0),
                frames_accepted: AtomicU64::new(0),
                frames_dropped: AtomicU64::new(0),
                last_feed_ms: AtomicU64::new(0),
            })
        }

        /// 投喂一个 Annex-B 访问单元（非阻塞）
        pub fn feed(&self, annexb: &[u8]) -> FeedResult {
            if self.stop.load(Ordering::Relaxed) {
                return FeedResult::NotReady;
            }
            self.frames_in.fetch_add(1, Ordering::Relaxed);
            if annexb.is_empty() {
                return FeedResult::Dropped;
            }
            // 不手动设 PTS：管道里已开 do-timestamp=true，
            // GStreamer 会用「到达时间」打戳——这正是低延迟需要的行为
            // （用采集时间戳反而会累积编码/网络延迟）
            let buf = gst::Buffer::from_slice(annexb.to_vec());
            match self.src.push_buffer(buf) {
                Ok(_) => {
                    self.frames_accepted.fetch_add(1, Ordering::Relaxed);
                    self.last_feed_ms.store(now_ms(), Ordering::Relaxed);
                    FeedResult::Accepted
                }
                Err(_) => {
                    // appsrc 满 → 丢帧。这是背压设计的一部分，不是错误
                    self.frames_dropped.fetch_add(1, Ordering::Relaxed);
                    FeedResult::Dropped
                }
            }
        }

        /// 切换全屏
        pub fn set_fullscreen(&self, on: bool) {
            if let Some(sink) = self.pipeline.by_name("sink") {
                sink.set_property("fullscreen", on);
            }
        }

        /// 显示/隐藏原生窗口，**管道保持运行**。
        ///
        /// 断流时只隐藏、不拆管道：真机联调发现手机帧率不稳时，
        /// 拆了重建会让窗口反复闪，而且新管道必须等下一个 IDR 才能出画面。
        pub fn set_visible(&self, visible: bool) {
            if !visible {
                if let Some(sink) = self.pipeline.by_name("sink") {
                    sink.set_property("show", false);
                }
            } else {
                if let Some(sink) = self.pipeline.by_name("sink") {
                    sink.set_property("show", true);
                }
            }
        }

        /// 看门狗：这么久没喂帧即判定上行断了
        pub fn is_stalled(&self, timeout_ms: u64) -> bool {
            let last = self.last_feed_ms.load(Ordering::Relaxed);
            if last == 0 {
                return false;
            }
            now_ms().saturating_sub(last) > timeout_ms
        }

        pub fn stats(&self) -> (u64, u64, u64) {
            (
                self.frames_in.load(Ordering::Relaxed),
                self.frames_accepted.load(Ordering::Relaxed),
                self.frames_dropped.load(Ordering::Relaxed),
            )
        }

        pub fn description(&self) -> &str {
            &self.description
        }

        pub fn capability(&self) -> &UplinkCapability {
            &self.capability
        }

        /// 停止并销毁管道。只在服务停止时调用——断流用 `set_visible(false)`。
        pub fn stop(self) {
            self.stop.store(true, Ordering::Relaxed);
            let _ = self.src.end_of_stream();
            let _ = self.pipeline.set_state(gst::State::Null);
            println!("[移动操控][上行] 解码管道已停止");
        }
    }
}

/// 等待窗口稳定（打开/关闭全屏后给系统一点时间）
pub fn settle_after_fullscreen() {
    std::thread::sleep(Duration::from_millis(250));
}

/// 看门狗阈值：手机端编码器固定 12fps，超过这个时间没帧就认为上行断了
pub const UPLINK_STALL_TIMEOUT_MS: u64 = 3000;

/// 上行音频播放器（AAC → 解码 → 扬声器）
///
/// 与视频一样走 GStreamer，但单独一条管道——视频和音频是两个 appsrc，
/// 混在一个 pipeline 里需要额外的分流器，收益不大、复杂度明显上升。
#[cfg(feature = "gstreamer-decoder")]
pub struct McAudioPlayer {
    pipeline: gst::Bin,
    src: gstreamer_app::AppSrc,
    stop: Arc<AtomicBool>,
    frames_accepted: AtomicU64,
    frames_dropped: AtomicU64,
}

#[cfg(feature = "gstreamer-decoder")]
mod audio_impl {
    use super::*;
    use gstreamer as gst;
    use gstreamer::prelude::*;

    /// AAC 解码播放管道描述
    pub fn build_audio_description() -> String {
        format!(
            "appsrc name=audio_src is-live=true format=time do-timestamp=true ! \
             mpegaudioparse ! \
             avdec_aac ! \
             audioconvert ! \
             autoaudiosink sync=false"
        )
    }

    impl McAudioPlayer {
        /// 探测 AAC 解码与播放能力
        pub fn probe() -> bool {
            let _ = gst::init();
            gst::ElementFactory::find("avdec_aac").is_some()
                && gst::ElementFactory::find("autoaudiosink").is_some()
                && gst::ElementFactory::find("mpegaudioparse").is_some()
        }

        /// 启动音频播放
        pub fn start() -> Result<Self, String> {
            if !Self::probe() {
                return Err("本机缺少 AAC 解码/播放组件（avdec_aac / autoaudiosink）".to_string());
            }
            gst::init().map_err(|e| format!("GStreamer 初始化失败: {}", e))?;
            let desc = build_audio_description();
            let el = gst::parse::launch(&desc)
                .map_err(|e| format!("音频管道构建失败: {}\n管道: {}", e, desc))?;
            let bin = el
                .clone()
                .downcast::<gst::Bin>()
                .map_err(|_| "音频管道不是 Bin")?;
            let src = bin
                .by_name("audio_src")
                .ok_or("音频管道里找不到 appsrc")?
                .downcast::<gstreamer_app::AppSrc>()
                .map_err(|_| "audio_src 不是 AppSrc")?;
            src.set_max_bytes(2 * 1024 * 1024);
            src.set_format(gst::Format::Time);
            el.set_state(gst::State::Playing)
                .map_err(|e| format!("音频管道启动失败: {}", e))?;
            println!("[移动操控][上行] 音频播放管道已启动");
            Ok(Self {
                pipeline: bin,
                src,
                stop: Arc::new(AtomicBool::new(false)),
                frames_accepted: AtomicU64::new(0),
                frames_dropped: AtomicU64::new(0),
            })
        }

        /// 投喂一个 AAC 访问单元（ADTS 或裸 AAC 均可，交给 mpegaudioparse 识别）
        pub fn feed(&self, aac: &[u8]) -> FeedResult {
            if self.stop.load(Ordering::Relaxed) {
                return FeedResult::NotReady;
            }
            if aac.is_empty() {
                return FeedResult::Dropped;
            }
            let buf = gst::Buffer::from_slice(aac.to_vec());
            match self.src.push_buffer(buf) {
                Ok(_) => {
                    self.frames_accepted.fetch_add(1, Ordering::Relaxed);
                    FeedResult::Accepted
                }
                Err(_) => {
                    self.frames_dropped.fetch_add(1, Ordering::Relaxed);
                    FeedResult::Dropped
                }
            }
        }

        pub fn stats(&self) -> (u64, u64) {
            (
                self.frames_accepted.load(Ordering::Relaxed),
                self.frames_dropped.load(Ordering::Relaxed),
            )
        }

        /// 停止（不消费自身）。断流时反复调用，所以不能拿走所有权。
        pub fn shutdown(&self) {
            self.stop.store(true, Ordering::Relaxed);
            let _ = self.src.end_of_stream();
            let _ = self.pipeline.set_state(gst::State::Null);
            println!("[移动操控][上行] 音频播放已停止");
        }

        /// 停止并释放
        pub fn stop(self) {
            self.shutdown();
        }
    }
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn cap(nv: bool, qsv: bool, sw: bool, sink: bool) -> UplinkCapability {
        UplinkCapability { nvdec: nv, qsv: qsv, software: sw, d3d11sink: sink }
    }

    #[test]
    fn 解码器优先硬件() {
        assert_eq!(cap(true, true, true, true).decoder(), Some("nvh264dec"));
        assert_eq!(cap(false, true, true, true).decoder(), Some("qsvh264dec"));
        assert_eq!(cap(false, false, true, true).decoder(), Some("avdec_h264"));
        assert!(!cap(false, false, false, true).can_decode());
    }

    #[test]
    fn 窗口模式缺少渲染器要报错() {
        assert!(build_description(&cap(true, false, true, false), RenderTarget::Window { fullscreen: true }).is_err());
        // Fake 模式不需要渲染器
        assert!(build_description(&cap(true, false, true, false), RenderTarget::Fake).is_ok());
    }

    #[test]
    fn 管道描述含appsrc与解码器() {
        let d = build_description(&cap(true, false, true, true), RenderTarget::Window { fullscreen: true }).unwrap();
        assert!(d.contains("appsrc"));
        assert!(d.contains("h264parse"));
        assert!(d.contains("nvh264dec"));
        assert!(d.contains("d3d11videosink"));
        assert!(d.contains("fullscreen=true"));
    }

    #[test]
    fn 非全屏模式不带fullscreen属性() {
        let d = build_description(&cap(true, false, true, true), RenderTarget::Window { fullscreen: false }).unwrap();
        assert!(!d.contains("fullscreen=true"));
        assert!(d.contains("d3d11videosink"));
    }

    #[test]
    fn 测试模式用fakesink不弹窗() {
        let d = build_description(&cap(false, false, true, false), RenderTarget::Fake).unwrap();
        assert!(d.contains("fakesink"));
        assert!(!d.contains("d3d11videosink"));
    }

    /// 真实解码验证：本机用 NVENC 造一段 H.264，再喂给上行解码器。
    /// 用 fakesink，不弹窗。需要 GStreamer 运行时，默认跳过。
    #[test]
    #[ignore = "需要 GStreamer 运行时"]
    fn 真实上行解码能吃下本机编码的H264() {
        use gstreamer as gst;
        use gstreamer::prelude::*;

        let dec = McUplinkDecoder::start(RenderTarget::Fake).expect("解码器启动失败");
        println!("上行管道: {}", dec.description());

        // 造一段真实 H.264 流
        let enc_el = gst::parse::launch(
            "videotestsrc num-buffers=30 ! video/x-raw,width=1280,height=720,format=NV12 ! \
             nvh264enc ! h264parse ! appsink name=out max-buffers=5 drop=true sync=false",
        )
        .expect("编码管道失败");
        let appsink = enc_el
            .clone()
            .downcast::<gst::Bin>()
            .expect("不是 Bin")
            .by_name("out")
            .unwrap()
            .downcast::<gstreamer_app::AppSink>()
            .unwrap();
        enc_el.set_state(gst::State::Playing).unwrap();

        let mut fed = 0usize;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline && fed < 20 {
            if let Ok(sample) = appsink.pull_sample() {
                if let Some(buf) = sample.buffer() {
                    if let Ok(map) = buf.map_readable() {
                        let data = map.as_slice().to_vec();
                        let r = dec.feed(&data);
                        assert_eq!(FeedResult::Accepted, r, "帧应被解码器接受");
                        fed += 1;
                    }
                }
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let (i, a, dr) = dec.stats();
        println!(
            "投喂 {} 帧；统计 入={} 接受={} 丢弃={}；卡住={}",
            fed, i, a, dr, dec.is_stalled(UPLINK_STALL_TIMEOUT_MS)
        );
        dec.stop();
        enc_el.set_state(gst::State::Null).ok();

        assert!(fed >= 10, "没能造出足够的 H.264 帧（只造出 {}）", fed);
        assert_eq!(fed as u64, a, "所有投喂的帧都应被接受");
    }
}