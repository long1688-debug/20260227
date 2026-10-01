// ============================================================================
// 移动操控协议（重写版 P1）
//
// 单端口 TCP，控制与媒体同通道。自研私有协议，帧格式：
//
//   0      2        1        1        1             4                    N
//   +------+--------+--------+--------+-------------+--------------------+-----------------+
//   | magic| type   | flags  |stream |  payload_len|      payload       |
//   +------+--------+--------+--------+-------------+--------------------+-----------------+
//     u16    u8      u8       u8        u32           length 字节
//
// 设计约束（来自 P0 根因分析，必须严格遵守）：
//   1. 媒体通道**禁止**任何 base64 / JSON 兜底路径；没有消费者就丢帧并计数。
//   2. 发送端只能「投递到队列」，绝不允许在编码线程上阻塞写 socket。
//   3. 必须有「多久没成功发帧」的看门狗，超时主动重连并上报状态。
//
// 本模块只做纯逻辑（编解码 + 常量），不接编解码器、不含 I/O，便于单测。
// ============================================================================

/// 协议魔数 0x4D43（"MC" = Mobile Control）
pub const MAGIC: u16 = 0x4D43;

/// 帧头长度：magic(2) + type(1) + flags(1) + stream_id(1) + length(4)
pub const HEADER_SIZE: usize = 9;

/// 单帧负载上限。超过视为协议错误，直接断链（防止恶意/错乱的长度导致内存炸掉）
pub const MAX_PAYLOAD: usize = 8 * 1024 * 1024;

// ---------------------------------------------------------------------------
// 消息类型
// ---------------------------------------------------------------------------

pub mod msg {
    // ── 建链 ──
    /// 手机 → PC：握手，携带设备信息与能力集
    pub const CLIENT_HELLO: u8 = 0x01;
    /// PC → 手机：接受/拒绝 + 会话 id + 协商后的下行参数
    pub const CLIENT_ACK: u8 = 0x02;
    /// 手机 → PC：对 StartPull 的应答
    pub const START_PULL_ACK: u8 = 0x03;

    // ── 会话控制（服务端拉流）──
    /// PC → 手机：开始拉流
    pub const START_PULL: u8 = 0x10;
    /// PC → 手机：停止拉流
    pub const STOP_PULL: u8 = 0x11;
    /// 手机 → PC：已停止确认
    pub const STOP_PULL_ACK: u8 = 0x12;
    /// PC → 手机：请求一个关键帧
    pub const REQUEST_KEY_FRAME: u8 = 0x13;
    /// PC → 手机：重协商下行参数（手机旋转 / 教师端改画质预设）
    pub const RECONFIGURE_DOWNLINK: u8 = 0x14;

    // ── 媒体 ──
    /// PC → 手机：教师端桌面 H.264 访问单元
    pub const DESKTOP_FRAME: u8 = 0x20;
    /// 手机 → PC：摄像头 / 桌面 H.264 访问单元
    pub const MEDIA_FRAME: u8 = 0x50;

    // ── 控制与批注 ──
    /// 手机 → PC：输入事件（鼠标/键盘/滚轮）
    pub const INPUT_EVENT: u8 = 0x30;
    /// 手机 → PC：批注图元增量
    pub const ANNOTATION_OP: u8 = 0x60;
    /// PC → 手机：批注命令（清空/撤销同步）
    pub const ANNOTATION_CMD: u8 = 0x61;

    // ── 保活 ──
    pub const HEARTBEAT: u8 = 0x40;
    pub const HEARTBEAT_ACK: u8 = 0x41;
}

// ---------------------------------------------------------------------------
// 标志位
// ---------------------------------------------------------------------------

pub mod flags {
    /// 关键帧（IDR）
    pub const KEY_FRAME: u8 = 0x01;
    /// 参数集（SPS/PPS），必须随每个 IDR 一起发
    pub const CONFIG: u8 = 0x02;
    /// 分片首片（预留）
    pub const FRAG_FIRST: u8 = 0x04;
    /// 分片末片（预留）
    pub const FRAG_LAST: u8 = 0x08;
}

