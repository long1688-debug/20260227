// ============================================================================
// 移动操控协议 I/O：增量帧解析（重写版 P1/P2）
//
// TCP 是字节流，一个帧可能被拆到任意多次读取里，也可能一次读取带多个帧。
// 解析器必须自己处理这些边界，否则会出现**字节流错位**——一旦错位，
// 后面每一帧都会被判成「魔数不匹配」，连接直接断掉，而且极难复现。
//
// 旧实现正是没做这件事：`read_exact` 之外没有任何边界处理，
// 一旦某次读到半个帧就永久错位（这与 P0 记录的"魔数不匹配 → 连接关闭"一致）。
//
// 本模块只做解析，不含 socket，可单测。
// ============================================================================

use crate::mc_protocol::{decode_header, ProtocolError, HEADER_SIZE, MAX_PAYLOAD};

/// 解析出来的一帧
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub msg_type: u8,
    pub flags: u8,
    pub stream: u8,
    pub payload: Vec<u8>,
}

impl DecodedFrame {
    /// 是否关键帧
    pub fn is_key_frame(&self) -> bool {
        self.flags & crate::mc_protocol::flags::KEY_FRAME != 0
    }

    /// 是否带参数集（SPS/PPS）
    pub fn has_param_set(&self) -> bool {
        self.flags & crate::mc_protocol::flags::CONFIG != 0
    }
}

