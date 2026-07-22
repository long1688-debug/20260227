use crate::ptz::PtzDeviceManager;
use image::{GenericImageView, RgbaImage};
use ort::execution_providers::DirectMLExecutionProvider;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// COCO 17 关键点名称
pub const COCO_KEYPOINT_NAMES: [&str; 17] = [
    "nose",
    "left_eye",
    "right_eye",
    "left_ear",
    "right_ear",
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
];

/// YOLOv8-pose 输出每个关键点的维度（x, y, conf）
pub const KEYPOINT_DATA_LEN: usize = 51; // 17 * 3

/// YOLOv8 检测头输出的基础维度：cx, cy, w, h, conf
pub const POSE_BASE_DATA_LEN: usize = 5;

/// YOLOv8-pose 每个检测目标的特征数：5 (box) + 51 (17 keypoints * 3)
pub const POSE_STRIDE: usize = POSE_BASE_DATA_LEN + KEYPOINT_DATA_LEN; // 56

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
            track_interval: Duration::from_millis(200),
            frame_count: Mutex::new(0),
            detection_count: Mutex::new(0),
            current_target: Mutex::new(None),
            last_pan_error: Mutex::new(0.0),
            last_tilt_error: Mutex::new(0.0),
        }
    }

    pub fn set_ptz_manager(&self, manager: Arc<PtzDeviceManager>) {
        *self.ptz_manager.lock().unwrap_or_else(|e| e.into_inner()) = Some(manager);
    }

    pub async fn load_model(&self, model_path: &str) -> Result<String, String> {
        log::info!("[AiTracker] 加载模型: {}", model_path);

        // 🎯 Windows 下启用 DirectML GPU 加速
        #[cfg(target_os = "windows")]
        {
            ort::init()
                .with_execution_providers([
                    DirectMLExecutionProvider::default().build()
                ])
                .commit();
            log::info!("[AiTracker] ONNX Runtime 已启用 DirectML (GPU) 加速");
        }
        #[cfg(not(target_os = "windows"))]
        {
            ort::init().commit();
            log::info!("[AiTracker] ONNX Runtime 使用 CPU 推理 (非 Windows 平台)");
        }

        let model_path_clone = model_path.to_string();
        let session = tokio::task::spawn_blocking(move || {
            let mut builder = Session::builder()
                .map_err(|e| format!("创建Session失败: {}", e))?;

            // 🎯 使用 Level3 优化（最大优化，包含算子融合和常量折叠）
            builder = builder
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| format!("设置优化级别失败: {}", e))?;

            let session = builder
                .commit_from_file(&model_path_clone)
                .map_err(|e| format!("加载模型失败: {}", e))?;

            Ok::<Session, String>(session)
        })
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?;

        let session = session?;

        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
        *self.model_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(model_path.to_string());

        log::info!("[AiTracker] 模型加载成功 (DirectML GPU 加速已启用)");
        Ok("模型加载成功".to_string())
    }

    pub fn is_model_loaded(&self) -> bool {
        self.session.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn is_tracking_enabled(&self) -> bool {
        *self.tracking_enabled.lock().unwrap_or_else(|e| e.into_inner())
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
        }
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
        // 🎯 Letterbox resize: 保持宽高比，填充灰色(128)到 640x640
        // 这是 YOLOv8 标准预处理方式，避免直接 resize 导致图像扭曲
        let target_size = 640u32;
        let scale = (target_size as f32 / width as f32).min(target_size as f32 / height as f32);
        let new_w = (width as f32 * scale).round() as u32;
        let new_h = (height as f32 * scale).round() as u32;
        let pad_w = (target_size - new_w) / 2;
        let pad_h = (target_size - new_h) / 2;

        // 先缩放到保持比例的尺寸
        let scaled = image::imageops::resize(img, new_w, new_h, image::imageops::FilterType::Triangle);
        // 创建 640x640 的灰色背景
        let mut resized = image::RgbaImage::from_pixel(target_size, target_size, image::Rgba([128, 128, 128, 255]));
        // 将缩放后的图像复制到中心位置
        for y in 0..new_h {
            for x in 0..new_w {
                let pixel = scaled.get_pixel(x, y);
                resized.put_pixel(x + pad_w, y + pad_h, *pixel);
            }
        }

        log::debug!(
            "[AiTracker] Letterbox: {}x{} -> {}x{} (scale={:.3}, pad=({},{}) to 640x640)",
            width, height, new_w, new_h, scale, pad_w, pad_h
        );

        let mut input_data = Vec::with_capacity(1 * 3 * 640 * 640);
        // 🎯 关键修复：YOLOv8 ONNX 模型期望 NCHW 格式 (channel-first)
        // 必须先收集所有 R，再收集所有 G，最后收集所有 B
        // 错误做法: [R1,G1,B1, R2,G2,B2, ...] (interleaved) → 这会导致 channel 0 混入 RGB
        // 正确做法: [R1,R2,..., G1,G2,..., B1,B2,...] (channel-first)
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                input_data.push(pixel[0] as f32 / 255.0); // R channel
            }
        }
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                input_data.push(pixel[1] as f32 / 255.0); // G channel
            }
        }
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                input_data.push(pixel[2] as f32 / 255.0); // B channel
            }
        }

        let input_tensor = Tensor::from_array((vec![1, 3, 640, 640], input_data))
            .map_err(|e| {
                log::error!("[AiTracker] 创建输入张量失败: {}", e);
                e
            })
            .ok()?;

        let outputs = session.run(ort::inputs! {
            "images" => input_tensor
        }).map_err(|e| {
            log::error!("[AiTracker] 模型推理失败: {}", e);
            e
        }).ok()?;

        let (output_shape, output) = outputs["output0"].try_extract_tensor::<f32>().map_err(|e| {
            log::error!("[AiTracker] 获取输出张量失败: {}", e);
            e
        }).ok()?;

        log::debug!(
            "[AiTracker] 输出张量维度: {:?}, 元素数: {}",
            output_shape,
            output.len()
        );

        // 根据输出维度自动判断模型类型
        // YOLOv8 检测: [1, 84, 8400] 或 [1, 8400, 84]  (4 box + 80 classes)
        // YOLOv8-pose: [1, 56, 8400] 或 [1, 8400, 56] (4 box + 1 conf + 51 kpt)
        // YOLOv8-pose (1 class): [1, 56, 300] 或类似
        let detections = if output_shape.len() >= 3 {
            let dim1 = output_shape[output_shape.len() - 2] as usize;
            let dim2 = output_shape[output_shape.len() - 1] as usize;

            // 判断布局：[1, features, anchors] 还是 [1, anchors, features]
            // features: 84=检测(4+80), 56=pose(5+51)
            let (features, anchors, is_transposed) = if dim2 <= 100 && dim1 > 100 {
                // [1, anchors, features] 布局
                (dim2, dim1, true)
            } else if dim1 <= 100 && dim2 > 100 {
                // [1, features, anchors] 布局 (标准 YOLOv8 输出)
                (dim1, dim2, false)
            } else {
                // 检查是否为 pose 模型（features=56, anchors 较小如 300）
                if dim1 == 56 || dim2 == 56 {
                    if dim1 == 56 {
                        (dim1, dim2, false)
                    } else {
                        (dim2, dim1, true)
                    }
                } else {
                    // 降级到标准检测解析
                    (84, dim1.max(dim2), dim1 > 100)
                }
            };

            log::debug!(
                "[AiTracker] 解析: features={}, anchors={}, transposed={}",
                features,
                anchors,
                is_transposed
            );

            if features == POSE_STRIDE {
                // YOLOv8-pose 模型 (56 features = 5 + 51)
                self.parse_yolov8_pose_output(
                    output,
                    width,
                    height,
                    target_type,
                    anchors,
                    is_transposed,
                )
            } else {
                // 标准 YOLOv8 检测模型 (84 features = 4 + 80)
                self.parse_yolov8_output(
                    output,
                    width,
                    height,
                    target_type,
                    anchors,
                    is_transposed,
                )
            }
        } else {
            // 1D 输出，降级到旧解析（保持向后兼容）
            self.parse_yolov8_output_legacy(output, width, height, target_type)
        };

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

    /// 旧版 1D 输出解析（向后兼容）
    fn parse_yolov8_output_legacy(&self, output: &[f32], original_width: u32, original_height: u32, target_type: &str) -> Vec<Detection> {
        let mut detections = Vec::new();
        let num_classes = 80;
        let stride = 4 + num_classes; // 84 (YOLOv8: no objectness)

        if output.len() < stride {
            return detections;
        }

        let num_detections = output.len() / stride;

        for i in 0..num_detections {
            let offset = i * stride;
            let x_center = output[offset];
            let y_center = output[offset + 1];
            let w = output[offset + 2];
            let h = output[offset + 3];

            // class scores start at offset + 4
            let class_start = offset + 4;
            let class_end = class_start + num_classes;

            if class_end > output.len() {
                continue;
            }

            let class_probs = &output[class_start..class_end];
            let (class_idx, &class_prob) = class_probs
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((0, &0.0f32));

            // YOLOv8: class_prob directly is confidence
            if class_prob < 0.25 {
                continue;
            }

            let class_name = self.get_class_name(class_idx);

            if !target_type.is_empty() && !class_name.to_lowercase().contains(&target_type.to_lowercase()) {
                continue;
            }

            // 🎯 Letterbox 坐标逆映射: 640x640 letterbox -> original
            let (xmin, ymin, xmax, ymax) = letterbox_to_original(
                x_center, y_center, w, h, original_width, original_height,
            );

            detections.push(Detection {
                label: class_name,
                confidence: class_prob,
                xmin,
                ymin,
                xmax,
                ymax,
                keypoints: None,
            });
        }

        detections
    }

    /// 解析 YOLOv8 检测输出 (2D tensor)
    /// YOLOv8 格式: [1, 84, 8400] 或 [1, 8400, 84]
    /// 84 = 4 (bbox: cx, cy, w, h) + 80 (class scores)
    /// 注意: YOLOv8 没有 objectness 分数，类别分数直接作为 confidence
    fn parse_yolov8_output(
        &self,
        output: &[f32],
        original_width: u32,
        original_height: u32,
        target_type: &str,
        anchors: usize,
        is_transposed: bool,
    ) -> Vec<Detection> {
        let mut detections = Vec::new();
        let num_classes = 80;
        let stride = 4 + num_classes; // 84 (YOLOv8: no objectness)

        if output.len() < stride {
            return detections;
        }

        for i in 0..anchors {
            // 根据布局获取第 i 个检测的 bbox 和类别概率
            let (x_center, y_center, w, h, class_idx, class_prob) = if is_transposed {
                // [1, anchors, features] 布局: 第 i 个检测从 offset = i * stride 开始
                let offset = i * stride;
                if offset + stride > output.len() {
                    break;
                }
                let cx = output[offset];
                let cy = output[offset + 1];
                let bw = output[offset + 2];
                let bh = output[offset + 3];
                // class scores 在 [offset+4 .. offset+4+num_classes]
                let class_probs = &output[offset + 4..offset + 4 + num_classes];
                let (idx, &prob) = class_probs
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or((0, &0.0f32));
                (cx, cy, bw, bh, idx, prob)
            } else {
                // [1, features, anchors] 布局 (标准 YOLOv8 ONNX 输出)
                // bbox: output[0..4 * anchors], 第 j 个 anchor 的 bbox 分量在 output[j*anchors + i] (j=0..3)
                let cx = output[i];
                let cy = output[anchors + i];
                let bw = output[2 * anchors + i];
                let bh = output[3 * anchors + i];
                // class scores: output[4*anchors .. 84*anchors], class j 的分数在 output[(4+j)*anchors + i]
                let mut best_class = 0;
                let mut best_prob = 0.0f32;
                for j in 0..num_classes {
                    let idx = (4 + j) * anchors + i;
                    if idx >= output.len() {
                        break;
                    }
                    if output[idx] > best_prob {
                        best_prob = output[idx];
                        best_class = j;
                    }
                }
                (cx, cy, bw, bh, best_class, best_prob)
            };

            // YOLOv8: class_prob 直接作为 confidence（无 objectness）
            if class_prob < 0.25 {
                continue;
            }

            let class_name = self.get_class_name(class_idx);

            if !target_type.is_empty()
                && !class_name
                    .to_lowercase()
                    .contains(&target_type.to_lowercase())
            {
                continue;
            }

            // 🎯 Letterbox 坐标逆映射: 640x640 letterbox -> original
            let (xmin, ymin, xmax, ymax) = letterbox_to_original(
                x_center, y_center, w, h, original_width, original_height,
            );

            detections.push(Detection {
                label: class_name,
                confidence: class_prob,
                xmin,
                ymin,
                xmax,
                ymax,
                keypoints: None,
            });
        }

        detections
    }

    /// 解析 YOLOv8-pose 输出
    /// YOLOv8-pose 输出格式: [1, 56, 8400] 或 [1, 8400, 56]
    /// 56 = 5 (cx, cy, w, h, conf) + 51 (17 keypoints * 3: x, y, conf)
    /// 关键点坐标是相对于 640x640 输入图像的绝对像素值
    fn parse_yolov8_pose_output(
        &self,
        output: &[f32],
        original_width: u32,
        original_height: u32,
        target_type: &str,
        anchors: usize,
        is_transposed: bool,
    ) -> Vec<Detection> {
        let mut detections = Vec::new();

        for i in 0..anchors {
            // 获取检测框数据
            let (x_center, y_center, w, h, confidence) = if is_transposed {
                // [1, anchors, features] 布局
                let offset = i * POSE_STRIDE;
                if offset + POSE_STRIDE > output.len() {
                    break;
                }
                (
                    output[offset],
                    output[offset + 1],
                    output[offset + 2],
                    output[offset + 3],
                    output[offset + 4],
                )
            } else {
                // [1, features, anchors] 布局 (标准 YOLOv8-pose ONNX 输出)
                if i + 5 * anchors > output.len() {
                    break;
                }
                (
                    output[i],
                    output[i + anchors],
                    output[i + 2 * anchors],
                    output[i + 3 * anchors],
                    output[i + 4 * anchors],
                )
            };

            if confidence < 0.25 {
                continue;
            }

            // YOLOv8-pose 只有 "person" 类
            let class_name = "person".to_string();
            if !target_type.is_empty()
                && !class_name
                    .to_lowercase()
                    .contains(&target_type.to_lowercase())
            {
                continue;
            }

            // 提取 17 个关键点
            let mut keypoints = Vec::with_capacity(17);
            for kpt_idx in 0..17 {
                let (kpt_x, kpt_y, kpt_conf) = if is_transposed {
                    // [1, anchors, features] 布局
                    let kpt_offset = i * POSE_STRIDE + POSE_BASE_DATA_LEN + kpt_idx * 3;
                    if kpt_offset + 2 >= output.len() {
                        break;
                    }
                    (
                        output[kpt_offset],
                        output[kpt_offset + 1],
                        output[kpt_offset + 2],
                    )
                } else {
                    // [1, features, anchors] 布局
                    let kpt_x_idx = (POSE_BASE_DATA_LEN + kpt_idx * 3) * anchors + i;
                    let kpt_y_idx = (POSE_BASE_DATA_LEN + kpt_idx * 3 + 1) * anchors + i;
                    let kpt_conf_idx = (POSE_BASE_DATA_LEN + kpt_idx * 3 + 2) * anchors + i;
                    if kpt_conf_idx >= output.len() {
                        break;
                    }
                    (output[kpt_x_idx], output[kpt_y_idx], output[kpt_conf_idx])
                };

                // 关键点坐标是 640x640 输入空间的绝对像素值，需要缩放到原始图像尺寸
                let scaled_x = kpt_x / 640.0 * original_width as f32;
                let scaled_y = kpt_y / 640.0 * original_height as f32;

                keypoints.push(Keypoint::new(
                    scaled_x,
                    scaled_y,
                    kpt_conf,
                    COCO_KEYPOINT_NAMES[kpt_idx],
                ));
            }

            let xmin = ((x_center - w / 2.0) / 640.0 * original_width as f32).max(0.0);
            let ymin = ((y_center - h / 2.0) / 640.0 * original_height as f32).max(0.0);
            let xmax = ((x_center + w / 2.0) / 640.0 * original_width as f32).min(original_width as f32);
            let ymax = ((y_center + h / 2.0) / 640.0 * original_height as f32).min(original_height as f32);

            // 计算关键点统计信息用于日志
            let visible_kpts = keypoints.iter().filter(|k| k.confidence > 0.3).count();
            log::debug!(
                "[AiTracker] Pose 检测: conf={:.3}, box=({:.0},{:.0},{:.0},{:.0}), 可见关键点={}/17",
                confidence,
                xmin,
                ymin,
                xmax,
                ymax,
                visible_kpts
            );

            detections.push(Detection {
                label: class_name,
                confidence,
                xmin,
                ymin,
                xmax,
                ymax,
                keypoints: Some(keypoints),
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

    pub async fn track_target(&self, detection: &Detection, frame_width: u32, frame_height: u32) -> TrackingDecision {
        let now = Instant::now();
        let last_time = *self.last_track_time.lock().unwrap_or_else(|e| e.into_inner());

        if now.duration_since(last_time) < self.track_interval {
            return TrackingDecision::Stop;
        }

        *self.last_track_time.lock().unwrap_or_else(|e| e.into_inner()) = now;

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
        if let Some(region) = tracking_region {
            if !region.contains(center_x, center_y) {
                log::info!(
                    "[AiTracker] 目标超出跟踪区域: center=({:.3}, {:.3}), 区域=({}, {}, {}, {})",
                    center_x, center_y, region.x, region.y, region.width, region.height
                );
                return TrackingDecision::Stop;
            }
        }

        // 🎯 边界保护：如果目标检测框接近或超出画面边缘，停止转动防止画面空转
        const BOUNDARY_MARGIN: f32 = 0.02;
        if center_x < BOUNDARY_MARGIN || center_x > 1.0 - BOUNDARY_MARGIN ||
           center_y < BOUNDARY_MARGIN || center_y > 1.0 - BOUNDARY_MARGIN {
            log::info!(
                "[AiTracker] 目标接近画面边界(center_x={:.3}, center_y={:.3})，停止转动防止画面空转",
                center_x, center_y
            );
            return TrackingDecision::Stop;
        }

        let offset_x = center_x - 0.5;
        let offset_y = center_y - 0.5;

        let prev_pan_error = *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner());
        let prev_tilt_error = *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner());
        let (pan_speed, tilt_speed, should_move, smoothed_pan_error, smoothed_tilt_error) =
            Self::compute_tracking_velocity(offset_x, offset_y, prev_pan_error, prev_tilt_error);

        *self.last_pan_error.lock().unwrap_or_else(|e| e.into_inner()) = smoothed_pan_error;
        *self.last_tilt_error.lock().unwrap_or_else(|e| e.into_inner()) = smoothed_tilt_error;

        if !should_move {
            log::debug!(
                "[AiTracker] 目标在死区内，无需移动: offset=({:.3}, {:.3})",
                offset_x, offset_y
            );
            return TrackingDecision::Stop;
        }

        log::info!(
            "[AiTracker] 跟踪目标: 设备={}, 画面偏移=({:.3}, {:.3}), PTZ相对步进=({:.3}, {:.3})",
            device_id, offset_x, offset_y, pan_speed, tilt_speed
        );

        match ptz_manager.relative_move(&device_id, pan_speed, tilt_speed, 0.0).await {
            Ok(_) => log::debug!("[AiTracker] PTZ RelativeMove 下发成功: device={}", device_id),
            Err(e) => log::error!("[AiTracker] PTZ RelativeMove 下发失败: device={}, error={}", device_id, e),
        }

        TrackingDecision::Move { pan_speed, tilt_speed }
    }

    fn compute_tracking_velocity(
        offset_x: f32,
        offset_y: f32,
        prev_pan_error: f32,
        prev_tilt_error: f32,
    ) -> (f64, f64, bool, f32, f32) {
        const DEADZONE: f32 = 0.02;
        const SMOOTHING: f32 = 0.6;
        const STEP_SCALE: f64 = 0.10;
        const MAX_STEP: f64 = 0.10;

        let abs_offset_x = offset_x.abs();
        let abs_offset_y = offset_y.abs();
        if abs_offset_x < DEADZONE && abs_offset_y < DEADZONE {
            return (0.0, 0.0, false, 0.0, 0.0);
        }

        let smoothed_pan_error = prev_pan_error * (1.0 - SMOOTHING) + offset_x * SMOOTHING;
        let smoothed_tilt_error = prev_tilt_error * (1.0 - SMOOTHING) + offset_y * SMOOTHING;

        let pan_step = (smoothed_pan_error as f64 * STEP_SCALE).clamp(-MAX_STEP, MAX_STEP);
        let tilt_step = (smoothed_tilt_error as f64 * STEP_SCALE).clamp(-MAX_STEP, MAX_STEP);

        (pan_step, tilt_step, true, smoothed_pan_error, smoothed_tilt_error)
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
}

#[cfg(test)]
mod tests {
    use super::AiTracker;

    #[test]
    fn compute_tracking_velocity_applies_deadzone() {
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.02, 0.02, 0.0, 0.0);
        assert_eq!(pan_speed, 0.0);
        assert_eq!(tilt_speed, 0.0);
        assert!(!should_move);
    }

    #[test]
    fn compute_tracking_velocity_smooths_and_caps_speed() {
        let (pan_speed, tilt_speed, should_move, _, _) = AiTracker::compute_tracking_velocity(0.25, -0.15, 0.1, 0.2);
        assert!(should_move);
        assert!(pan_speed.abs() < 0.25 * 0.18 + 0.0001);
        assert!(tilt_speed.abs() < 0.15 * 0.18 + 0.0001);
        assert!(pan_speed.abs() <= 0.12 + 0.0001);
        assert!(tilt_speed.abs() <= 0.12 + 0.0001);
    }
}

unsafe impl Send for AiTracker {}
unsafe impl Sync for AiTracker {}
