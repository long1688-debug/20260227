use crate::ptz::PtzDeviceManager;
use image::{GenericImageView, RgbaImage};
#[cfg(not(target_os = "windows"))]
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 🎯 AI 跟踪看门狗超时时间（毫秒）
/// 如果在此时间内没有收到新的帧或指令，自动停止云台转动
pub const TRACK_WATCHDOG_MS: u64 = 500;

/// 🎯 Letterbox 坐标逆映射: 将 640x640 letterbox 空间的 bbox 转换回原始图像空间
/// 输入: x_center, y_center, w, h 都是在 640x640 letterbox 图像中的像素坐标
/// 输出: xmin, ymin, xmax, ymax 在原始图像中的像素坐标
fn letterbox_to_original(
    x_center: f32, y_center: f32, w: f32, h: f32,
    original_width: u32, original_height: u32,
) -> (f32, f32, f32, f32) {
    let target_size = 640.0f32;
    let scale = (target_size / original_width as f32).min(target_size / original_height as f32);
    let pad_w = (target_size - original_width as f32 * scale) / 2.0;
    let pad_h = (target_size - original_height as f32 * scale) / 2.0;

    // 从 letterbox 坐标去掉 padding，再除以 scale 得到原始坐标
    let orig_cx = (x_center - pad_w) / scale;
    let orig_cy = (y_center - pad_h) / scale;
    let orig_w = w / scale;
    let orig_h = h / scale;

    let xmin = (orig_cx - orig_w / 2.0).max(0.0).min(original_width as f32);
    let ymin = (orig_cy - orig_h / 2.0).max(0.0).min(original_height as f32);
    let xmax = (orig_cx + orig_w / 2.0).max(0.0).min(original_width as f32);
    let ymax = (orig_cy + orig_h / 2.0).max(0.0).min(original_height as f32);

    (xmin, ymin, xmax, ymax)
}

/// 计算两个检测框的 IoU (Intersection over Union)
fn iou(a: &Detection, b: &Detection) -> f32 {
    let inter_xmin = a.xmin.max(b.xmin);
    let inter_ymin = a.ymin.max(b.ymin);
    let inter_xmax = a.xmax.min(b.xmax);
    let inter_ymax = a.ymax.min(b.ymax);

    let inter_w = (inter_xmax - inter_xmin).max(0.0);
    let inter_h = (inter_ymax - inter_ymin).max(0.0);
    let inter_area = inter_w * inter_h;

    let area_a = (a.xmax - a.xmin) * (a.ymax - a.ymin);
    let area_b = (b.xmax - b.xmin) * (b.ymax - b.ymin);
    let union_area = area_a + area_b - inter_area;

    if union_area <= 0.0 {
        0.0
    } else {
        inter_area / union_area
    }
}

/// NMS (Non-Maximum Suppression): 消除重叠检测框，只保留最佳检测
/// 按 confidence 降序排列，依次移除 IoU > threshold 的后续框
fn nms(detections: Vec<Detection>, iou_threshold: f32) -> Vec<Detection> {
    if detections.is_empty() {
        return detections;
    }

    // 按 confidence 降序排序
    let mut sorted: Vec<Detection> = detections;
    sorted.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut result: Vec<Detection> = Vec::new();
    while let Some(best) = sorted.first().cloned() {
        sorted.remove(0);
        result.push(best.clone());

        // 移除与当前 best 的 IoU 超过阈值的所有检测
        sorted.retain(|d| {
            let overlap = iou(&best, d);
            overlap < iou_threshold
        });
    }

    result
}


#[derive(Debug, Clone)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
    pub name: &'static str,
}