/// 增量帧解析器
///
/// 用法：每次从 socket 读到数据就 [push]，然后循环 [next_frame] 直到返回
/// `Ok(None)`（说明缓冲区里凑不出完整帧，等下次读）。
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
    /// 缓存上限：帧头声明超长时立刻报错，不等数据，避免被恶意长度撑爆内存
    max_buffered: usize,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            // 一个满尺寸帧（9 字节头 + 8MB）再留一点余量
            max_buffered: HEADER_SIZE + MAX_PAYLOAD + 1024,
        }
    }

    /// 追加收到的字节
    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// 缓冲区里尚未解析的字节数
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    /// 取出下一个完整帧；`Ok(None)` 表示数据还不够
    pub fn next_frame(&mut self) -> Result<Option<DecodedFrame>, ProtocolError> {
        if self.buf.len() < HEADER_SIZE {
            return Ok(None);
        }

        // 头已完整，先看声明的长度是否离谱——不等数据就直接判错
        let header = decode_header(&self.buf[..HEADER_SIZE])?;

        let total = HEADER_SIZE + header.payload_len;
        if self.buf.len() < total {
            return Ok(None);
        }

        let payload = self.buf[HEADER_SIZE..total].to_vec();
        self.buf.drain(..total);

        Ok(Some(DecodedFrame {
            msg_type: header.msg_type,
            flags: header.flags,
            stream: header.stream_id,
            payload,
        }))
    }

    /// 批量取出当前能解析出的所有帧
    pub fn drain(&mut self) -> Result<Vec<DecodedFrame>, ProtocolError> {
        let mut out = Vec::new();
        while let Some(f) = self.next_frame()? {
            out.push(f);
        }
        Ok(out)
    }

    /// 缓冲区异常膨胀（正常情况下不应超过一帧的大小）时复位，避免内存泄漏
    pub fn reset_if_oversized(&mut self) -> bool {
        if self.buf.len() > self.max_buffered {
            self.buf.clear();
            true
        } else {
            false
        }
    }

    /// 连接复用时清空残留（重连后不能带上一条连接的半个帧）
    pub fn reset(&mut self) {
        self.buf.clear();
    }
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;
    use crate::mc_protocol::{encode_frame, flags as f, msg, stream};

    fn frame(msg_type: u8, flags: u8, stream_id: u8, payload: &[u8]) -> Vec<u8> {
        encode_frame(msg_type, flags, stream_id, payload)
    }

    #[test]
    fn 空输入时不产出帧() {
        let mut d = FrameDecoder::new();
        assert!(d.next_frame().unwrap().is_none());
        assert_eq!(0, d.buffered());
    }

    #[test]
    fn 单帧一次读完() {
        let mut d = FrameDecoder::new();
        d.push(&frame(msg::MEDIA_FRAME, f::KEY_FRAME, stream::UP_VIDEO, &[1, 2, 3]));
        let fr = d.next_frame().unwrap().unwrap();
        assert_eq!(msg::MEDIA_FRAME, fr.msg_type);
        assert_eq!(f::KEY_FRAME, fr.flags);
        assert_eq!(stream::UP_VIDEO, fr.stream);
        assert_eq!(vec![1, 2, 3], fr.payload);
        assert!(fr.is_key_frame());
        assert_eq!(0, d.buffered());
    }

    #[test]
    fn 帧被拆到多次读取里也能拼回来() {
        let full = frame(msg::DESKTOP_FRAME, f::KEY_FRAME, stream::DOWN_VIDEO, &[7u8; 50]);
        let mut d = FrameDecoder::new();
        // 只给 4 个字节（半个起始码）
        d.push(&full[..4]);
        assert!(d.next_frame().unwrap().is_none());
        assert_eq!(4, d.buffered());
        // 再给 10 个
        d.push(&full[4..14]);
        assert!(d.next_frame().unwrap().is_none());
        // 剩下的全给
        d.push(&full[14..]);
        let fr = d.next_frame().unwrap().unwrap();
        assert_eq!(50, fr.payload.len());
        assert!(fr.is_key_frame());
        assert_eq!(0, d.buffered());
    }

    #[test]
    fn 逐字节喂也能拼出完整帧() {
        let full = frame(msg::HEARTBEAT, 0, stream::CONTROL, &[]);
        let mut d = FrameDecoder::new();
        for (i, b) in full.iter().enumerate() {
            d.push(&[*b]);
            let got = d.next_frame().unwrap();
            if i < full.len() - 1 {
                assert!(got.is_none(), "第 {} 字节时不该产出帧", i);
            } else {
                assert!(got.is_some());
            }
        }
    }

    #[test]
    fn 一次读取含多帧要能全部取出() {
        let mut data = Vec::new();
        data.extend(frame(msg::HEARTBEAT, 0, stream::CONTROL, &[]));
        data.extend(frame(msg::MEDIA_FRAME, 0, stream::UP_VIDEO, &[1]));
        data.extend(frame(msg::MEDIA_FRAME, f::KEY_FRAME, stream::UP_VIDEO, &[2, 3]));

        let mut d = FrameDecoder::new();
        d.push(&data);
        let frames = d.drain().unwrap();
        assert_eq!(3, frames.len());
        assert_eq!(msg::HEARTBEAT, frames[0].msg_type);
        assert_eq!(vec![1], frames[1].payload);
        assert!(frames[2].is_key_frame());
        assert_eq!(0, d.buffered());
    }

    #[test]
    fn 多帧加上末尾半帧能正确处理() {
        let mut data = Vec::new();
        data.extend(frame(msg::HEARTBEAT, 0, stream::CONTROL, &[9]));
        data.extend(frame(msg::MEDIA_FRAME, 0, stream::UP_VIDEO, &[1, 2, 3, 4]));
        let tail = frame(msg::MEDIA_FRAME, 0, stream::UP_VIDEO, &[5]);
        data.extend(&tail[..5]); // 半个帧

        let mut d = FrameDecoder::new();
        d.push(&data);
        let frames = d.drain().unwrap();
        assert_eq!(2, frames.len());
        assert_eq!(5, d.buffered(), "剩下的半个帧应留在缓冲区里等下次");
    }

    #[test]
    fn 魔数错立刻报错而不是等数据() {
        let mut d = FrameDecoder::new();
        let mut bad = frame(msg::HEARTBEAT, 0, stream::CONTROL, &[]);
        bad[0] = 0xFF;
        d.push(&bad);
        assert!(matches!(
            d.next_frame().unwrap_err(),
            ProtocolError::BadMagic(_)
        ));
    }

    #[test]
    fn 头里的超长声明要立刻报错() {
        let mut d = FrameDecoder::new();
        let mut bad = frame(msg::MEDIA_FRAME, 0, stream::UP_VIDEO, &[]);
        bad[5] = 0x7F; // 长度最高字节
        d.push(&bad);
        assert!(matches!(
            d.next_frame().unwrap_err(),
            ProtocolError::PayloadTooLarge(_)
        ));
    }

    #[test]
    fn reset能清掉残留的半个帧() {
        let full = frame(msg::MEDIA_FRAME, 0, stream::UP_VIDEO, &[1, 2, 3]);
        let mut d = FrameDecoder::new();
        d.push(&full[..HEADER_SIZE]);
        assert!(d.buffered() > 0);
        d.reset();
        assert_eq!(0, d.buffered());
        assert!(d.next_frame().unwrap().is_none());
    }

    #[test]
    fn 缓冲区异常膨胀会复位() {
        let mut d = FrameDecoder::new();
        assert!(!d.reset_if_oversized());
        // 超过「帧头 + 满帧负载 + 余量」的阈值，说明字节流已经错位，不能继续攒
        d.push(&vec![0u8; HEADER_SIZE + MAX_PAYLOAD + 4096]);
        assert!(d.reset_if_oversized());
        assert_eq!(0, d.buffered());
    }

    #[test]
    fn 参数集标志识别() {
        let mut d = FrameDecoder::new();
        d.push(&frame(
            msg::DESKTOP_FRAME,
            f::KEY_FRAME | f::CONFIG,
            stream::DOWN_VIDEO,
            &[0],
        ));
        let fr = d.next_frame().unwrap().unwrap();
        assert!(fr.is_key_frame());
        assert!(fr.has_param_set());
    }

    #[test]
    fn 大负载往返不丢数据() {
        let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let bytes = frame(msg::DESKTOP_FRAME, f::KEY_FRAME, stream::DOWN_VIDEO, &payload);
        // 故意分 3 次推送
        let mut d = FrameDecoder::new();
        let third = bytes.len() / 3;
        d.push(&bytes[..third]);
        d.push(&bytes[third..third * 2]);
        assert!(d.next_frame().unwrap().is_none());
        d.push(&bytes[third * 2..]);
        let fr = d.next_frame().unwrap().unwrap();
        assert_eq!(payload.len(), fr.payload.len());
        assert!(payload == fr.payload, "大负载内容必须逐字节一致");
    }
}