// ---------------------------------------------------------------------------
// 流通道
// ---------------------------------------------------------------------------

pub mod stream {
    pub const CONTROL: u8 = 0;
    /// 手机 → PC 视频
    pub const UP_VIDEO: u8 = 1;
    /// 手机 → PC 音频
    pub const UP_AUDIO: u8 = 2;
    /// PC → 手机 视频（教师端桌面）
    pub const DOWN_VIDEO: u8 = 3;
    /// 批注
    pub const ANNOTATION: u8 = 4;
}

// ---------------------------------------------------------------------------
// 保活参数
// ---------------------------------------------------------------------------

/// 心跳间隔
pub const HEARTBEAT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);
/// 连续这么多次心跳没收到任何数据即判定断链
pub const HEARTBEAT_TIMEOUT_TICKS: u32 = 3;

// ---------------------------------------------------------------------------
// 帧头
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub msg_type: u8,
    pub flags: u8,
    pub stream_id: u8,
    pub payload_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// 魔数不匹配：字节流错位或对端不是本协议
    BadMagic(u16),
    /// 头不够长
    IncompleteHeader,
    /// 负载长度超过上限
    PayloadTooLarge(usize),
    /// 消息类型未知
    UnknownMessage(u8),
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProtocolError::BadMagic(m) => write!(f, "魔数不匹配: 0x{:04X}", m),
            ProtocolError::IncompleteHeader => write!(f, "帧头不完整"),
            ProtocolError::PayloadTooLarge(n) => write!(f, "负载过长: {} 字节", n),
            ProtocolError::UnknownMessage(t) => write!(f, "未知消息类型: 0x{:02X}", t),
        }
    }
}

