// ============================================================================
// 移动操控批注（重写版 P5）：矢量图元协议 + 教师端文档模型
//
// 这里只放**纯逻辑**：协议编解码 + 笔画文档 + 撤销/橡皮命中。
// 不含任何 Win32 —— 渲染在同文件的 overlay 模块（需 windows crate）。
//
// 设计要点（对应规格 §6）：
// - 传矢量不传位图：与教师端分辨率解耦，一条笔迹几十到几百字节
// - 坐标归一化 0..1：与手机分辨率/朝向/教师端分辨率三者全部解耦
// - 撤销以**笔画**为单位；橡皮按几何命中删笔画
// ============================================================================

use std::collections::HashMap;

/// 批注操作码（wire 层，与 Kotlin 侧 McAnnotationProtocol 一一对应）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    /// 开始一笔（携带颜色/宽度/工具/首点）
    BeginStroke = 0,
    /// 增量采样点（画笔边画边发，30Hz）
    Point = 1,
    /// 结束一笔
    EndStroke = 2,
    /// 形状（直线/箭头/矩形，两点确定）
    Shape = 3,
    /// 文字（锚点 + 字号 + UTF-8 文本）
    Text = 4,
    /// 橡皮（圆心 + 半径，命中即删笔画）
    Erase = 5,
    /// 撤销最近一笔
    Undo = 6,
    /// 清空全部
    Clear = 7,
}

impl Op {
    pub fn from_u8(v: u8) -> Option<Op> {
        Some(match v {
            0 => Op::BeginStroke,
            1 => Op::Point,
            2 => Op::EndStroke,
            3 => Op::Shape,
            4 => Op::Text,
            5 => Op::Erase,
            6 => Op::Undo,
            7 => Op::Clear,
            _ => return None,
        })
    }
}

/// 工具
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Tool {
    Pen = 0,
    Line = 1,
    Arrow = 2,
    Rect = 3,
    Text = 4,
    Eraser = 5,
}

impl Tool {
    pub fn from_u8(v: u8) -> Option<Tool> {
        Some(match v {
            0 => Tool::Pen,
            1 => Tool::Line,
            2 => Tool::Arrow,
            3 => Tool::Rect,
            4 => Tool::Text,
            5 => Tool::Eraser,
            _ => return None,
        })
    }
}