impl Keypoint {
    pub fn new(x: f32, y: f32, confidence: f32, name: &'static str) -> Self {
        Self {
            x,
            y,
            confidence,
            name,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Detection {
    pub label: String,
    pub confidence: f32,
    pub xmin: f32,
    pub ymin: f32,
    pub xmax: f32,
    pub ymax: f32,
    pub keypoints: Option<Vec<Keypoint>>,
}

impl Detection {
    pub fn center_x(&self) -> f32 {
        (self.xmin + self.xmax) / 2.0
    }

    pub fn center_y(&self) -> f32 {
        (self.ymin + self.ymax) / 2.0
    }

    pub fn width(&self) -> f32 {
        self.xmax - self.xmin
    }

    pub fn height(&self) -> f32 {
        self.ymax - self.ymin
    }

    /// 获取指定索引的关键点
    pub fn get_keypoint(&self, index: usize) -> Option<&Keypoint> {
        self.keypoints.as_ref()?.get(index)
    }

    /// 计算眼睛开合度（Eye Aspect Ratio 的近似）
    /// 使用左右眼关键点的置信度加距离比判断眼睛是否可见且睁开
    /// 返回值范围 [0, 1]，值越大表示眼睛越睁开
    pub fn get_eye_openness(&self) -> Option<f32> {
        let kps = self.keypoints.as_ref()?;
        if kps.len() < 17 {
            return None;
        }

        let left_eye = &kps[1]; // left_eye
        let right_eye = &kps[2]; // right_eye

        if left_eye.confidence < 0.3 || right_eye.confidence < 0.3 {
            return None;
        }

        let left_ear = &kps[3]; // left_ear
        let right_ear = &kps[4]; // right_ear

        // 眼睛间距（水平方向）
        let eye_distance = (right_eye.x - left_eye.x).abs();

        // 耳朵间距（用于归一化）
        let ear_distance = if left_ear.confidence > 0.3 && right_ear.confidence > 0.3 {
            (right_ear.x - left_ear.x).abs().max(1.0)
        } else {
            eye_distance * 1.5
        };

        if ear_distance < 1.0 {
            return None;
        }

        // 眼睛间距与耳朵间距的比例，接近 1 表示正面朝向
        let ratio = (eye_distance / ear_distance).min(1.0);

        // 综合置信度：眼睛关键点置信度越高，开合度可信度越高
        let avg_conf = (left_eye.confidence + right_eye.confidence) / 2.0;

        Some(ratio * avg_conf)
    }

    /// 估计头部偏航角（yaw）
    /// 通过鼻子与左右眼的水平位置关系判断头部朝向
    /// 返回角度（度），0 表示正面，正值表示向右偏，负值表示向左偏
    pub fn get_head_yaw(&self) -> Option<f32> {
        let kps = self.keypoints.as_ref()?;
        if kps.len() < 5 {
            return None;
        }

        let nose = &kps[0];
        let left_eye = &kps[1];
        let right_eye = &kps[2];

        if nose.confidence < 0.3 || left_eye.confidence < 0.3 || right_eye.confidence < 0.3 {
            return None;
        }

        let eye_mid_x = (left_eye.x + right_eye.x) / 2.0;
        let eye_distance = (right_eye.x - left_eye.x).abs();

        if eye_distance < 1.0 {
            return None;
        }

        // 鼻子相对于眼睛中点的偏移量，归一化
        let offset = (nose.x - eye_mid_x) / eye_distance;

        // 近似映射到角度：offset=0 -> 0度，offset=0.5 -> 约45度
        let yaw_deg = offset * 90.0;

        Some(yaw_deg)
    }

    /// 判断身体朝向
    /// 通过左右肩膀和左右臀部的相对位置判断
    pub fn get_body_facing(&self) -> Option<String> {
        let kps = self.keypoints.as_ref()?;
        if kps.len() < 17 {
            return None;
        }

        let left_shoulder = &kps[5];
        let right_shoulder = &kps[6];
        let left_hip = &kps[11];
        let right_hip = &kps[12];

        let valid_shoulder = left_shoulder.confidence > 0.3 && right_shoulder.confidence > 0.3;
        let valid_hip = left_hip.confidence > 0.3 && right_hip.confidence > 0.3;

        if !valid_shoulder && !valid_hip {
            return None;
        }

        let (left_x, right_x) = if valid_shoulder {
            (left_shoulder.x, right_shoulder.x)
        } else {
            (left_hip.x, right_hip.x)
        };

        let shoulder_width = (right_x - left_x).abs();
        if shoulder_width < 1.0 {
            return None;
        }

        // 通过宽度估计朝向：较宽表示正面/背面，较窄表示侧面
        // 结合头部关键点判断正面还是背面
        let nose = &kps[0];
        if nose.confidence > 0.3 {
            // 有鼻子信息，说明是正面
            if shoulder_width > 20.0 {
                Some("front".to_string())
            } else {
                Some("front_side".to_string())
            }
        } else {
            // 无鼻子信息，可能是背面
            if shoulder_width > 20.0 {
                Some("back".to_string())
            } else {
                Some("back_side".to_string())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrackingStatus {
    pub is_tracking: bool,
    pub target_label: String,
    pub target_confidence: f32,
    pub frame_count: usize,
    pub detection_count: usize,
    pub has_keypoints: bool,
    pub eye_openness: Option<f32>,
    pub head_yaw: Option<f32>,
    pub body_facing: Option<String>,
    /// 是否已锁定目标
    pub is_locked: bool,
    /// 锁定目标连续丢失帧数（0=未丢失）
    pub locked_lost_count: u32,
    /// 当前画面中检测到的目标总数
    pub visible_count: usize,
}

/// 锁定目标的状态信息
#[derive(Debug, Clone)]
pub struct LockedTarget {
    /// 锁定时的归一化中心坐标 (0.0~1.0)
    pub anchor_x: f32,
    pub anchor_y: f32,
    /// 最近一次匹配到的目标 bbox（归一化坐标）
    pub last_bbox: Option<(f32, f32, f32, f32)>,
    /// 连续丢失目标的帧数
    pub lost_count: u32,
}

pub struct AiTracker {
    model_path: Mutex<Option<String>>,
    session: Mutex<Option<Session>>,
    ptz_manager: Mutex<Option<Arc<PtzDeviceManager>>>,
    target_device_id: Mutex<String>,
    target_type: Mutex<String>,
    tracking_enabled: Mutex<bool>,
    last_track_time: Mutex<Instant>,
    track_interval: Duration,
    frame_count: Mutex<usize>,
    detection_count: Mutex<usize>,
    current_target: Mutex<Option<Detection>>,
    last_pan_error: Mutex<f32>,
    last_tilt_error: Mutex<f32>,
    /// 锁定目标状态：None=未锁定（自由模式），Some=已锁定目标
    locked_target: Mutex<Option<LockedTarget>>,
    /// 🎯 最近一帧可见的目标总数（用于前端判断画面中是否有人）
    last_visible_count: Mutex<usize>,
    /// 🎯 看门狗：最后一次收到帧/指令的时间
    last_watchdog_tick: Mutex<Instant>,
    /// 🎯 看门狗：是否已触发停止（防止重复停止）
    watchdog_triggered: Mutex<bool>,
    /// 最近一帧的尺寸（用于 lock_current_target 归一化）
    last_frame_width: Mutex<u32>,
    last_frame_height: Mutex<u32>,
    /// 自适应置信度阈值（可从 adaptiveParamsStore 动态更新）
    conf_threshold: Mutex<f32>,
    /// 🎯 自由模式上一帧跟踪目标归一化中心（多人场景目标记忆，避免跳目标）
    last_free_target: Mutex<Option<(f32, f32)>>,
}

impl AiTracker {
    pub fn new() -> Self {
        Self {
            model_path: Mutex::new(None),
            session: Mutex::new(None),
            ptz_manager: Mutex::new(None),
            target_device_id: Mutex::new(String::new()),
            target_type: Mutex::new("person".to_string()),
            tracking_enabled: Mutex::new(false),
            last_track_time: Mutex::new(Instant::now()),
            track_interval: Duration::from_millis(120),
            frame_count: Mutex::new(0),
            detection_count: Mutex::new(0),
            current_target: Mutex::new(None),
            last_pan_error: Mutex::new(0.0),
            last_tilt_error: Mutex::new(0.0),
            locked_target: Mutex::new(None),
            last_visible_count: Mutex::new(0),
            last_watchdog_tick: Mutex::new(Instant::now()),
            watchdog_triggered: Mutex::new(false),
            last_frame_width: Mutex::new(0),
            last_frame_height: Mutex::new(0),
            conf_threshold: Mutex::new(0.25),
            last_free_target: Mutex::new(None),
        }
    }

    pub fn set_conf_threshold(&self, threshold: f32) {
        *self.conf_threshold.lock().unwrap_or_else(|e| e.into_inner()) = threshold.max(0.05).min(0.95);
    }

    pub fn set_ptz_manager(&self, manager: Arc<PtzDeviceManager>) {
        *self.ptz_manager.lock().unwrap_or_else(|e| e.into_inner()) = Some(manager);
    }

    pub async fn load_model(
        &self,
        model_path: &str,
        gpu_type: crate::gpu_detector::GpuType,
    ) -> Result<String, String> {
        log::info!("[AiTracker] 加载模型: {}", model_path);

        // 按 GPU 类型选择 ExecutionProvider：环境级只 commit 纯 CPU（CUDA 与 DirectML
        // 不能注册到同一 session，见 gpu_detector::onnx_ep_candidates 注释），
        // GPU EP 放 session 创建时按候选链逐个尝试（NVIDIA → CUDA → DirectML → CPU）。
        #[cfg(target_os = "windows")]
        {
            // DirectML 显式指定 device_id（DXGI 序号，选专用显存最大的适配器），
            // 否则默认落在序号 0（多为核显），推理会慢一个数量级。
            let dml_device_id = crate::gpu_detector::detect_dml_device_id();
            let candidates = crate::gpu_detector::onnx_ep_candidates(gpu_type, dml_device_id);
            log::info!(
                "[AiTracker] EP 候选链: {:?}",
                candidates.iter().map(|(n, _)| *n).collect::<Vec<_>>()
            );

            ort::init().commit(); // 环境级纯 CPU

            let model_path_clone = model_path.to_string();
            let (session, active_ep) = tokio::task::spawn_blocking(move || {
                crate::gpu_detector::create_onnx_session_with_fallback(
                    &model_path_clone,
                    &candidates,
                )
            })
            .await
            .map_err(|e| format!("任务执行失败: {}", e))??;

            log::info!("[AiTracker] 模型加载成功，实际生效 EP: {}", active_ep);
            *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
            *self.model_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(model_path.to_string());
            return Ok("模型加载成功".to_string());
        }
        #[cfg(not(target_os = "windows"))]
        {
            ort::init().commit();
            log::info!("[AiTracker] ONNX Runtime 使用 CPU 推理 (非 Windows 平台)");

            let model_path_clone = model_path.to_string();
            let session = tokio::task::spawn_blocking(move || {
                let mut builder = Session::builder()
                    .map_err(|e| format!("创建Session失败: {}", e))?;

                // 🎯 使用 Level3 优化（最大优化，包含算子融合和常量折叠）
                builder = builder
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| format!("设置优化级别失败: {}", e))?;

                let model_bytes = std::fs::read(&model_path_clone)
                    .map_err(|e| format!("读取模型文件失败: {}", e))?;
                let session = builder
                    .commit_from_memory(&model_bytes)
                    .map_err(|e| format!("加载模型失败: {}", e))?;

                Ok::<Session, String>(session)
            })
            .await
            .map_err(|e| format!("任务执行失败: {}", e))?;

            let session = session?;

            *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
            *self.model_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(model_path.to_string());

            log::info!("[AiTracker] 模型加载成功 (EP={:?}): {}", gpu_type, model_path);
            return Ok("模型加载成功".to_string());
        }

        // 两个平台分支均已 return，此处仅为类型收尾（实际不可达）
        #[allow(unreachable_code)]
        {
            unreachable!()
        }
    }

    pub fn is_model_loaded(&self) -> bool {
        self.session.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn is_tracking_enabled(&self) -> bool {
        *self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 🎯 看门狗心跳：每次收到新帧或指令时调用
    /// 重置看门狗计时器，如果之前已触发停止，则清除触发状态
    pub fn watchdog_tick(&self) {
        let mut last_tick = self.last_watchdog_tick.lock().unwrap_or_else(|e| e.into_inner());
        *last_tick = Instant::now();

        // 如果之前看门狗已触发停止，现在收到新帧，清除触发状态
        let mut triggered = self.watchdog_triggered.lock().unwrap_or_else(|e| e.into_inner());
        if *triggered {
            *triggered = false;
            log::debug!("[AiTracker] 看门狗触发状态已清除（收到新帧）");
        }
    }

    /// 🎯 看门狗检查：如果超时则自动停止云台
    /// 由 main.rs 中的定时任务每 200ms 调用一次
    pub async fn watchdog_check(&self) {
        if !self.is_tracking_enabled() {
            return;
        }

        let last_tick = self.last_watchdog_tick.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = last_tick.elapsed().as_millis() as u64;

        if elapsed > TRACK_WATCHDOG_MS {
            // 检查是否已经触发过，避免重复停止
            let mut triggered = self.watchdog_triggered.lock().unwrap_or_else(|e| e.into_inner());
            if !*triggered {
                *triggered = true;
                log::warn!(
                    "[AiTracker] ⚠️ 看门狗超时！{}ms 无帧/指令，自动停止云台",
                    elapsed
                );

                // 尝试停止云台
                if let Ok(manager_guard) = self.ptz_manager.lock() {
                    if let Some(manager) = manager_guard.as_ref() {
                        if let Ok(device_id) = self.target_device_id.lock() {
                            if !device_id.is_empty() {
                                let device_id_clone = device_id.clone();
                                let manager_clone = manager.clone();
                                tokio::spawn(async move {
                                    if let Err(e) = manager_clone.stop(&device_id_clone).await {
                                        log::error!("[AiTracker] 看门狗停止云台失败: {}", e);
                                    }
                                });
                            }
                        }
                    }
                }
            }
        } else {
            // 未超时，清除触发状态
            let mut triggered = self.watchdog_triggered.lock().unwrap_or_else(|e| e.into_inner());
            *triggered = false;
        }
    }

    pub fn set_target_device(&self, device_id: &str) {
        *self.target_device_id.lock().unwrap_or_else(|e| e.into_inner()) = device_id.to_string();
    }

    pub fn set_target_type(&self, target_type: &str) {
        *self.target_type.lock().unwrap_or_else(|e| e.into_inner()) = target_type.to_string();
    }

    pub fn set_tracking_enabled(&self, enabled: bool) {
        *self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner()) = enabled;
        if !enabled {
            *self.current_target.lock().unwrap_or_else(|e| e.into_inner()) = None;
            // 停止跟踪时清除锁定状态
            *self.locked_target.lock().unwrap_or_else(|e| e.into_inner()) = None;
            log::info!("[AiTracker] 跟踪已停止，锁定状态已清除");
        }
    }

    /// 锁定目标：用户点击画面后调用，传入归一化坐标 (0.0~1.0)
    /// 后续跟踪将只跟随此位置附近的目标
    pub fn lock_target(&self, norm_x: f32, norm_y: f32) {
        let locked = LockedTarget {
            anchor_x: norm_x.clamp(0.0, 1.0),
            anchor_y: norm_y.clamp(0.0, 1.0),
            last_bbox: None,
            lost_count: 0,
        };
        log::info!(
            "[AiTracker] 目标已锁定: anchor=({:.3}, {:.3})",
            norm_x, norm_y
        );
        *self.locked_target.lock().unwrap_or_else(|e| e.into_inner()) = Some(locked);
    }

    /// 解除锁定
    pub fn unlock_target(&self) {
        let was_locked = self.locked_target.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        *self.locked_target.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if was_locked {
            log::info!("[AiTracker] 锁定已解除");
        }
    }

    /// 锁定当前检测到的目标（用当前 current_target 的位置作为锚点）
    /// 返回 true=锁定成功, false=当前没有检测到目标
    pub fn lock_current_target(&self) -> bool {
        let target = self.current_target.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(det) = target.as_ref() {
            let fw = *self.last_frame_width.lock().unwrap_or_else(|e| e.into_inner());
            let fh = *self.last_frame_height.lock().unwrap_or_else(|e| e.into_inner());
            let (ax, ay, last_bbox) = if fw > 0 && fh > 0 {
                let nxmin = det.xmin / fw as f32;
                let nymin = det.ymin / fh as f32;
                let nxmax = det.xmax / fw as f32;
                let nymax = det.ymax / fh as f32;
                let cx = (nxmin + nxmax) / 2.0;
                let cy = (nymin + nymax) / 2.0;
                (cx, cy, Some((nxmin, nymin, nxmax, nymax)))
            } else {
                (0.5, 0.5, None)
            };
            log::info!(
                "[AiTracker] 锁定当前目标: label={}, 置信度={:.3}, bbox=({:.0},{:.0},{:.0},{:.0}), anchor=({:.3},{:.3})",
                det.label, det.confidence, det.xmin, det.ymin, det.xmax, det.ymax, ax, ay
            );
            let locked = LockedTarget {
                anchor_x: ax,
                anchor_y: ay,
                last_bbox,
                lost_count: 0,
            };
            *self.locked_target.lock().unwrap_or_else(|e| e.into_inner()) = Some(locked);
            return true;
        }
        false
    }

    /// 查询是否已锁定目标
    pub fn is_target_locked(&self) -> bool {
        self.locked_target.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn get_target_device_id(&self) -> String {
        self.target_device_id.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_ptz_manager(&self) -> Option<Arc<PtzDeviceManager>> {
        self.ptz_manager.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_status(&self) -> TrackingStatus {
        let target = self.current_target.lock().unwrap_or_else(|e| e.into_inner());
        let detection_ref = target.as_ref();
        let locked = self.locked_target.lock().unwrap_or_else(|e| e.into_inner());
        let is_locked = locked.is_some();
        let locked_lost_count = locked.as_ref().map_or(0, |l| l.lost_count);
        let visible_count = *self.last_visible_count.lock().unwrap_or_else(|e| e.into_inner());

        TrackingStatus {
            is_tracking: *self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner()),
            target_label: detection_ref.map_or("".to_string(), |d| d.label.clone()),
            target_confidence: detection_ref.map_or(0.0, |d| d.confidence),
            frame_count: *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()),
            detection_count: *self.detection_count.lock().unwrap_or_else(|e| e.into_inner()),
            has_keypoints: detection_ref.map_or(false, |d| d.keypoints.is_some()),
            eye_openness: detection_ref.and_then(|d| d.get_eye_openness()),
            head_yaw: detection_ref.and_then(|d| d.get_head_yaw()),
            body_facing: detection_ref.and_then(|d| d.get_body_facing()),
            is_locked,
            locked_lost_count,
            visible_count,
        }
    }

    pub fn process_frame(&self, frame_data: &[u8], width: u32, height: u32) -> Option<Detection> {
        let mut session_guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return None,
        };

        if !*self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner()) {
            return None;
        }

        *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;

        let target_type = self.target_type.lock().unwrap_or_else(|e| e.into_inner()).clone();

        if let Some(img) = RgbaImage::from_raw(width, height, frame_data.to_vec()) {
            self.run_inference(session, &img, width, height, &target_type)
        } else {
            log::error!("[AiTracker] 创建图像失败");
            None
        }
    }

    pub fn process_jpeg_frame(&self, jpeg_data: &[u8]) -> Option<Detection> {
        let mut session_guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => {
                let fc = *self.frame_count.lock().unwrap_or_else(|e| e.into_inner());
                if fc % 30 == 0 {
                    log::warn!("[AiTracker] process_jpeg_frame: 模型未加载(session=None), 帧计数={}", fc);
                }
                *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                return None;
            }
        };

        if !*self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner()) {
            let fc = *self.frame_count.lock().unwrap_or_else(|e| e.into_inner());
            if fc % 30 == 0 {
                log::warn!("[AiTracker] process_jpeg_frame: 跟踪未启用(tracking_enabled=false), 帧计数={}", fc);
            }
            *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            return None;
        }

        *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;

        let target_type = self.target_type.lock().unwrap_or_else(|e| e.into_inner()).clone();

        match image::load_from_memory(jpeg_data) {
            Ok(img) => {
                let (width, height) = img.dimensions();
                self.run_inference(session, &img.to_rgba8(), width, height, &target_type)
            }
            Err(e) => {
                log::error!("[AiTracker] 解码JPEG失败: {}", e);
                None
            }
        }
    }

    fn run_inference(
        &self,
        session: &mut Session,
        img: &RgbaImage,
        width: u32,
        height: u32,
        target_type: &str,
    ) -> Option<Detection> {
        *self.last_frame_width.lock().unwrap_or_else(|e| e.into_inner()) = width;
        *self.last_frame_height.lock().unwrap_or_else(|e| e.into_inner()) = height;
        let detections = self.run_inference_all(session, img, width, height, target_type);

        let visible_count = detections.len();
        *self.last_visible_count.lock().unwrap_or_else(|e| e.into_inner()) = visible_count;

        if let Some(detection) = detections.into_iter().max_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(std::cmp::Ordering::Equal)) {
            *self.detection_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            // 🎯 检测成功日志：每10次检测输出一次
            let dc = *self.detection_count.lock().unwrap_or_else(|e| e.into_inner());
            if dc % 10 == 1 {
                log::info!(
                    "[AiTracker] 检测到目标: {} (置信度={:.3}), 累计检测{}次",
                    detection.label, detection.confidence, dc
                );
            }
            *self.current_target.lock().unwrap_or_else(|e| e.into_inner()) = Some(detection.clone());
            return Some(detection);
        }

        // 🎯 无检测日志：每30帧输出一次
        let fc = *self.frame_count.lock().unwrap_or_else(|e| e.into_inner());
        if fc % 30 == 1 {
            log::info!("[AiTracker] 帧{}推理完成: 未检测到任何目标", fc);
        }

        None
    }

    /// 执行 YOLOv8 推理并返回所有检测结果（不筛选最佳）
    fn run_inference_all(
        &self,
        session: &mut Session,
        img: &RgbaImage,
        width: u32,
        height: u32,
        target_type: &str,
    ) -> Vec<Detection> {
        *self.last_frame_width.lock().unwrap_or_else(|e| e.into_inner()) = width;
        *self.last_frame_height.lock().unwrap_or_else(|e| e.into_inner()) = height;
        // 🎯 Letterbox resize: 保持宽高比，填充灰色(128)到 640x640
        let target_size = 640u32;
        let scale = (target_size as f32 / width as f32).min(target_size as f32 / height as f32);
        let new_w = (width as f32 * scale).round() as u32;
        let new_h = (height as f32 * scale).round() as u32;
        let pad_w = (target_size - new_w) / 2;
        let pad_h = (target_size - new_h) / 2;

        let scaled = image::imageops::resize(img, new_w, new_h, image::imageops::FilterType::Triangle);
        let mut resized = image::RgbaImage::from_pixel(target_size, target_size, image::Rgba([128, 128, 128, 255]));
        for y in 0..new_h {
            for x in 0..new_w {
                let pixel = scaled.get_pixel(x, y);
                resized.put_pixel(x + pad_w, y + pad_h, *pixel);
            }
        }

        let mut input_data = Vec::with_capacity(1 * 3 * 640 * 640);
        let mut min_val = 1.0f32;
        let mut max_val = 0.0f32;
        let mut sum_val = 0.0f64;
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                let r = pixel[0] as f32 / 255.0;
                input_data.push(r);
                min_val = min_val.min(r);
                max_val = max_val.max(r);
                sum_val += r as f64;
            }
        }
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                let g = pixel[1] as f32 / 255.0;
                input_data.push(g);
                min_val = min_val.min(g);
                max_val = max_val.max(g);
                sum_val += g as f64;
            }
        }
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                let b = pixel[2] as f32 / 255.0;
                input_data.push(b);
                min_val = min_val.min(b);
                max_val = max_val.max(b);
                sum_val += b as f64;
            }
        }
        let mean_val = (sum_val / (3.0 * 640.0 * 640.0)) as f32;
        log::info!("[AiTracker] 输入图像统计: min={:.3}, max={:.3}, mean={:.3}", min_val, max_val, mean_val);

        let input_tensor = match Tensor::from_array((vec![1, 3, 640, 640], input_data)) {
            Ok(t) => t,
            Err(e) => {
                log::error!("[AiTracker] 创建输入张量失败: {}", e);
                return Vec::new();
            }
        };

        let outputs = match session.run(ort::inputs! { "images" => input_tensor }) {
            Ok(o) => o,
            Err(e) => {
                log::error!("[AiTracker] 模型推理失败: {}", e);
                return Vec::new();
            }
        };

        let (output_shape, output) = {
            let extract = |name: &str| outputs[name].try_extract_tensor::<f32>();
            match extract("output0") {
                Ok(o) => o,
                Err(_) => match extract("output") {
                    Ok(o) => o,
                    Err(e) => {
                        log::error!("[AiTracker] 获取输出张量失败 (output0/output): {}", e);
                        return Vec::new();
                    }
                },
            }
        };

        if output_shape.len() >= 3 {
            let dim1 = output_shape[output_shape.len() - 2] as usize;
            let dim2 = output_shape[output_shape.len() - 1] as usize;
            log::info!("[AiTracker] ONNX 输出形状: {:?}, dim1={}, dim2={}", output_shape, dim1, dim2);

            // 🔍 添加输出统计：扫描所有 8400 个 anchor 的最高 class score
            let num_classes = 80;
            let stride = 4 + num_classes; // 84
            let _anchors_count = if dim1 == stride || dim2 == stride {
                dim1.max(dim2)
            } else {
                dim1.max(dim2)
            };
            // 尝试 [1, 84, 8400] 布局 (features=84, anchors=8400, is_transposed=false)
            if dim1 == stride && dim2 > 100 {
                let mut max_score = 0.0f32;
                let mut scores_above_035 = 0u32;
                let mut scores_above_025 = 0u32;
                let mut scores_above_015 = 0u32;
                for i in 0..dim2 {
                    let mut best = 0.0f32;
                    for j in 0..num_classes {
                        let idx = (4 + j) * dim2 + i;
                        if idx < output.len() && output[idx] > best {
                            best = output[idx];
                        }
                    }
                    if best > max_score { max_score = best; }
                    if best > 0.35 { scores_above_035 += 1; }
                    if best > 0.25 { scores_above_025 += 1; }
                    if best > 0.15 { scores_above_015 += 1; }
                }
                log::info!("[AiTracker] 🔍 输出统计 [1,84,{}] 布局: max_score={:.4}, >0.35={}个, >0.25={}个, >0.15={}个", dim2, max_score, scores_above_035, scores_above_025, scores_above_015);
            }
            // 尝试 [1, 8400, 84] 布局 (is_transposed=true)
            else if dim2 == stride && dim1 > 100 {
                let mut max_score = 0.0f32;
                let mut scores_above_035 = 0u32;
                let mut scores_above_025 = 0u32;
                let mut scores_above_015 = 0u32;
                for i in 0..dim1 {
                    let offset = i * stride;
                    if offset + 4 + num_classes > output.len() { break; }
                    let mut best = 0.0f32;
                    for j in 0..num_classes {
                        let val = output[offset + 4 + j];
                        if val > best { best = val; }
                    }
                    if best > max_score { max_score = best; }
                    if best > 0.35 { scores_above_035 += 1; }
                    if best > 0.25 { scores_above_025 += 1; }
                    if best > 0.15 { scores_above_015 += 1; }
                }
                log::info!("[AiTracker] 🔍 输出统计 [1,{},84] 布局: max_score={:.4}, >0.35={}个, >0.25={}个, >0.15={}个", dim1, max_score, scores_above_035, scores_above_025, scores_above_015);
            }

            let (features, anchors, is_transposed) = if dim2 <= 100 && dim1 > 100 {
                (dim2, dim1, true)
            } else if dim1 <= 100 && dim2 > 100 {
                (dim1, dim2, false)
            } else {
                if dim1 == 56 || dim2 == 56 {
                    if dim1 == 56 {
                        (dim1, dim2, false)
                    } else {
                        (dim2, dim1, true)
                    }
                } else {
                    (84, dim1.max(dim2), dim1 > 100)
                }
            };
            log::info!("[AiTracker] 解析参数: features={}, anchors={}, is_transposed={}", features, anchors, is_transposed);

            let raw_detections = self.parse_yolox_output(output, width, height, target_type, anchors, is_transposed);
            log::info!("[AiTracker] 推理结果: 原始检测 {} 个目标 (置信度阈值 0.35)", raw_detections.len());

            // NMS: 消除重叠检测框，IoU 阈值 0.45
            let detections = nms(raw_detections, 0.45);
            log::info!("[AiTracker] NMS 后: {} 个目标 (IoU 阈值 0.45)", detections.len());

            *self.last_visible_count.lock().unwrap_or_else(|e| e.into_inner()) = detections.len();
            detections
        } else {
            log::warn!("[AiTracker] ONNX 输出维度不足: {:?}, 跳过", output_shape);
            Vec::new()
        }
    }

    /// 处理 JPEG 帧并返回所有检测结果（用于锁定模式匹配）
    pub fn process_jpeg_frame_all(&self, jpeg_data: &[u8]) -> Vec<Detection> {
        let mut session_guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return Vec::new(),
        };

        if !*self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner()) {
            return Vec::new();
        }

        *self.frame_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;

        let target_type = self.target_type.lock().unwrap_or_else(|e| e.into_inner()).clone();

        match image::load_from_memory(jpeg_data) {
            Ok(img) => {
                let (width, height) = img.dimensions();
                self.run_inference_all(session, &img.to_rgba8(), width, height, &target_type)
            }
            Err(e) => {
                log::error!("[AiTracker] 解码JPEG失败: {}", e);
                Vec::new()
            }
        }
    }

    /// 解析 YOLOX 输出（Apache 2.0, Megvii）
    /// YOLOX 输出格式: [1, num_dets, 85] 或 [num_dets, 85]
    /// 85 = 4 (x1, y1, x2, y2) + 1 (obj_conf) + 80 (cls_conf)
    /// bbox 是 640x640 空间的绝对像素坐标，需 sigmoid + letterbox 逆映射
    fn parse_yolox_output(
        &self,
        output: &[f32],
        original_width: u32,
        original_height: u32,
        target_type: &str,
        anchors: usize,
        is_transposed: bool,
    ) -> Vec<Detection> {
    let num_classes = 80usize;
    let stride = 4 + 1 + num_classes; // 85
    let confidence_threshold = *self.conf_threshold.lock().unwrap_or_else(|e| e.into_inner());
    let mut detections = Vec::new();

    for i in 0..anchors {
        let offset = if is_transposed {
            i * stride
        } else {
            i
        };

        if offset + stride > output.len() {
            break;
        }

        // YOLOX: [x1, y1, x2, y2, obj_conf, cls_conf_0, ... cls_conf_79]
        let x1 = output[offset];
        let y1 = output[offset + 1];
        let x2 = output[offset + 2];
        let y2 = output[offset + 3];
        let obj_raw = output[offset + 4];

        // sigmoid(obj)
        let obj_sig = 1.0 / (1.0 + (-obj_raw).exp());
        if obj_sig < 0.01 {
            continue;
        }

        // 找最高分数的类别: score = sigmoid(obj) * sigmoid(cls)
        let mut max_score = 0.0f32;
        let mut max_cls_id = 0usize;
        for j in 0..num_classes {
            let cls_raw = output[offset + 5 + j];
            let cls_sig = 1.0 / (1.0 + (-cls_raw).exp());
            let score = obj_sig * cls_sig;
            if score > max_score {
                max_score = score;
                max_cls_id = j;
            }
        }

        if max_score < confidence_threshold {
            continue;
        }

        let class_name = self.get_class_name(max_cls_id);
        if !target_type.is_empty()
            && !class_name.to_lowercase().contains(&target_type.to_lowercase())
        {
            continue;
        }

        // YOLOX bbox 是角点格式 (x1, y1, x2, y2)，转为中心点格式做 letterbox 逆映射
        let cx = (x1 + x2) / 2.0;
        let cy = (y1 + y2) / 2.0;
        let w = x2 - x1;
        let h = y2 - y1;
        let (xmin, ymin, xmax, ymax) =
            letterbox_to_original(cx, cy, w, h, original_width, original_height);

        detections.push(Detection {
            label: class_name,
            confidence: max_score,
            xmin,
            ymin,
            xmax,
            ymax,
            keypoints: None,
        });
    }

    detections
}


    fn get_class_name(&self, class_idx: usize) -> String {
        let names = [
            "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck", "boat",
            "traffic light", "fire hydrant", "stop sign", "parking meter", "bench", "bird", "cat",
            "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe", "backpack",
            "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard", "sports ball",
            "kite", "baseball bat", "baseball glove", "skateboard", "surfboard", "tennis racket",
            "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl", "banana", "apple",
            "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza", "donut", "cake",
            "chair", "couch", "potted plant", "bed", "dining table", "toilet", "tv", "laptop",
            "mouse", "remote", "keyboard", "cell phone", "microwave", "oven", "toaster", "sink",
            "refrigerator", "book", "clock", "vase", "scissors", "teddy bear", "hair drier",
            "toothbrush"
        ];
        if class_idx < names.len() {
            names[class_idx].to_string()
        } else {
            format!("class_{}", class_idx)
        }
    }

    /// 🎯 自由模式选目标：优先跟上一帧目标（归一化中心距离最近且 < 0.3），无匹配才选最高置信度
    pub fn select_free_target(&self, detections: &[Detection], frame_width: u32, frame_height: u32) -> Option<Detection> {
        if detections.is_empty() {
            *self.last_free_target.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return None;
        }
        let last = self.last_free_target.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let selected = if let Some((lx, ly)) = last {
            let mut best: Option<(Detection, f32)> = None;
            for d in detections {
                let cx = d.center_x() / frame_width as f32;
                let cy = d.center_y() / frame_height as f32;
                let dist = ((cx - lx).powi(2) + (cy - ly).powi(2)).sqrt();
                if dist < 0.3 {
                    match &best {
                        Some((_, bd)) if *bd <= dist => {}
                        _ => best = Some((d.clone(), dist)),
                    }
                }
            }
            best.map(|(d, _)| d)
        } else {
            None
        };
        let chosen = selected.unwrap_or_else(|| {
            detections.iter().max_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(std::cmp::Ordering::Equal)).cloned().unwrap_or_else(|| detections[0].clone())
        });
        let cx = chosen.center_x() / frame_width as f32;
        let cy = chosen.center_y() / frame_height as f32;
        *self.last_free_target.lock().unwrap_or_else(|e| e.into_inner()) = Some((cx, cy));
        *self.current_target.lock().unwrap_or_else(|e| e.into_inner()) = Some(chosen.clone());
        *self.last_visible_count.lock().unwrap_or_else(|e| e.into_inner()) = detections.len();
        Some(chosen)
    }

    pub async fn track_target(&self, detection: &Detection, frame_width: u32, frame_height: u32) -> TrackingDecision {
        // 跟踪区间控制：每 120ms 才做一次推理和跟踪，避免帧率过高导致延迟
        let elapsed = self.last_track_time.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
        if elapsed < self.track_interval {
            // 间隔内不重复推理，保持云台当前状态（不停止）
            return TrackingDecision::KeepState;
        }
        *self.last_track_time.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        let device_id = self.target_device_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if device_id.is_empty() {
            log::warn!("[AiTracker] track_target: device_id为空，无法下发PTZ命令");
            return TrackingDecision::Stop;
        }

        let ptz_manager = match self.get_ptz_manager() {
            Some(m) => m,
            None => {
                log::warn!("[AiTracker] track_target: ptz_manager未设置，无法下发PTZ命令");
                return TrackingDecision::Stop;
            }
        };

        let center_x = detection.center_x() / frame_width as f32;
        let center_y = detection.center_y() / frame_height as f32;

        let tracking_region = ptz_manager.get_ai_tracking_region_async(&device_id).await;
        if let Some(region) = &tracking_region {
            if !region.contains(center_x, center_y) {
                log::info!(
                    "[AiTracker] 目标超出跟踪区域: center=({:.3}, {:.3}), 区域=({}, {}, {}, {})",
                    center_x, center_y, region.x, region.y, region.width, region.height
                );
                return TrackingDecision::Stop;
            }
        }

        // ===== 锁定模式：只跟随锁定的目标 =====
        let is_locked = self.locked_target.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if is_locked {
            return self.track_locked_target(detection, frame_width, frame_height, &ptz_manager, &device_id).await;
        }

        // ===== 自由模式（原始行为）：居中最高置信度目标 =====
        let offset_x = center_x - 0.5;
        // 🎯 修正：画面坐标系 y 向下为正，PTZ tilt 向下为负
        // 人物在画面上半部(y<0.5)时，摄像头需向下转(tilt负方向)才能居中
        let offset_y = center_y - 0.5;

        let (pan_speed, tilt_speed, should_move, smoothed_pan_error, smoothed_tilt_error) =
            Self::compute_tracking_velocity(offset_x, offset_y, 0.0, 0.0);

        *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner()) = smoothed_pan_error;
        *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner()) = smoothed_tilt_error;

        if !should_move {
            return TrackingDecision::Stop;
        }

        log::info!(
            "[AiTracker] 自由跟踪: 偏移=({:.3}, {:.3}), 速度=({:.3}, {:.3})",
            offset_x, offset_y, pan_speed, tilt_speed
        );

        match ptz_manager.continuous_move(&device_id, pan_speed, tilt_speed, 0.0).await {
            Ok(_) => log::debug!("[AiTracker] PTZ ContinuousMove 成功: device={}", device_id),
            Err(e) => log::error!("[AiTracker] PTZ ContinuousMove 失败: device={}, error={}", device_id, e),
        }

        TrackingDecision::Move { pan_speed, tilt_speed }
    }

    /// 锁定模式下的跟踪：从所有检测结果中匹配锁定目标，只跟随它
    pub async fn track_locked(
        &self,
        all_detections: &[Detection],
        frame_width: u32,
        frame_height: u32,
    ) -> TrackingDecision {
        let device_id = self.target_device_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if device_id.is_empty() {
            return TrackingDecision::Stop;
        }

        let ptz_manager = match self.get_ptz_manager() {
            Some(m) => m,
            None => return TrackingDecision::Stop,
        };

        let matched = {
        let mut locked_guard = self.locked_target.lock().unwrap_or_else(|e| e.into_inner());
        let locked = match locked_guard.as_mut() {
            Some(l) => l,
            None => return TrackingDecision::Stop,
        };

        // 将检测结果的中心坐标转为归一化坐标
        let norm_detections: Vec<(usize, f32, f32)> = all_detections
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let cx = d.center_x() / frame_width as f32;
                let cy = d.center_y() / frame_height as f32;
                (i, cx, cy)
            })
            .collect();

        if norm_detections.is_empty() {
            // 没有检测到任何目标
            locked.lost_count += 1;
            if locked.lost_count <= 5 {
                log::info!("[AiTracker] 锁定目标丢失 {} 帧，暂不移除锁定", locked.lost_count);
            } else {
                log::warn!("[AiTracker] 锁定目标连续丢失 {} 帧，建议重新锁定", locked.lost_count);
            }
            return TrackingDecision::Stop;
        }

        // 匹配策略：找距离锚点（或上次位置）最近的目标
        // lock_current_target 已正确设置 anchor 和 last_bbox
        let (ref_x, ref_y) = if let Some(bbox) = locked.last_bbox {
            // 用上次已知 bbox 的中心
            ((bbox.0 + bbox.2) / 2.0, (bbox.1 + bbox.3) / 2.0)
        } else {
            (locked.anchor_x, locked.anchor_y)
        };

        // 匹配距离阈值（归一化坐标）：目标尺寸 * 1.0 + 容差
        let match_threshold = if let Some(bbox) = locked.last_bbox {
            let target_w = (bbox.2 - bbox.0).abs();
            let target_h = (bbox.3 - bbox.1).abs();
            (target_w.max(target_h) * 1.0).max(0.1)
        } else {
            0.15 // 初始锁定容差
        };

        // 找到距离参考点最近的检测目标（用 bbox IoU + 中心距离联合评分）
        let best_match = norm_detections
            .iter()
            .map(|(i, cx, cy)| {
                let dist = ((cx - ref_x).powi(2) + (cy - ref_y).powi(2)).sqrt();
                // 如果有 last_bbox，计算 IoU 作为辅助评分
                let iou_bonus = if let Some(bbox) = locked.last_bbox {
                    let det = &all_detections[*i];
                    let nxmin = det.xmin / frame_width as f32;
                    let nymin = det.ymin / frame_height as f32;
                    let nxmax = det.xmax / frame_width as f32;
                    let nymax = det.ymax / frame_height as f32;
                    let ix1 = nxmin.max(bbox.0);
                    let iy1 = nymin.max(bbox.1);
                    let ix2 = nxmax.min(bbox.2);
                    let iy2 = nymax.min(bbox.3);
                    let inter = (ix2 - ix1).max(0.0) * (iy2 - iy1).max(0.0);
                    let area1 = (bbox.2 - bbox.0) * (bbox.3 - bbox.1);
                    let area2 = (nxmax - nxmin) * (nymax - nymin);
                    let union = area1 + area2 - inter;
                    if union > 0.0 { inter / union } else { 0.0 }
                } else {
                    0.0
                };
                // 综合评分：距离越小越好，IoU 越大越好
                let score = dist - iou_bonus * 0.3;
                (*i, *cx, *cy, dist, score)
            })
            .min_by(|a, b| a.4.partial_cmp(&b.4).unwrap_or(std::cmp::Ordering::Equal));

        let matched = match best_match {
            Some((idx, cx, cy, dist, _)) if dist < match_threshold => {
                let det = &all_detections[idx];
                let nxmin = det.xmin / frame_width as f32;
                let nymin = det.ymin / frame_height as f32;
                let nxmax = det.xmax / frame_width as f32;
                let nymax = det.ymax / frame_height as f32;
                locked.last_bbox = Some((nxmin, nymin, nxmax, nymax));
                locked.lost_count = 0;
                log::info!(
                    "[AiTracker] 锁定目标匹配成功: dist={:.3} (阈值={:.3}), 中心=({:.3},{:.3}), 置信度={:.3}",
                    dist, match_threshold, cx, cy, det.confidence
                );
                (cx, cy)
            }
            _ => {
                // 没有匹配到锁定目标
                locked.lost_count += 1;
                log::info!(
                    "[AiTracker] 锁定目标未匹配: 最近距离={:.3} (阈值={:.3}), 丢失{}帧",
                    best_match.map(|(_, _, _, d, _)| d).unwrap_or(999.0),
                    match_threshold,
                    locked.lost_count
                );
                return TrackingDecision::Stop;
            }
        };

        matched
        };

        // 纯跟随逻辑：目标偏离画面中心时才移动
        let offset_x = matched.0 - 0.5;
        // 🎯 修正：画面坐标系 y 向下为正，PTZ tilt 向下为负
        let offset_y = matched.1 - 0.5;

        let prev_pan = *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner());
        let prev_tilt = *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner());
        let (pan_speed, tilt_speed, should_move, new_pan_err, new_tilt_err) =
            Self::compute_tracking_velocity(offset_x, offset_y, prev_pan, prev_tilt);
        *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner()) = new_pan_err;
        *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner()) = new_tilt_err;

        if !should_move {
            log::debug!(
                "[AiTracker] 锁定目标在死区内，无需移动: offset=({:.3}, {:.3})",
                offset_x, offset_y
            );
            return TrackingDecision::Stop;
        }

        log::info!(
            "[AiTracker] 跟随锁定目标: 偏移=({:.3}, {:.3}), 速度=({:.3}, {:.3})",
            offset_x, offset_y, pan_speed, tilt_speed
        );

        match ptz_manager.continuous_move(&device_id, pan_speed, tilt_speed, 0.0).await {
            Ok(_) => log::debug!("[AiTracker] PTZ ContinuousMove 成功(锁定模式): device={}", device_id),
            Err(e) => log::error!("[AiTracker] PTZ ContinuousMove 失败(锁定模式): device={}, error={}", device_id, e),
        }

        TrackingDecision::Move { pan_speed, tilt_speed }
    }

    /// 锁定模式下从单个检测结果跟踪（用于兼容旧调用路径）
    async fn track_locked_target(
        &self,
        detection: &Detection,
        frame_width: u32,
        frame_height: u32,
        ptz_manager: &Arc<PtzDeviceManager>,
        device_id: &str,
    ) -> TrackingDecision {
        // 单个检测结果时直接用
        let all = vec![detection.clone()];
        // 🎯 避免死锁：克隆 Arc 后传入内部函数，不持有外层引用进入
        let ptz_clone = Arc::clone(ptz_manager);
        self.track_locked_with_manager(&all, frame_width, frame_height, &ptz_clone, device_id).await
    }

    /// 锁定模式跟踪（传入已克隆的 ptz_manager，避免死锁）
    async fn track_locked_with_manager(
        &self,
        all_detections: &[Detection],
        frame_width: u32,
        frame_height: u32,
        ptz_manager: &Arc<PtzDeviceManager>,
        device_id: &str,
    ) -> TrackingDecision {
        let matched = {
            let mut locked_guard = self.locked_target.lock().unwrap_or_else(|e| e.into_inner());
            let locked = match locked_guard.as_mut() {
                Some(l) => l,
                None => return TrackingDecision::Stop,
            };

            // 将检测结果的中心坐标转为归一化坐标
            let norm_detections: Vec<(usize, f32, f32)> = all_detections
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let cx = d.center_x() / frame_width as f32;
                    let cy = d.center_y() / frame_height as f32;
                    (i, cx, cy)
                })
                .collect();

            if norm_detections.is_empty() {
                locked.lost_count += 1;
                if locked.lost_count <= 5 {
                    log::info!("[AiTracker] 锁定目标丢失 {} 帧，暂不移除锁定", locked.lost_count);
                } else {
                    log::warn!("[AiTracker] 锁定目标连续丢失 {} 帧，建议重新锁定", locked.lost_count);
                }
                return TrackingDecision::Stop;
            }

            // 匹配策略：找距离锚点（或上次位置）最近的目标
            let (ref_x, ref_y) = if let Some(bbox) = locked.last_bbox {
                let (xmin, ymin, xmax, ymax) = bbox;
                let last_cx = (xmin + xmax) / 2.0;
                let last_cy = (ymin + ymax) / 2.0;
                (last_cx, last_cy)
            } else if locked.anchor_x < 0.0 {
                // 自动选择模式：选置信度最高的目标
                let best_idx = all_detections
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.confidence.partial_cmp(&b.1.confidence).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let best = &all_detections[best_idx];
                let cx = best.center_x() / frame_width as f32;
                let cy = best.center_y() / frame_height as f32;
                // 更新 anchor 为选中目标的坐标
                locked.anchor_x = cx;
                locked.anchor_y = cy;
                (cx, cy)
            } else {
                (locked.anchor_x, locked.anchor_y)
            };

            let (best_idx, min_dist) = norm_detections
                .iter()
                .map(|(i, cx, cy)| {
                    let dx = cx - ref_x;
                    let dy = cy - ref_y;
                    (i, (dx * dx + dy * dy).sqrt())
                })
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((&0, f32::MAX));

            let match_threshold = 0.3; // 归一化坐标系下 30% 画面宽度的距离阈值

            let matched = if min_dist < match_threshold {
                let det = &all_detections[*best_idx];
                let cx = det.center_x() / frame_width as f32;
                let cy = det.center_y() / frame_height as f32;
                let xmin = det.xmin / frame_width as f32;
                let ymin = det.ymin / frame_height as f32;
                let xmax = det.xmax / frame_width as f32;
                let ymax = det.ymax / frame_height as f32;

                // 更新锁定目标的位置
                locked.last_bbox = Some((xmin, ymin, xmax, ymax));
                locked.lost_count = 0;

                log::info!(
                    "[AiTracker] 锁定目标匹配成功: dist={:.3} (阈值={:.3}), 中心=({:.3},{:.3}), 置信度={:.3}",
                    min_dist, match_threshold, cx, cy, det.confidence
                );
                (cx, cy)
            } else {
                locked.lost_count += 1;
                log::info!(
                    "[AiTracker] 锁定目标未匹配: 最近距离={:.3} (阈值={:.3}), 丢失{}帧",
                    min_dist, match_threshold, locked.lost_count
                );
                return TrackingDecision::Stop;
            };

            matched
        };

        // 纯跟随逻辑：目标偏离画面中心时才移动
        let offset_x = matched.0 - 0.5;
        // 🎯 修正：画面坐标系 y 向下为正，PTZ tilt 向下为负
        let offset_y = matched.1 - 0.5;

        let prev_pan = *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner());
        let prev_tilt = *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner());
        let (pan_speed, tilt_speed, should_move, new_pan_err, new_tilt_err) =
            Self::compute_tracking_velocity(offset_x, offset_y, prev_pan, prev_tilt);
        *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner()) = new_pan_err;
        *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner()) = new_tilt_err;

        if !should_move {
            log::debug!(
                "[AiTracker] 锁定目标在死区内，无需移动: offset=({:.3}, {:.3})",
                offset_x, offset_y
            );
            return TrackingDecision::Stop;
        }

        log::info!(
            "[AiTracker] 跟随锁定目标: 偏移=({:.3}, {:.3}), 速度=({:.3}, {:.3})",
            offset_x, offset_y, pan_speed, tilt_speed
        );

        match ptz_manager.continuous_move(device_id, pan_speed, tilt_speed, 0.0).await {
            Ok(_) => log::debug!("[AiTracker] PTZ ContinuousMove 成功(锁定模式): device={}", device_id),
            Err(e) => log::error!("[AiTracker] PTZ ContinuousMove 失败(锁定模式): device={}, error={}", device_id, e),
        }

        TrackingDecision::Move { pan_speed, tilt_speed }
    }

    fn compute_tracking_velocity(
        offset_x: f32,
        offset_y: f32,
        prev_pan_error: f32,
        prev_tilt_error: f32,
    ) -> (f64, f64, bool, f32, f32) {
        const DEADZONE: f32 = 0.04;       // 死区，防止微小抖动
        const MAX_SPEED: f64 = 0.5;       // 最大速度（降低防过冲）
        const KP: f64 = 1.2;              // 比例增益
        const KD: f64 = 0.3;              // 微分增益（阻尼，防振荡）

        let pan_in_deadzone = offset_x.abs() < DEADZONE;
        let tilt_in_deadzone = offset_y.abs() < DEADZONE;
        if pan_in_deadzone && tilt_in_deadzone {
            return (0.0, 0.0, false, offset_x, offset_y);
        }

        // PD 控制：速度 = Kp * error + Kd * (error - prev_error)
        let pan_speed = if pan_in_deadzone {
            0.0
        } else {
            let p = offset_x as f64 * KP;
            let d = (offset_x - prev_pan_error) as f64 * KD;
            (p + d).clamp(-MAX_SPEED, MAX_SPEED)
        };
        let tilt_speed = if tilt_in_deadzone {
            0.0
        } else {
            let p = offset_y as f64 * KP;
            let d = (offset_y - prev_tilt_error) as f64 * KD;
            (p + d).clamp(-MAX_SPEED, MAX_SPEED)
        };

        let should_move = pan_speed.abs() > 0.0 || tilt_speed.abs() > 0.0;
        (pan_speed, tilt_speed, should_move, offset_x, offset_y)
    }

    pub async fn process_and_track(&self, frame_data: &[u8], width: u32, height: u32) {
        let detection = self.process_frame(frame_data, width, height);
        let decision = if let Some(det) = detection {
            self.track_target(&det, width, height).await
        } else {
            TrackingDecision::Stop
        };

        if let TrackingDecision::Stop = decision {
            let device_id = self.get_target_device_id();
            if !device_id.is_empty() {
                if let Some(manager) = self.get_ptz_manager() {
                    match manager.stop(&device_id).await {
                        Ok(_) => log::debug!("[AiTracker] PTZ Stop 成功: device={}", device_id),
                        Err(e) => log::warn!("[AiTracker] PTZ Stop 失败: device={}, error={}", device_id, e),
                    }
                }
            }
        }
    }
}