/// 序列化一个帧
pub fn encode_frame(msg_type: u8, flags: u8, stream_id: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.push(msg_type);
    out.push(flags);
    out.push(stream_id);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// 解析帧头（`buf` 至少要有 HEADER_SIZE 字节）
pub fn decode_header(buf: &[u8]) -> Result<FrameHeader, ProtocolError> {
    if buf.len() < HEADER_SIZE {
        return Err(ProtocolError::IncompleteHeader);
    }
    let magic = u16::from_be_bytes([buf[0], buf[1]]);
    if magic != MAGIC {
        return Err(ProtocolError::BadMagic(magic));
    }
    let payload_len =
        u32::from_be_bytes([buf[5], buf[6], buf[7], buf[8]]) as usize;
    if payload_len > MAX_PAYLOAD {
        return Err(ProtocolError::PayloadTooLarge(payload_len));
    }
    Ok(FrameHeader {
        msg_type: buf[2],
        flags: buf[3],
        stream_id: buf[4],
        payload_len,
    })
}

/// 校验消息类型是否已知（收到未知类型应当断链而不是忽略，否则两端状态会漂移）
pub fn is_known_message(msg_type: u8) -> bool {
    matches!(
        msg_type,
        msg::CLIENT_HELLO
            | msg::CLIENT_ACK
            | msg::START_PULL_ACK
            | msg::START_PULL
            | msg::STOP_PULL
            | msg::STOP_PULL_ACK
            | msg::REQUEST_KEY_FRAME
            | msg::RECONFIGURE_DOWNLINK
            | msg::DESKTOP_FRAME
            | msg::MEDIA_FRAME
            | msg::INPUT_EVENT
            | msg::ANNOTATION_OP
            | msg::ANNOTATION_CMD
            | msg::HEARTBEAT
            | msg::HEARTBEAT_ACK
    )
}

// ---------------------------------------------------------------------------
// 握手负载（ClientHello / ClientAck）
//
// 两端在握手里就把「下行按什么分辨率推」谈定，避免推流中途再猜。
// 详见规格文档 §5.0。
// ---------------------------------------------------------------------------

/// 客户端能力与显示参数
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientHello {
    pub device_id: u32,
    pub supports_camera: bool,
    pub supports_screen: bool,
    pub supports_audio: bool,
    pub supports_hevc: bool,
    /// 手机屏幕宽高（像素），用于协商下行分辨率
    pub screen_width: u32,
    pub screen_height: u32,
    pub screen_density: u32,
    /// 当前是否横屏
    pub landscape: bool,
}

/// 服务端协商出的下行参数
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownlinkParams {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
}

impl DownlinkParams {
    /// 按双方分辨率自适应（规格 §5.0）：
    ///
    /// 1. 采集源（教师端桌面/虚拟桌面）按等比缩放
    /// 2. 宽封顶 1920（H.264 编码开销与教师端 UI 分辨率的平衡点）
    /// 3. 与手机**可用显示区域**取交集：横屏时可用区是「长边 × 短边」，
    ///    竖屏时是「短边 × 长边」—— 竖屏手机的 3200 是纵向长度，
    ///    能横向铺开的宽度只有 1440，所以竖屏必须按短边收敛，否则画面被裁
    /// 4. 码率 = 像素数 × 帧率 × 0.1 bpp（1080p@15 约 3.1Mbps，720p@15 约 1.4Mbps）
    pub fn negotiate(src_w: u32, src_h: u32, hello: &ClientHello) -> Self {
        const MAX_WIDTH: u32 = 1920;
        const FPS: u32 = 15;
        const BITS_PER_PIXEL: f64 = 0.1;

        if src_w == 0 || src_h == 0 {
            return Self { width: 0, height: 0, fps: FPS, bitrate_bps: 500_000 };
        }

        let long = hello.screen_width.max(hello.screen_height);
        let short = hello.screen_width.min(hello.screen_height);
        let (usable_w, usable_h) = if hello.landscape {
            (long, short)
        } else {
            (short, long)
        };
        // 手机没上报有效分辨率时不做收敛，只按 1920 封顶
        let (usable_w, usable_h) = if usable_w == 0 || usable_h == 0 {
            (u32::MAX, u32::MAX)
        } else {
            (usable_w, usable_h)
        };

        // 单一缩放系数同时受「手机可用区」「1920 封顶」「不放大」三者约束，
        // 保证宽高比不被破坏
        let scale = (usable_w as f64 / src_w as f64)
            .min(usable_h as f64 / src_h as f64)
            .min(MAX_WIDTH as f64 / src_w as f64)
            .min(1.0);
        let w = (((src_w as f64 * scale).round() as u32).max(2)) & !1;
        let h = (((src_h as f64 * scale).round() as u32).max(2)) & !1;

        let bitrate = (w as f64 * h as f64 * FPS as f64 * BITS_PER_PIXEL).round() as u32;
        Self {
            width: w,
            height: h,
            fps: FPS,
            bitrate_bps: bitrate.clamp(500_000, 8_000_000),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 帧编解码往返一致() {
        let payload = vec![1u8, 2, 3, 4, 5];
        let buf = encode_frame(msg::MEDIA_FRAME, flags::KEY_FRAME, stream::UP_VIDEO, &payload);
        assert_eq!(buf.len(), HEADER_SIZE + payload.len());
        let h = decode_header(&buf).unwrap();
        assert_eq!(h.msg_type, msg::MEDIA_FRAME);
        assert_eq!(h.flags, flags::KEY_FRAME);
        assert_eq!(h.stream_id, stream::UP_VIDEO);
        assert_eq!(h.payload_len, payload.len());
        assert_eq!(&buf[HEADER_SIZE..], &payload[..]);
    }

    #[test]
    fn 空负载也能编解码() {
        let buf = encode_frame(msg::HEARTBEAT, 0, stream::CONTROL, &[]);
        assert_eq!(buf.len(), HEADER_SIZE);
        let h = decode_header(&buf).unwrap();
        assert_eq!(h.payload_len, 0);
        assert_eq!(h.msg_type, msg::HEARTBEAT);
    }

    #[test]
    fn 魔数错误要能报出来() {
        let mut buf = encode_frame(msg::HEARTBEAT, 0, stream::CONTROL, &[]);
        buf[0] = 0x00;
        let err = decode_header(&buf).unwrap_err();
        assert!(matches!(err, ProtocolError::BadMagic(_)));
    }

    #[test]
    fn 头不完整要能报出来() {
        let buf = encode_frame(msg::HEARTBEAT, 0, stream::CONTROL, &[1, 2, 3]);
        assert!(matches!(
            decode_header(&buf[..4]).unwrap_err(),
            ProtocolError::IncompleteHeader
        ));
    }

    #[test]
    fn 超长负载要拒掉() {
        let mut header = Vec::new();
        header.extend_from_slice(&MAGIC.to_be_bytes());
        header.push(msg::MEDIA_FRAME);
        header.push(0);
        header.push(stream::UP_VIDEO);
        header.extend_from_slice(&(MAX_PAYLOAD as u32 + 1).to_be_bytes());
        assert!(matches!(
            decode_header(&header).unwrap_err(),
            ProtocolError::PayloadTooLarge(_)
        ));
    }

    #[test]
    fn 已知消息类型校验() {
        assert!(is_known_message(msg::CLIENT_HELLO));
        assert!(is_known_message(msg::START_PULL));
        assert!(is_known_message(msg::ANNOTATION_OP));
        assert!(!is_known_message(0xFE));
    }

    #[test]
    fn 桌面1080p推手机竖屏时按短边收敛() {
        // 1440x3200 的手机竖屏：桌面 1920x1080 推过去不能超过手机短边
        let hello = ClientHello {
            screen_width: 1440,
            screen_height: 3200,
            landscape: false,
            ..Default::default()
        };
        let p = DownlinkParams::negotiate(1920, 1080, &hello);
        assert_eq!(p.width, 1440); // 手机长边
        assert!(p.height <= 1440, "竖屏高度不能超过手机短边，实际 {}", p.height);
    }

    #[test]
    fn 桌面分辨率宽封顶1920() {
        let hello = ClientHello {
            screen_width: 2560,
            screen_height: 1440,
            landscape: true,
            ..Default::default()
        };
        let p = DownlinkParams::negotiate(3840, 2160, &hello);
        assert_eq!(p.width, 1920);
        assert_eq!(p.height, 1080);
    }

    #[test]
    fn 小屏手机不会被推到超出其分辨率() {
        let hello = ClientHello {
            screen_width: 1080,
            screen_height: 2400,
            landscape: false,
            ..Default::default()
        };
        let p = DownlinkParams::negotiate(1920, 1080, &hello);
        assert_eq!(p.width, 1080);
        assert!(p.height <= 1080);
    }

    #[test]
    fn 码率随像素数走且在合理区间() {
        let hello = ClientHello {
            screen_width: 2400,
            screen_height: 1080,
            landscape: true,
            ..Default::default()
        };
        let p1080 = DownlinkParams::negotiate(1920, 1080, &hello);
        assert!((3_000_000..5_000_000).contains(&p1080.bitrate_bps));

        let hello2 = ClientHello {
            screen_width: 1280,
            screen_height: 720,
            landscape: true,
            ..Default::default()
        };
        let p720 = DownlinkParams::negotiate(1280, 720, &hello2);
        assert!((1_000_000..3_000_000).contains(&p720.bitrate_bps));
        assert!(p720.bitrate_bps < p1080.bitrate_bps);
    }

    #[test]
    fn 宽高必须是偶数() {
        let hello = ClientHello {
            screen_width: 1367,
            screen_height: 999,
            landscape: true,
            ..Default::default()
        };
        let p = DownlinkParams::negotiate(1920, 1080, &hello);
        assert_eq!(p.width % 2, 0);
        assert_eq!(p.height % 2, 0);
    }
}