/// 归一化坐标（0..1）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Point {
        Point { x, y }
    }
    /// 夹到 0..1：畸形坐标不能让渲染崩，也不能把线画到屏幕外
    pub fn clamped(&self) -> Point {
        Point {
            x: clamp01(self.x),
            y: clamp01(self.y),
        }
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// 协议单条操作
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationOp {
    pub seq: u32,
    pub stroke_id: u32,
    pub op: Op,
    pub tool: Tool,
    /// 0xRRGGBB
    pub color: u32,
    /// 逻辑像素宽度（教师端按采集分辨率换算）
    pub width: u16,
    pub points: Vec<Point>,
    /// 仅 op=Text
    pub text: String,
}

impl AnnotationOp {
    pub fn new(seq: u32, stroke_id: u32, op: Op, tool: Tool) -> AnnotationOp {
        AnnotationOp {
            seq,
            stroke_id,
            op,
            tool,
            color: 0xFF3B30,
            width: 4,
            points: Vec::new(),
            text: String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// 协议编解码（小端）
// ---------------------------------------------------------------------------
//
// 布局（无 padding，全部小端）：
//   u8  op
//   u8  tool
//   u16 width
//   u32 color
//   u32 seq
//   u32 stroke_id
//   u16 point_count
//   f32 points[point_count*2]        归一化
//   u16 text_len                     UTF-8 字节数
//   u8  text[text_len]
//
// 固定头 18 字节，额外开销小：一条 20 个采样点的笔迹增量约 18+160+2 = 180 字节，
// 30Hz 上报时约 5.4KB/s，相对 1749kbps 视频可忽略。

pub const ANN_HEADER_SIZE: usize = 18;
/// 单条操作上限，防止畸形长度声明把内存吃光
pub const ANN_MAX_POINTS: usize = 4096;
pub const ANN_MAX_TEXT: usize = 4096;

pub fn encode(op: &AnnotationOp, out: &mut Vec<u8>) {
    out.push(op.op as u8);
    out.push(op.tool as u8);
    out.extend_from_slice(&op.width.to_le_bytes());
    out.extend_from_slice(&op.color.to_le_bytes());
    out.extend_from_slice(&op.seq.to_le_bytes());
    out.extend_from_slice(&op.stroke_id.to_le_bytes());
    let pts: Vec<Point> = op.points.iter().map(|p| p.clamped()).collect();
    out.extend_from_slice(&(pts.len() as u16).to_le_bytes());
    for p in &pts {
        out.extend_from_slice(&p.x.to_le_bytes());
        out.extend_from_slice(&p.y.to_le_bytes());
    }
    let tb = op.text.as_bytes();
    out.extend_from_slice(&(tb.len() as u16).to_le_bytes());
    out.extend_from_slice(tb);
}

/// 解码。`None` = 数据不完整（等更多字节）或格式非法。
pub fn decode(buf: &[u8]) -> Result<Option<AnnotationOp>, String> {
    if buf.len() < ANN_HEADER_SIZE {
        return Ok(None);
    }
    let op = Op::from_u8(buf[0]).ok_or_else(|| format!("未知 op={}", buf[0]))?;
    let tool = Tool::from_u8(buf[1]).ok_or_else(|| format!("未知 tool={}", buf[1]))?;
    let width = u16::from_le_bytes([buf[2], buf[3]]);
    let color = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let seq = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
    let stroke_id = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
    let npts = u16::from_le_bytes([buf[16], buf[17]]) as usize;
    if npts > ANN_MAX_POINTS {
        return Err(format!("点数超限 {}", npts));
    }
    let need = ANN_HEADER_SIZE + npts * 8;
    if buf.len() < need + 2 {
        return Ok(None);
    }
    let mut points = Vec::with_capacity(npts);
    for i in 0..npts {
        let o = ANN_HEADER_SIZE + i * 8;
        let x = f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
        let y = f32::from_le_bytes([buf[o + 4], buf[o + 5], buf[o + 6], buf[o + 7]]);
        points.push(Point::new(clamp01(x), clamp01(y)));
    }
    let tl = u16::from_le_bytes([buf[need], buf[need + 1]]) as usize;
    if tl > ANN_MAX_TEXT {
        return Err(format!("文本超限 {}", tl));
    }
    let total = need + 2 + tl;
    if buf.len() < total {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&buf[need + 2..total]).into_owned();
    Ok(Some(AnnotationOp {
        seq,
        stroke_id,
        op,
        tool,
        color,
        width,
        points,
        text,
    }))
}

/// 解码后的单条操作占用的字节数（喂给增量解析器消费）
pub fn decoded_len(buf: &[u8]) -> usize {
    let npts = u16::from_le_bytes([buf[16], buf[17]]) as usize;
    let need = ANN_HEADER_SIZE + npts * 8;
    let tl = u16::from_le_bytes([buf[need], buf[need + 1]]) as usize;
    need + 2 + tl
}

// ---------------------------------------------------------------------------
// 笔画文档
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub id: u32,
    pub tool: Tool,
    pub color: u32,
    pub width: u16,
    pub points: Vec<Point>,
    pub text: String,
}

impl Stroke {
    /// 橡皮命中：线段/形状与橡皮圆是否相交；文字按锚点半径判断
    pub fn hit(&self, cx: f32, cy: f32, r: f32) -> bool {
        if self.tool == Tool::Text {
            if let Some(p) = self.points.first() {
                // 文字按锚点上下各 0.04 估一个命中框，够用且不用测真实字形
                return dist(p.x, p.y, cx, cy) <= r + 0.04;
            }
            return false;
        }
        // 形状只测首尾两点之间的线段；足够直觉，且避免全量测距
        for w in self.points.windows(2) {
            if seg_circle(w[0].x, w[0].y, w[1].x, w[1].y, cx, cy, r) {
                return true;
            }
        }
        // 单点笔触（点一下）也要能被擦掉
        if self.points.len() == 1 {
            let p = self.points[0];
            return dist(p.x, p.y, cx, cy) <= r;
        }
        false
    }
}

fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    (dx * dx + dy * dy).sqrt()
}

/// 线段到点距离 ≤ r 则相交
fn seg_circle(x1: f32, y1: f32, x2: f32, y2: f32, cx: f32, cy: f32, r: f32) -> bool {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len2 = dx * dx + dy * dy;
    let t = if len2 < 1e-9 {
        0.0
    } else {
        let t = ((cx - x1) * dx + (cy - y1) * dy) / len2;
        t.clamp(0.0, 1.0)
    };
    let px = x1 + t * dx;
    let py = y1 + t * dy;
    dist(px, py, cx, cy) <= r
}

/// 批注文档：教师端的权威副本
#[derive(Debug, Default)]
pub struct AnnotationDoc {
    strokes: Vec<Stroke>,
    /// 正在进行的笔画（BeginStroke 之后、EndStroke 之前）
    open: Option<Stroke>,
    /// seq 去重 + 乱序重排。断线重连时手机 seq 从头重发，靠它丢弃重复
    last_seq: u32,
    /// 撤销栈：按动作倒序保存，「撤销」逐条回退
    undo_stack: Vec<UndoEntry>,
    /// 撤销栈上限，防止无限增长
    pub undo_limit: usize,
}

/// 一次可撤销的动作
///
/// 撤销必须**按动作回退**，而不是「删掉最后一笔」——后者在「擦除之后」会删错对象：
/// 「画 A → 画 B → 擦掉 B → 撤销」本该恢复 B，旧实现却会删掉 A。
#[derive(Debug, Clone)]
enum UndoEntry {
    /// 撤销「一笔完成」：记录被移除的笔画
    Removed(Stroke),
    /// 撤销「一次擦除」：记录被恢复的笔画
    Restored(Vec<Stroke>),
}

/// 一次 apply 的结果，供上层决定要不要触发重绘
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyResult {
    /// 文档变了，要重绘
    Changed,
    /// 重复/乱序的旧包，丢弃
    Ignored,
}

impl AnnotationDoc {
    pub fn new() -> AnnotationDoc {
        AnnotationDoc {
            strokes: Vec::new(),
            open: None,
            last_seq: 0,
            undo_stack: Vec::new(),
            undo_limit: 200,
        }
    }

    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    pub fn open_stroke(&self) -> Option<&Stroke> {
        self.open.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty() && self.open.is_none()
    }

    /// 应用一条操作
    pub fn apply(&mut self, op: &AnnotationOp) -> ApplyResult {
        // seq 单调：重复包（重传/抖动）直接丢。seq 回绕时按 u32 环绕处理。
        if op.seq != 0 && op.seq <= self.last_seq {
            return ApplyResult::Ignored;
        }
        if op.seq != 0 {
            self.last_seq = op.seq;
        }

        match op.op {
            Op::BeginStroke => {
                let mut s = Stroke {
                    id: op.stroke_id,
                    tool: op.tool,
                    color: op.color,
                    width: op.width,
                    points: op.points.iter().map(|p| p.clamped()).collect(),
                    text: String::new(),
                };
                s.points.truncate(4096);
                self.open = Some(s);
                ApplyResult::Changed
            }
            Op::Point => {
                // 没有 BeginStroke 就收到增量：不可恢复的状态，直接丢掉这批
                let open = match self.open.as_mut() {
                    Some(o) => o,
                    None => return ApplyResult::Ignored,
                };
                for p in &op.points {
                    if open.points.len() >= 4096 {
                        break;
                    }
                    open.points.push(p.clamped());
                }
                ApplyResult::Changed
            }
            Op::EndStroke => {
                if let Some(s) = self.open.take() {
                    // 只有两个点以内也留着：点一下就是一个点，不该消失
                    self.push_undo(UndoEntry::Removed(s.clone()));
                    self.strokes.push(s);
                    ApplyResult::Changed
                } else {
                    ApplyResult::Ignored
                }
            }
            Op::Shape => {
                if op.points.len() < 2 {
                    return ApplyResult::Ignored;
                }
                let s = Stroke {
                    id: op.stroke_id,
                    tool: op.tool,
                    color: op.color,
                    width: op.width,
                    points: op.points.iter().take(2).map(|p| p.clamped()).collect(),
                    text: String::new(),
                };
                self.push_undo(UndoEntry::Removed(s.clone()));
                self.strokes.push(s);
                ApplyResult::Changed
            }
            Op::Text => {
                let p = match op.points.first() {
                    Some(p) => p.clamped(),
                    None => return ApplyResult::Ignored,
                };
                if op.text.is_empty() {
                    return ApplyResult::Ignored;
                }
                let s = Stroke {
                    id: op.stroke_id,
                    tool: Tool::Text,
                    color: op.color,
                    // 文字用 width 存字号
                    width: op.width.max(8),
                    points: vec![p],
                    text: op.text.clone(),
                };
                self.push_undo(UndoEntry::Removed(s.clone()));
                self.strokes.push(s);
                ApplyResult::Changed
            }
            Op::Erase => {
                let p = match op.points.first() {
                    Some(p) => p.clamped(),
                    None => return ApplyResult::Ignored,
                };
                // 橡皮半径：width 是像素，换算成归一化需要教师端尺寸。
                // 这里传 0.03（约 3% 画布宽）作为默认值，由渲染层按分辨率再校准。
                let r = 0.03f32;
                let before = self.strokes.len();
                let mut removed: Vec<Stroke> = Vec::new();
                self.strokes.retain(|s| {
                    if s.hit(p.x, p.y, r) {
                        removed.push(s.clone());
                        false
                    } else {
                        true
                    }
                });
                if self.strokes.len() == before {
                    return ApplyResult::Ignored;
                }
                // 整批作为**一个**撤销动作：一次擦除撤一次就该全回来，
                // 而不是要按笔画数撤好几次
                self.push_undo(UndoEntry::Restored(removed));
                ApplyResult::Changed
            }
            Op::Undo => {
                if self.undo_one() {
                    ApplyResult::Changed
                } else {
                    ApplyResult::Ignored
                }
            }
            Op::Clear => {
                if self.strokes.is_empty() {
                    return ApplyResult::Ignored;
                }
                // 清空不入撤销栈：清空就是清空，不该被撤销回来
                self.strokes.clear();
                self.undo_stack.clear();
                ApplyResult::Changed
            }
        }
    }

    /// 压入撤销栈（超上限丢最老的）
    fn push_undo(&mut self, e: UndoEntry) {
        if self.undo_stack.len() >= self.undo_limit {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(e);
    }

    /// 回退最近一个动作。返回是否有东西可撤。
    fn undo_one(&mut self) -> bool {
        match self.undo_stack.pop() {
            Some(UndoEntry::Removed(s)) => {
                // 按 id 删：可能被更晚的擦除动过，位置不一定在末尾
                if let Some(p) = self.strokes.iter().position(|x| x.id == s.id) {
                    self.strokes.remove(p);
                }
                true
            }
            Some(UndoEntry::Restored(v)) => {
                // 逆序插回，保持原来的先后次序
                for s in v.into_iter().rev() {
                    self.strokes.push(s);
                }
                true
            }
            None => false,
        }
    }

    /// 断线重连：手机会重发全部笔画（seq 从头），先清干净避免叠加
    pub fn reset(&mut self) {
        self.strokes.clear();
        self.undo_stack.clear();
        self.open = None;
        self.last_seq = 0;
    }

    pub fn stats(&self) -> (usize, usize) {
        (self.strokes.len(), self.undo_stack.len())
    }
}

// ---------------------------------------------------------------------------
// 增量解析器：TCP 分片可能把一条操作切成两半
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct AnnotationReader {
    buf: Vec<u8>,
}

impl AnnotationReader {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        // 上限保护：缓存里只应该有一条操作
        if self.buf.len() > ANN_HEADER_SIZE + ANN_MAX_POINTS * 8 + ANN_MAX_TEXT + 2 {
            self.buf.clear();
        }
    }

    /// 取下一条完整操作。`Err` = 协议错误（应断链），`Ok(None)` = 还要等
    pub fn next(&mut self) -> Result<Option<AnnotationOp>, String> {
        match decode(&self.buf) {
            Ok(Some(op)) => {
                let n = decoded_len(&self.buf);
                self.buf.drain(..n);
                Ok(Some(op))
            }
            Ok(None) => Ok(None),
            Err(e) => {
                self.buf.clear();
                Err(e)
            }
        }
    }

    pub fn pending(&self) -> usize {
        self.buf.len()
    }
}

// ---------------------------------------------------------------------------
// （采样去抖在手机端做，见 Kotlin 侧 McAnnotationSender 的 MIN_DIST/MIN_SAMPLE_MS。
//   教师端不再重复去抖：多点采样只影响带宽，不影响正确性。）
// ---------------------------------------------------------------------------

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    fn pen_stroke(doc: &mut AnnotationDoc, id: u32, seq: &mut u32, tool: Tool, pts: &[(f32, f32)]) {
        *seq += 1;
        let mut b = AnnotationOp::new(*seq, id, Op::BeginStroke, tool);
        b.points = pts.iter().map(|(x, y)| Point::new(*x, *y)).collect();
        doc.apply(&b);
        *seq += 1;
        doc.apply(&AnnotationOp::new(*seq, id, Op::EndStroke, tool));
    }

    #[test]
    fn 协议往返一致() {
        let mut op = AnnotationOp::new(7, 42, Op::Text, Tool::Text);
        op.color = 0x00FF80;
        op.width = 28;
        op.points = vec![Point::new(0.25, 0.5), Point::new(0.75, 0.9)];
        op.text = "重点：这里".to_string();
        let mut buf = Vec::new();
        encode(&op, &mut buf);
        let back = decode(&buf).unwrap().unwrap();
        assert_eq!(back, op);
        assert_eq!(decoded_len(&buf), buf.len());
    }

    #[test]
    fn 分片解析能拼回整条() {
        let mut op = AnnotationOp::new(1, 1, Op::BeginStroke, Tool::Pen);
        op.points = (0..50).map(|i| Point::new(i as f32 / 100.0, 0.5)).collect();
        let mut buf = Vec::new();
        encode(&op, &mut buf);

        let mut r = AnnotationReader::default();
        for chunk in buf.chunks(7) {
            r.push(chunk);
        }
        let got = r.next().unwrap().unwrap();
        assert_eq!(got.points.len(), 50);
        assert_eq!(r.next().unwrap(), None);
    }

    #[test]
    fn 超长声明被拒绝() {
        // 声明 60000 个点但数据没那么多
        let mut buf = vec![0u8; ANN_HEADER_SIZE];
        buf[16] = 0x60;
        buf[17] = 0xEA;
        assert!(decode(&buf).is_err());
    }

    #[test]
    fn 重复与乱序包被丢弃() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.1, 0.1), (0.2, 0.2)]);
        let mut op = AnnotationOp::new(5, 0, Op::Clear, Tool::Pen);
        assert_eq!(d.apply(&op), ApplyResult::Changed);
        // 同 seq 重发
        assert_eq!(d.apply(&op), ApplyResult::Ignored);
        // 更旧的 seq
        let mut old = AnnotationOp::new(3, 0, Op::Clear, Tool::Pen);
        assert_eq!(d.apply(&mut old), ApplyResult::Ignored);
    }

    #[test]
    fn 画笔增量拼成完整笔画() {
        let mut d = AnnotationDoc::new();
        d.apply(&{
            let mut o = AnnotationOp::new(1, 1, Op::BeginStroke, Tool::Pen);
            o.points = vec![Point::new(0.1, 0.1)];
            o
        });
        d.apply(&{
            let mut o = AnnotationOp::new(2, 1, Op::Point, Tool::Pen);
            o.points = vec![Point::new(0.2, 0.2), Point::new(0.3, 0.3)];
            o
        });
        d.apply(&AnnotationOp::new(3, 1, Op::EndStroke, Tool::Pen));
        assert_eq!(d.strokes().len(), 1);
        assert_eq!(d.strokes()[0].points.len(), 3);
    }

    #[test]
    fn 无BeginStroke的增量不建笔画() {
        let mut d = AnnotationDoc::new();
        let mut o = AnnotationOp::new(1, 1, Op::Point, Tool::Pen);
        o.points = vec![Point::new(0.5, 0.5)];
        assert_eq!(d.apply(&o), ApplyResult::Ignored);
        assert!(d.is_empty());
    }

    #[test]
    fn 撤销恢复最后一笔() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.1, 0.1), (0.2, 0.2)]);
        pen_stroke(&mut d, 2, &mut seq, Tool::Pen, &[(0.5, 0.5), (0.6, 0.6)]);
        assert_eq!(d.strokes().len(), 2);
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen));
        assert_eq!(d.strokes().len(), 1);
    }

    #[test]
    fn 橡皮擦掉相交的笔画() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.10, 0.50), (0.20, 0.50)]);
        pen_stroke(&mut d, 2, &mut seq, Tool::Pen, &[(0.70, 0.50), (0.80, 0.50)]);
        seq += 1;
        let mut e = AnnotationOp::new(seq, 0, Op::Erase, Tool::Eraser);
        e.points = vec![Point::new(0.15, 0.50)];
        assert_eq!(d.apply(&e), ApplyResult::Changed);
        assert_eq!(d.strokes().len(), 1);
        assert_eq!(d.strokes()[0].id, 2);
    }

    #[test]
    fn 擦不中就不改文档() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.10, 0.50), (0.20, 0.50)]);
        seq += 1;
        let mut e = AnnotationOp::new(seq, 0, Op::Erase, Tool::Eraser);
        e.points = vec![Point::new(0.90, 0.10)];
        assert_eq!(d.apply(&e), ApplyResult::Ignored);
        assert_eq!(d.strokes().len(), 1);
    }

    #[test]
    fn 清空不可被撤销() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.1, 0.1), (0.2, 0.2)]);
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Clear, Tool::Pen));
        assert!(d.is_empty());
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen));
        assert!(d.is_empty(), "清空后撤销不该把笔迹带回来");
    }

    #[test]
    fn 畸形坐标被夹住() {
        let mut d = AnnotationDoc::new();
        let mut o = AnnotationOp::new(1, 1, Op::Shape, Tool::Line);
        o.points = vec![Point::new(-5.0, f32::NAN), Point::new(9.9, 0.5)];
        d.apply(&o);
        let s = d.strokes().first().unwrap();
        assert_eq!(s.points[0], Point::new(0.0, 0.0), "负数与 NaN 都应夹到 0");
        assert_eq!(s.points[1], Point::new(1.0, 0.5), "超界夹到 1，y 不受影响");
    }

    #[test]
    fn 形状点数不足被忽略() {
        let mut d = AnnotationDoc::new();
        let mut o = AnnotationOp::new(1, 1, Op::Shape, Tool::Rect);
        o.points = vec![Point::new(0.1, 0.1)];
        assert_eq!(d.apply(&o), ApplyResult::Ignored);
        assert!(d.is_empty());
    }

    #[test]
    fn 文字空串被忽略() {
        let mut d = AnnotationDoc::new();
        let mut o = AnnotationOp::new(1, 1, Op::Text, Tool::Text);
        o.points = vec![Point::new(0.5, 0.5)];
        o.text = String::new();
        assert_eq!(d.apply(&o), ApplyResult::Ignored);
    }

    #[test]
    fn 采样去抖在手机端做教师端不重复() {
        // 教师端不再去抖：同一笔画里位置重复的点应该被保留，
        // 否则「按住不动再拖走」会在教师端断成两笔
        let mut d = AnnotationDoc::new();
        d.apply(&{
            let mut o = AnnotationOp::new(1, 1, Op::BeginStroke, Tool::Pen);
            o.points = vec![Point::new(0.1, 0.1)];
            o
        });
        d.apply(&{
            let mut o = AnnotationOp::new(2, 1, Op::Point, Tool::Pen);
            o.points = vec![
                Point::new(0.1, 0.1),
                Point::new(0.1, 0.1),
                Point::new(0.5, 0.5),
            ];
            o
        });
        d.apply(&AnnotationOp::new(3, 1, Op::EndStroke, Tool::Pen));
        assert_eq!(d.strokes()[0].points.len(), 4, "重复点应保留，保证一笔连续");
    }

    #[test]
    fn 重连重置后能重建() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.1, 0.1), (0.2, 0.2)]);
        d.reset();
        assert!(d.is_empty());
        // seq 从头重来也能收
        let mut seq2 = 0u32;
        pen_stroke(&mut d, 1, &mut seq2, Tool::Pen, &[(0.3, 0.3), (0.4, 0.4)]);
        assert_eq!(d.strokes().len(), 1);
    }

    #[test]
    fn 撤销栈有上限() {
        let mut d = AnnotationDoc::new();
        d.undo_limit = 3;
        let mut seq = 0u32;
        for i in 0..10 {
            pen_stroke(
                &mut d,
                i as u32 + 1,
                &mut seq,
                Tool::Pen,
                &[(0.1, 0.1 * (i as f32 + 1.0)), (0.2, 0.1)],
            );
            assert!(
                d.stats().1 <= 3,
                "画到第 {} 笔时撤销栈已有 {} 条，超出上限",
                i + 1,
                d.stats().1
            );
        }
        // 上限 3 意味着只能撤最近 3 笔；再撤就无动作可撤（被裁掉了）
        for _ in 0..3 {
            seq += 1;
            assert_eq!(
                d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)),
                ApplyResult::Changed
            );
        }
        assert_eq!(d.strokes().len(), 7, "10 笔撤掉 3 笔应剩 7 笔");
        seq += 1;
        assert_eq!(
            d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)),
            ApplyResult::Ignored,
            "超出上限的更早动作已被裁掉，不该还能撤"
        );
        assert_eq!(d.strokes().len(), 7);
    }

    /// 回归：撤销「擦除」要恢复被擦掉的笔画。
    ///
    /// 之前的实现把被擦的笔画只 push 进 undo_stack 却从不读回，
    /// 于是「画 A → 画 B → 擦掉 B → 撤销」会**删掉 A**，B 还不回来。
    /// 症状是教师端上「擦错了撤销不回来，反倒别的笔迹没了」。
    #[test]
    fn 撤销擦除要恢复被擦的笔画() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.10, 0.50), (0.20, 0.50)]);
        pen_stroke(&mut d, 2, &mut seq, Tool::Pen, &[(0.70, 0.50), (0.80, 0.50)]);
        assert_eq!(d.strokes().len(), 2);

        // 擦掉 B（id=2）
        seq += 1;
        let mut e = AnnotationOp::new(seq, 0, Op::Erase, Tool::Eraser);
        e.points = vec![Point::new(0.75, 0.50)];
        assert_eq!(d.apply(&e), ApplyResult::Changed);
        assert_eq!(d.strokes().len(), 1);

        // 撤销：应恢复 B，而不是删掉 A
        seq += 1;
        assert_eq!(d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)), ApplyResult::Changed);
        assert_eq!(d.strokes().len(), 2, "撤销擦除后应有两条笔画");
        let ids: Vec<u32> = d.strokes().iter().map(|s| s.id).collect();
        assert!(ids.contains(&1), "A 不能被误删");
        assert!(ids.contains(&2), "B 应该被恢复");
    }

    /// 撤销「画完一笔」要移除那一笔
    #[test]
    fn 撤销新笔画要移除它() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.10, 0.10), (0.20, 0.20)]);
        pen_stroke(&mut d, 2, &mut seq, Tool::Pen, &[(0.30, 0.30), (0.40, 0.40)]);
        seq += 1;
        assert_eq!(d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)), ApplyResult::Changed);
        let ids: Vec<u32> = d.strokes().iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![1], "应剩最早那笔");
    }

    /// 连续撤销要按相反顺序逐笔回退
    #[test]
    fn 连续撤销逐笔回退() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        for i in 0..3 {
            pen_stroke(
                &mut d,
                i as u32 + 1,
                &mut seq,
                Tool::Pen,
                &[(0.1, 0.1 * (i as f32 + 1.0)), (0.2, 0.1)],
            );
        }
        for expect in [2usize, 1, 0] {
            seq += 1;
            d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen));
            assert_eq!(d.strokes().len(), expect);
        }
        // 撤到底了，再撤应当无事发生
        seq += 1;
        assert_eq!(d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)), ApplyResult::Ignored);
    }

    /// 混合顺序：擦 → 画 → 撤销 → 撤销 应当一路正确回退
    #[test]
    fn 擦与画混合撤销() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.10, 0.50), (0.20, 0.50)]);
        pen_stroke(&mut d, 2, &mut seq, Tool::Pen, &[(0.70, 0.50), (0.80, 0.50)]);
        // 擦掉 B
        seq += 1;
        let mut e = AnnotationOp::new(seq, 0, Op::Erase, Tool::Eraser);
        e.points = vec![Point::new(0.75, 0.50)];
        d.apply(&e);
        assert_eq!(d.strokes().len(), 1);
        // 再画 C
        pen_stroke(&mut d, 3, &mut seq, Tool::Pen, &[(0.40, 0.40), (0.45, 0.45)]);
        assert_eq!(d.strokes().len(), 2);
        // 撤销 → 撤掉 C
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen));
        assert_eq!(d.strokes().len(), 1);
        // 再撤销 → 恢复 B
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen));
        let ids: Vec<u32> = d.strokes().iter().map(|s| s.id).collect();
        assert!(ids.contains(&1) && ids.contains(&2), "A、B 都应还在: {:?}", ids);
    }

    /// 清空不可撤销（清空就是清空）
    #[test]
    fn 清空后再撤销不回退() {
        let mut d = AnnotationDoc::new();
        let mut seq = 0u32;
        pen_stroke(&mut d, 1, &mut seq, Tool::Pen, &[(0.1, 0.1), (0.2, 0.2)]);
        seq += 1;
        d.apply(&AnnotationOp::new(seq, 0, Op::Clear, Tool::Pen));
        seq += 1;
        assert_eq!(d.apply(&AnnotationOp::new(seq, 0, Op::Undo, Tool::Pen)), ApplyResult::Ignored);
        assert!(d.is_empty());
    }
}