#[derive(Debug)]
pub enum TrackingDecision {
    Move { pan_speed: f64, tilt_speed: f64 },
    Stop,
    KeepState,
}

#[cfg(test)]
mod tests {
    use super::AiTracker;

    #[test]
    fn compute_tracking_velocity_applies_deadzone() {
        // 死区 0.03，0.01 应在死区内
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.01, 0.01, 0.0, 0.0);
        assert_eq!(pan_speed, 0.0);
        assert_eq!(tilt_speed, 0.0);
        assert!(!should_move);
    }

    #[test]
    fn compute_tracking_velocity_proportional_step() {
        // 大偏移应产生大速度，方向与偏移一致
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.3, -0.2, 0.0, 0.0);
        assert!(should_move);
        // GAIN=1.5: pan=0.3*1.5=0.45, tilt=-0.2*1.5=-0.3
        assert!((pan_speed - 0.45).abs() < 0.001);
        assert!((tilt_speed - (-0.3)).abs() < 0.001);
    }

    #[test]
    fn compute_tracking_velocity_caps_at_max() {
        // 极大偏移应被 MAX_SPEED=0.8 限幅
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.5, 0.5, 0.5, 0.5);
        assert!(should_move);
        assert!((pan_speed - 0.8).abs() < 0.001);
        assert!((tilt_speed - 0.8).abs() < 0.001);
    }

    #[test]
    fn compute_tracking_velocity_independent_deadzone() {
        // pan 在死区内，tilt 不在 → pan=0, tilt!=0
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.01, 0.3, 0.0, 0.0);
        assert!(should_move);
        assert_eq!(pan_speed, 0.0);
        assert!((tilt_speed - 0.3).abs() < 0.001);
    }
}

unsafe impl Send for AiTracker {}
unsafe impl Sync for AiTracker {}
