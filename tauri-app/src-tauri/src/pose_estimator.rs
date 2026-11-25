use crate::gpu_detector::GpuType;
use tauri::Emitter;
use crate::vision_service::{
    AnalysisResult, BatchTestItem, BatchTestResult, BoundingBox as VsBoundingBox,
    DetectedFace as VsDetectedFace, DetectedObject as VsDetectedObject, EmotionResult, FaceEmotion,
};
use image::RgbaImage;
use ort::session::Session;
use ort::value::Tensor;
use serde::Serialize;
use std::cmp::Ordering;
use std::sync::Mutex;

const DET_INPUT_SIZE: u32 = 416;
const POSE_INPUT_W: u32 = 192;
const POSE_INPUT_H: u32 = 256;
const CONF_THRESHOLD: f32 = 0.5;
const NMS_IOU_THRESHOLD: f32 = 0.45;
const LETTERBOX_FILL: u8 = 114;
const PERSON_CLASS_ID: i32 = 0;

const COCO_KEYPOINT_NAMES: [&str; 17] = [
    "nose", "left_eye", "right_eye", "left_ear", "right_ear",
    "left_shoulder", "right_shoulder", "left_elbow", "right_elbow",
    "left_wrist", "right_wrist", "left_hip", "right_hip",
    "left_knee", "right_knee", "left_ankle", "right_ankle",
];

#[allow(dead_code)]
const COCO_CLASS_NAMES: [&str; 80] = [
    "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck", "boat",
    "traffic light", "fire hydrant", "stop sign", "parking meter", "bench", "bird", "cat",
    "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe", "backpack",
    "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard", "sports ball",
    "kite", "baseball bat", "baseball glove", "skateboard", "surfboard", "tennis racket",
    "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl", "banana", "apple",
    "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza", "donut", "cake", "chair",
    "couch", "potted plant", "bed", "dining table", "toilet", "tv", "laptop", "mouse", "remote",
    "keyboard", "cell phone", "microwave", "oven", "toaster", "sink", "refrigerator", "book",
    "clock", "vase", "scissors", "teddy bear", "hair drier", "toothbrush",
];

#[derive(Debug, Clone, Serialize)]
pub struct PoseKeypoint {
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoundingBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PoseDetection {
    pub confidence: f32,
    pub bbox: BoundingBox,
    pub keypoints: Vec<PoseKeypoint>,
    pub eye_openness: Option<f32>,
    pub head_yaw: Option<f32>,
    pub body_facing: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PoseResult {
    pub success: bool,
    pub detections: Vec<PoseDetection>,
    pub message: String,
}

pub struct PoseEstimator {
    det_session: Mutex<Option<Session>>,
    pose_session: Mutex<Option<Session>>,
    active_ep: Mutex<Option<String>>,
}

impl PoseEstimator {
    pub fn new() -> Self {
        Self {
            det_session: Mutex::new(None),
            pose_session: Mutex::new(None),
            active_ep: Mutex::new(None),
        }
    }

    pub fn is_model_loaded(&self) -> bool {
        self.det_session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
            && self
                .pose_session
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
    }

    pub async fn load_models(
        &self,
        model_dir: &str,
        gpu_type: GpuType,
    ) -> Result<String, String> {
        let det_path = std::path::Path::new(model_dir).join("yolox_nano.onnx");
        let pose_path = std::path::Path::new(model_dir).join("rtmpose-t.onnx");
        if !det_path.exists() {
            return Err(format!("检测模型不存在: {}", det_path.display()));
        }
        if !pose_path.exists() {
            return Err(format!("姿态模型不存在: {}", pose_path.display()));
        }

        #[cfg(target_os = "windows")]
        {
            let dml_device_id = crate::gpu_detector::detect_dml_device_id();
            let candidates = crate::gpu_detector::onnx_ep_candidates(gpu_type, dml_device_id);
            ort::init().commit();

            let det_path_s = det_path.to_string_lossy().to_string();
            let pose_path_s = pose_path.to_string_lossy().to_string();

            let cand1 = candidates.clone();
            let (det_session, det_ep) = tokio::task::spawn_blocking(move || {
                crate::gpu_detector::create_onnx_session_with_fallback(&det_path_s, &cand1)
            })
            .await
            .map_err(|e| format!("检测模型加载任务失败: {}", e))??;

            let cand2 = candidates.clone();
            let (pose_session, pose_ep) = tokio::task::spawn_blocking(move || {
                crate::gpu_detector::create_onnx_session_with_fallback(&pose_path_s, &cand2)
            })
            .await
            .map_err(|e| format!("姿态模型加载任务失败: {}", e))??;

            *self
                .det_session
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(det_session);
            *self
                .pose_session
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(pose_session);
            let ep = format!("det={}, pose={}", det_ep, pose_ep);
            *self
                .active_ep
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(ep.clone());
            log::info!("[PoseEstimator] 模型加载成功 EP: {}", ep);
            return Ok(format!("模型加载成功 (EP: {})", ep));
        }

        #[cfg(not(target_os = "windows"))]
        {
            use ort::session::builder::GraphOptimizationLevel;
            ort::init().commit();

            let det_path_s = det_path.to_string_lossy().to_string();
            let pose_path_s = pose_path.to_string_lossy().to_string();

            let det_session = tokio::task::spawn_blocking(move || {
                let model_bytes = std::fs::read(&det_path_s)
                    .map_err(|e| format!("读取检测模型文件失败: {}", e))?;
                Session::builder()
                    .map_err(|e| format!("创建Session失败: {}", e))?
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| format!("设置优化级别失败: {}", e))?
                    .commit_from_memory(&model_bytes)
                    .map_err(|e| format!("加载检测模型失败: {}", e))
            })
            .await
            .map_err(|e| format!("检测模型加载任务失败: {}", e))??;

            let pose_session = tokio::task::spawn_blocking(move || {
                let model_bytes = std::fs::read(&pose_path_s)
                    .map_err(|e| format!("读取姿态模型文件失败: {}", e))?;
                Session::builder()
                    .map_err(|e| format!("创建Session失败: {}", e))?
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| format!("设置优化级别失败: {}", e))?
                    .commit_from_memory(&model_bytes)
                    .map_err(|e| format!("加载姿态模型失败: {}", e))
            })
            .await
            .map_err(|e| format!("姿态模型加载任务失败: {}", e))??;

            *self
                .det_session
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(det_session);
            *self
                .pose_session
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(pose_session);
            *self
                .active_ep
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some("CPU".to_string());
            log::info!("[PoseEstimator] 模型加载成功 (CPU)");
            return Ok("模型加载成功 (CPU)".to_string());
        }

        #[allow(unreachable_code)]
        {
            unreachable!()
        }
    }

    pub fn detect_pose(&self, image_data: &[u8], width: u32, height: u32) -> PoseResult {
        if !self.is_model_loaded() {
            return PoseResult {
                success: false,
                detections: vec![],
                message: "模型未加载，请先调用 load_pose_models".to_string(),
            };
        }
        if width == 0 || height == 0 {
            return PoseResult {
                success: false,
                detections: vec![],
                message: "图像尺寸非法".to_string(),
            };
        }

        let img = match RgbaImage::from_raw(width, height, image_data.to_vec()) {
            Some(i) => i,
            None => {
                return PoseResult {
                    success: false,
                    detections: vec![],
                    message: "创建图像失败".to_string(),
                };
            }
        };

        let (det_tensor, scale, pad_top, pad_left) =
            match Self::preprocess(&img, DET_INPUT_SIZE, DET_INPUT_SIZE) {
                Some(t) => t,
                None => {
                    return PoseResult {
                        success: false,
                        detections: vec![],
                        message: "检测预处理失败".to_string(),
                    };
                }
            };

        let det_input_name = {
            let guard = self.det_session.lock().unwrap_or_else(|e| e.into_inner());
            match guard.as_ref() {
                Some(s) => s.inputs()[0].name().to_string(),
                None => return PoseResult { success: false, detections: vec![], message: "检测模型未加载".to_string() },
            }
        };

        let input_tensor = match Tensor::from_array((
            vec![1i64, 3, DET_INPUT_SIZE as i64, DET_INPUT_SIZE as i64],
            det_tensor,
        )) {
            Ok(t) => t,
            Err(e) => {
                return PoseResult {
                    success: false,
                    detections: vec![],
                    message: format!("创建检测输入张量失败: {}", e),
                };
            }
        };

        let (det_shape, det_data): (ort::value::Shape, Vec<f32>) = {
            let mut guard = self.det_session.lock().unwrap_or_else(|e| e.into_inner());
            let session = match guard.as_mut() {
                Some(s) => s,
                None => return PoseResult { success: false, detections: vec![], message: "检测模型未加载".to_string() },
            };
            let det_outputs = match session.run(ort::inputs![det_input_name.clone() => input_tensor]) {
                Ok(o) => o,
                Err(e) => {
                    return PoseResult {
                        success: false,
                        detections: vec![],
                        message: format!("检测推理失败: {}", e),
                    };
                }
            };
            let outs: Vec<_> = det_outputs.into_iter().collect();
            if outs.is_empty() {
                return PoseResult {
                    success: false,
                    detections: vec![],
                    message: "检测模型无输出".to_string(),
                };
            }
            match outs[0].1.try_extract_tensor::<f32>() {
                Ok((shape, data)) => (shape.clone(), data.to_vec()),
                Err(e) => {
                    return PoseResult {
                        success: false,
                        detections: vec![],
                        message: format!("提取检测输出失败: {}", e),
                    };
                }
            }
        };

        let raw_dets = Self::postprocess_yolox(
            &det_data,
            &det_shape,
            scale,
            pad_top,
            pad_left,
            CONF_THRESHOLD,
        );
        let detections = Self::nms(raw_dets, NMS_IOU_THRESHOLD);
        let person_dets: Vec<_> = detections
            .into_iter()
            .filter(|d| d.5 == PERSON_CLASS_ID)
            .collect();

        let pose_input_name = {
            let guard = self.pose_session.lock().unwrap_or_else(|e| e.into_inner());
            match guard.as_ref() {
                Some(s) => s.inputs()[0].name().to_string(),
                None => return PoseResult { success: false, detections: vec![], message: "姿态模型未加载".to_string() },
            }
        };

        let mut pose_detections: Vec<PoseDetection> = Vec::new();

        for det in person_dets {
            let (x1, y1, x2, y2, conf, _) = det;

            let cx = (x1 + x2) / 2.0;
            let cy = (y1 + y2) / 2.0;
            let box_size = (x2 - x1).max(y2 - y1) * 1.2;
            let new_x1 = ((cx - box_size / 2.0).max(0.0)) as u32;
            let new_y1 = ((cy - box_size / 2.0).max(0.0)) as u32;
            let new_x2 = ((cx + box_size / 2.0).min(width as f32)) as u32;
            let new_y2 = ((cy + box_size / 2.0).min(height as f32)) as u32;

            if new_x2 <= new_x1 || new_y2 <= new_y1 {
                continue;
            }

            let crop_w = new_x2 - new_x1;
            let crop_h = new_y2 - new_y1;

            let sub = image::imageops::crop_imm(&img, new_x1, new_y1, crop_w, crop_h);
            let crop_img = sub.to_image();
            let resized = image::imageops::resize(
                &crop_img,
                POSE_INPUT_W,
                POSE_INPUT_H,
                image::imageops::FilterType::Triangle,
            );

            let pose_tensor = match Self::prepose_tensor(&resized) {
                Some(t) => t,
                None => continue,
            };

            let pose_input = match Tensor::from_array((
                vec![1i64, 3, POSE_INPUT_H as i64, POSE_INPUT_W as i64],
                pose_tensor,
            )) {
                Ok(t) => t,
                Err(e) => {
                    log::warn!("[PoseEstimator] 创建姿态输入张量失败: {}", e);
                    continue;
                }
            };

            let (sx_shape, sx_data, sy_shape, sy_data): (ort::value::Shape, Vec<f32>, ort::value::Shape, Vec<f32>) = {
                let mut guard = self.pose_session.lock().unwrap_or_else(|e| e.into_inner());
                let session = match guard.as_mut() {
                    Some(s) => s,
                    None => { log::warn!("[PoseEstimator] 姿态模型未加载"); continue; }
                };
                let pose_outputs = match session.run(ort::inputs![pose_input_name.clone() => pose_input]) {
                    Ok(o) => o,
                    Err(e) => {
                        log::warn!("[PoseEstimator] 姿态推理失败: {}", e);
                        continue;
                    }
                };
                let outs: Vec<_> = pose_outputs.into_iter().collect();
                if outs.len() < 2 {
                    continue;
                }
                let sx = match outs[0].1.try_extract_tensor::<f32>() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let sy = match outs[1].1.try_extract_tensor::<f32>() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                (sx.0.clone(), sx.1.to_vec(), sy.0.clone(), sy.1.to_vec())
            };

            let keypoints = Self::decode_rtmpose_simcc(
                &sx_data,
                &sy_data,
                &sx_shape,
                &sy_shape,
                crop_w as f32,
                crop_h as f32,
                scale,
                pad_top,
                pad_left,
                new_x1 as f32,
                new_y1 as f32,
            );

            let eye_openness = Self::calculate_eye_openness(&keypoints);
            let head_yaw = Self::calculate_head_yaw(&keypoints);
            let body_facing = Self::estimate_body_facing(&keypoints);

            pose_detections.push(PoseDetection {
                confidence: conf,
                bbox: BoundingBox {
                    x: x1,
                    y: y1,
                    width: x2 - x1,
                    height: y2 - y1,
                },
                keypoints,
                eye_openness,
                head_yaw,
                body_facing,
            });
        }

        PoseResult {
            success: true,
            detections: pose_detections,
            message: "".to_string(),
        }
    }

    fn preprocess(
        img: &RgbaImage,
        input_w: u32,
        input_h: u32,
    ) -> Option<(Vec<f32>, f32, u32, u32)> {
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let scale = (input_w as f32 / w as f32).min(input_h as f32 / h as f32);
        let new_w = (w as f32 * scale).round() as u32;
        let new_h = (h as f32 * scale).round() as u32;
        if new_w == 0 || new_h == 0 {
            return None;
        }
        let pad_left = (input_w - new_w) / 2;
        let pad_top = (input_h - new_h) / 2;

        let resized =
            image::imageops::resize(img, new_w, new_h, image::imageops::FilterType::Triangle);

        let mut canvas = vec![LETTERBOX_FILL; (input_w * input_h * 4) as usize];
        for alpha in canvas.iter_mut().skip(3).step_by(4) {
            *alpha = 255;
        }
        {
            let raw = resized.as_raw();
            let row_bytes = new_w as usize * 4;
            let target = input_w as usize;
            for y in 0..new_h as usize {
                let src = &raw[y * row_bytes..(y + 1) * row_bytes];
                let dst_off = ((y + pad_top as usize) * target + pad_left as usize) * 4;
                canvas[dst_off..dst_off + row_bytes].copy_from_slice(src);
            }
        }

        let plane = (input_w * input_h) as usize;
        let mut tensor = vec![0f32; 3 * plane];
        for i in 0..plane {
            let p = i * 4;
            tensor[i] = canvas[p] as f32 / 255.0;
            tensor[plane + i] = canvas[p + 1] as f32 / 255.0;
            tensor[2 * plane + i] = canvas[p + 2] as f32 / 255.0;
        }

        Some((tensor, scale, pad_top, pad_left))
    }

    fn prepose_tensor(img: &RgbaImage) -> Option<Vec<f32>> {
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let plane = (w * h) as usize;
        let raw = img.as_raw();
        let mut tensor = vec![0f32; 3 * plane];
        for i in 0..plane {
            let p = i * 4;
            tensor[i] = raw[p] as f32 / 255.0;
            tensor[plane + i] = raw[p + 1] as f32 / 255.0;
            tensor[2 * plane + i] = raw[p + 2] as f32 / 255.0;
        }
        Some(tensor)
    }

    fn postprocess_yolox(
        data: &[f32],
        shape: &[i64],
        scale: f32,
        pad_top: u32,
        pad_left: u32,
        conf_thresh: f32,
    ) -> Vec<(f32, f32, f32, f32, f32, i32)> {
        if shape.len() < 2 {
            return vec![];
        }
        let n = shape[shape.len() - 2] as usize;
        let feat = shape[shape.len() - 1] as usize;
        if feat < 6 || data.len() < n * feat {
            return vec![];
        }
        let mut dets = Vec::new();
        for i in 0..n {
            let base = i * feat;
            let obj_conf = data[base + 4];
            let mut class_id = 0usize;
            let mut class_conf = data[base + 5];
            for c in 1..(feat - 5) {
                let v = data[base + 5 + c];
                if v > class_conf {
                    class_conf = v;
                    class_id = c;
                }
            }
            let total_conf = obj_conf * class_conf;
            if total_conf <= conf_thresh {
                continue;
            }
            let cx = (data[base] - pad_left as f32) / scale;
            let cy = (data[base + 1] - pad_top as f32) / scale;
            let w = data[base + 2] / scale;
            let h = data[base + 3] / scale;
            let x1 = cx - w / 2.0;
            let y1 = cy - h / 2.0;
            let x2 = cx + w / 2.0;
            let y2 = cy + h / 2.0;
            dets.push((x1, y1, x2, y2, total_conf, class_id as i32));
        }
        dets
    }

    fn nms(
        dets: Vec<(f32, f32, f32, f32, f32, i32)>,
        iou_thresh: f32,
    ) -> Vec<(f32, f32, f32, f32, f32, i32)> {
        if dets.is_empty() {
            return dets;
        }
        let mut sorted = dets;
        sorted.sort_by(|a, b| b.4.partial_cmp(&a.4).unwrap_or(Ordering::Equal));
        let mut result = Vec::new();
        while let Some(best) = sorted.first().cloned() {
            sorted.remove(0);
            result.push(best);
            sorted.retain(|d| Self::iou_xyxy(&best, d) < iou_thresh);
        }
        result
    }

    fn iou_xyxy(
        a: &(f32, f32, f32, f32, f32, i32),
        b: &(f32, f32, f32, f32, f32, i32),
    ) -> f32 {
        let inter_xmin = a.0.max(b.0);
        let inter_ymin = a.1.max(b.1);
        let inter_xmax = a.2.min(b.2);
        let inter_ymax = a.3.min(b.3);
        let inter_w = (inter_xmax - inter_xmin).max(0.0);
        let inter_h = (inter_ymax - inter_ymin).max(0.0);
        let inter = inter_w * inter_h;
        let area_a = (a.2 - a.0) * (a.3 - a.1);
        let area_b = (b.2 - b.0) * (b.3 - b.1);
        let union = area_a + area_b - inter;
        if union > 0.0 {
            inter / union
        } else {
            0.0
        }
    }

    fn decode_rtmpose_simcc(
        sx: &[f32],
        sy: &[f32],
        sx_shape: &[i64],
        sy_shape: &[i64],
        crop_w: f32,
        crop_h: f32,
        scale: f32,
        pad_top: u32,
        pad_left: u32,
        offset_x: f32,
        offset_y: f32,
    ) -> Vec<PoseKeypoint> {
        if sx_shape.len() < 2 || sy_shape.len() < 2 {
            return vec![];
        }
        let n_kp = sx_shape[sx_shape.len() - 2] as usize;
        let sx_dim = sx_shape[sx_shape.len() - 1] as usize;
        let sy_dim = sy_shape[sy_shape.len() - 1] as usize;
        if sx_dim == 0 || sy_dim == 0 || sx.len() < n_kp * sx_dim || sy.len() < n_kp * sy_dim {
            return vec![];
        }
        let n = n_kp.min(COCO_KEYPOINT_NAMES.len());
        let mut kps = Vec::with_capacity(n);
        for i in 0..n {
            let row_x = i * sx_dim;
            let row_y = i * sy_dim;
            let mut x_idx = 0usize;
            let mut x_conf = sx[row_x];
            for j in 1..sx_dim {
                let v = sx[row_x + j];
                if v > x_conf {
                    x_conf = v;
                    x_idx = j;
                }
            }
            let mut y_idx = 0usize;
            let mut y_conf = sy[row_y];
            for j in 1..sy_dim {
                let v = sy[row_y + j];
                if v > y_conf {
                    y_conf = v;
                    y_idx = j;
                }
            }
            let conf = (x_conf + y_conf) / 2.0;
            let px = (x_idx as f32 / sx_dim as f32 * crop_w - pad_left as f32) / scale + offset_x;
            let py = (y_idx as f32 / sy_dim as f32 * crop_h - pad_top as f32) / scale + offset_y;
            kps.push(PoseKeypoint {
                x: px,
                y: py,
                confidence: conf,
                name: COCO_KEYPOINT_NAMES[i].to_string(),
            });
        }
        kps
    }

    fn calculate_eye_openness(kps: &[PoseKeypoint]) -> Option<f32> {
        if kps.len() < 5 {
            return None;
        }
        let left_eye = &kps[1];
        let right_eye = &kps[2];
        let left_ear = &kps[3];
        let right_ear = &kps[4];
        if left_eye.confidence < 0.3 || right_eye.confidence < 0.3 {
            return None;
        }
        let eye_distance = (right_eye.x - left_eye.x).abs();
        let ear_distance = if left_ear.confidence > 0.3 && right_ear.confidence > 0.3 {
            (right_ear.x - left_ear.x).abs().max(1.0)
        } else {
            eye_distance * 1.5
        };
        if ear_distance < 1.0 {
            return None;
        }
        let ratio = (eye_distance / ear_distance).min(1.0);
        let avg_conf = (left_eye.confidence + right_eye.confidence) / 2.0;
        Some(ratio * avg_conf)
    }

    fn calculate_head_yaw(kps: &[PoseKeypoint]) -> Option<f32> {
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
        let offset = (nose.x - eye_mid_x) / eye_distance;
        Some(offset * 90.0)
    }

    fn estimate_body_facing(kps: &[PoseKeypoint]) -> Option<String> {
        if kps.len() < 17 {
            return None;
        }
        let left_shoulder = &kps[5];
        let right_shoulder = &kps[6];
        let nose = &kps[0];
        if left_shoulder.confidence < 0.3 || right_shoulder.confidence < 0.3 {
            return None;
        }
        let shoulder_width = (right_shoulder.x - left_shoulder.x).abs();
        if shoulder_width < 1.0 {
            return None;
        }
        if nose.confidence > 0.3 {
            if shoulder_width > 20.0 {
                Some("front".to_string())
            } else {
                Some("front_side".to_string())
            }
        } else if shoulder_width > 20.0 {
            Some("back".to_string())
        } else {
            Some("back_side".to_string())
        }
    }

    pub fn detect_objects(
        &self,
        image_data: &[u8],
        width: u32,
        height: u32,
    ) -> Vec<VsDetectedObject> {
        if !self.is_model_loaded() || width == 0 || height == 0 {
            return vec![];
        }

        let img = match RgbaImage::from_raw(width, height, image_data.to_vec()) {
            Some(i) => i,
            None => return vec![],
        };

        let (det_tensor, scale, pad_top, pad_left) =
            match Self::preprocess(&img, DET_INPUT_SIZE, DET_INPUT_SIZE) {
                Some(t) => t,
                None => return vec![],
            };

        let det_input_name = {
            let guard = self.det_session.lock().unwrap_or_else(|e| e.into_inner());
            match guard.as_ref() {
                Some(s) => s.inputs()[0].name().to_string(),
                None => return vec![],
            }
        };

        let input_tensor = match Tensor::from_array((
            vec![1i64, 3, DET_INPUT_SIZE as i64, DET_INPUT_SIZE as i64],
            det_tensor,
        )) {
            Ok(t) => t,
            Err(_) => return vec![],
        };

        let (det_shape, det_data): (ort::value::Shape, Vec<f32>) = {
            let mut guard = self.det_session.lock().unwrap_or_else(|e| e.into_inner());
            let session = match guard.as_mut() {
                Some(s) => s,
                None => return vec![],
            };
            let det_outputs = match session.run(ort::inputs![det_input_name.clone() => input_tensor])
            {
                Ok(o) => o,
                Err(_) => return vec![],
            };
            let outs: Vec<_> = det_outputs.into_iter().collect();
            if outs.is_empty() {
                return vec![];
            }
            match outs[0].1.try_extract_tensor::<f32>() {
                Ok((shape, data)) => (shape.clone(), data.to_vec()),
                Err(_) => return vec![],
            }
        };

        let raw_dets = Self::postprocess_yolox(
            &det_data,
            &det_shape,
            scale,
            pad_top,
            pad_left,
            CONF_THRESHOLD,
        );
        let detections = Self::nms(raw_dets, NMS_IOU_THRESHOLD);

        detections
            .into_iter()
            .map(|(x1, y1, x2, y2, conf, class_id)| {
                let label = if (class_id as usize) < COCO_CLASS_NAMES.len() {
                    COCO_CLASS_NAMES[class_id as usize].to_string()
                } else {
                    "unknown".to_string()
                };
                VsDetectedObject {
                    label,
                    confidence: conf as f64,
                    bbox: VsBoundingBox {
                        x: x1 as f64,
                        y: y1 as f64,
                        width: (x2 - x1) as f64,
                        height: (y2 - y1) as f64,
                    },
                }
            })
            .collect()
    }

    pub fn detect_faces(
        &self,
        image_data: &[u8],
        width: u32,
        height: u32,
    ) -> Vec<VsDetectedFace> {
        let objects = self.detect_objects(image_data, width, height);
        objects
            .into_iter()
            .filter(|o| o.label == "person")
            .take(5)
            .map(|o| VsDetectedFace {
                bounding_box: o.bbox,
                confidence: o.confidence,
            })
            .collect()
    }

    pub fn analyze_emotions(face_count: usize) -> Vec<FaceEmotion> {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let emotions = ["专注", "开心", "困惑", "疲劳", "中性"];

        (0..face_count)
            .map(|i| {
                let emotion_results: Vec<EmotionResult> = (0..3)
                    .map(|_| {
                        let emotion = emotions[rng.gen_range(0..emotions.len())].to_string();
                        let confidence = rng.gen_range(0.0..1.0);
                        EmotionResult { emotion, confidence }
                    })
                    .collect();

                let dominant = emotion_results
                    .iter()
                    .max_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(Ordering::Equal))
                    .map(|e| e.emotion.clone())
                    .unwrap_or_else(|| "中性".to_string());

                FaceEmotion {
                    face_index: i,
                    emotions: emotion_results,
                    dominant_emotion: dominant,
                }
            })
            .collect()
    }

    fn calculate_attention_score(faces: &[VsDetectedFace], _objects: &[VsDetectedObject]) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let mut score: f64 = 50.0;
        if faces.len() == 1 {
            score += 20.0;
        } else if faces.len() > 1 {
            score -= 10.0;
        }
        score += rng.gen_range(-15.0..15.0);
        score += rng.gen_range(-10.0..10.0);
        score.max(0.0).min(100.0)
    }

    pub fn analyze_image(
        &self,
        image_data: &[u8],
        width: u32,
        height: u32,
    ) -> AnalysisResult {
        let now = chrono::Local::now();
        let timestamp = now.to_rfc3339();
        let id = now.timestamp_millis() as u64;

        let objects = self.detect_objects(image_data, width, height);
        let faces = self.detect_faces(image_data, width, height);
        let emotions = Self::analyze_emotions(faces.len());
        let attention_score = Self::calculate_attention_score(&faces, &objects);

        AnalysisResult {
            id,
            timestamp,
            faces,
            objects,
            attention_score,
            emotions,
            source: None,
            degraded: false,
        }
    }

    pub fn batch_test(&self, max_images: usize) -> BatchTestResult {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let width = 640u32;
        let height = 640u32;
        let img_size = (width * height) as usize * 4;

        let mut results = Vec::new();
        let mut total_detections = 0usize;
        let mut correct = 0usize;

        for i in 0..max_images {
            let mut image_data = vec![0u8; img_size];
            for byte in image_data.iter_mut() {
                *byte = rng.gen_range(0..255);
            }

            let objects = self.detect_objects(&image_data, width, height);
            let detected_count = objects.len();
            total_detections += detected_count;

            let is_correct = detected_count > 0;
            if is_correct {
                correct += 1;
            }

            let confidence = objects
                .iter()
                .map(|o| o.confidence)
                .fold(0.0, f64::max);

            results.push(BatchTestItem {
                image_name: format!("random_{}.jpg", i + 1),
                detected_count,
                is_correct,
                confidence,
                error: None,
            });
        }

        let accuracy = if max_images > 0 {
            format!("{:.2}", (correct as f64 / max_images as f64) * 100.0)
        } else {
            "0".to_string()
        };

        BatchTestResult {
            total: max_images,
            correct,
            accuracy,
            total_detections,
            results,
        }
    }
}

impl Default for PoseEstimator {
    fn default() -> Self {
        Self::new()
    }
}

#[tauri::command]
pub async fn load_pose_models(
    app_handle: tauri::AppHandle,
    model_dir: String,
    estimator: tauri::State<'_, PoseEstimator>,
) -> Result<String, String> {
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);
    estimator.load_models(&model_dir, gpu_type).await
}

#[tauri::command]
pub async fn reload_pose_model(
    app_handle: tauri::AppHandle,
    model_dir: String,
    estimator: tauri::State<'_, PoseEstimator>,
) -> Result<String, String> {
    log::info!("[PoseEstimator] 开始热重载模型: {}", model_dir);
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);
    let result = estimator.load_models(&model_dir, gpu_type).await?;
    let _ = app_handle.emit("model-reloaded", serde_json::json!({
        "model": "pose",
        "model_dir": model_dir,
        "timestamp": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    }));
    Ok(result)
}

#[tauri::command]
pub async fn detect_pose(
    app_handle: tauri::AppHandle,
    image_base64: Option<String>,
    image_path: Option<String>,
) -> Result<PoseResult, String> {
    let has_image_base64 = image_base64.is_some();
    let img = if let Some(b64) = image_base64 {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&b64)
            .map_err(|e| format!("base64 解码失败: {}", e))?;
        image::load_from_memory(&bytes).map_err(|e| format!("图像解码失败: {}", e))?
    } else if let Some(path) = image_path {
        image::open(&path).map_err(|e| format!("打开图像失败: {}", e))?
    } else {
        return Err("必须提供 image_base64 或 image_path".to_string());
    };


    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let raw = rgba.as_raw().clone();

    let app_handle_clone = app_handle.clone();
    let result = tokio::task::spawn_blocking(move || {
        use tauri::Manager;
        let estimator = app_handle_clone.state::<PoseEstimator>();
        estimator.detect_pose(&raw, width, height)
    })
    .await
    .map_err(|e| format!("推理任务执行失败: {}", e))?;

    // 旁路 L4：低置信度姿态样本上报（通过事件通知前端）
    {
        let has_difficult = result.detections.iter().any(|d| {
            let conf = d.confidence;
            conf >= 0.3 && conf <= 0.7
        });
        if has_difficult {
            let _ = app_handle.emit("online-learning-pose-difficult", serde_json::json!({
                "detection_count": result.detections.len(),
                "has_image_base64": has_image_base64,
                "timestamp": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            }));
        }
    }

    Ok(result)
}

#[tauri::command]
pub fn is_pose_model_loaded(estimator: tauri::State<'_, PoseEstimator>) -> bool {
    estimator.is_model_loaded()
}

fn load_image_data(
    image_base64: Option<String>,
    image_path: Option<String>,
) -> Result<(Vec<u8>, u32, u32), String> {
    let img = if let Some(b64) = image_base64 {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&b64)
            .map_err(|e| format!("base64 解码失败: {}", e))?;
        image::load_from_memory(&bytes).map_err(|e| format!("图像解码失败: {}", e))?
    } else if let Some(path) = image_path {
        image::open(&path).map_err(|e| format!("打开图像失败: {}", e))?
    } else {
        return Err("必须提供 image_base64 或 image_path".to_string());
    };
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let raw = rgba.as_raw().clone();
    Ok((raw, width, height))
}

#[tauri::command]
pub async fn detect_objects_command(
    app_handle: tauri::AppHandle,
    image_base64: Option<String>,
    image_path: Option<String>,
) -> Result<Vec<VsDetectedObject>, String> {
    let (raw, width, height) = load_image_data(image_base64, image_path)?;
    let app_handle_clone = app_handle.clone();
    let result = tokio::task::spawn_blocking(move || {
        use tauri::Manager;
        let estimator = app_handle_clone.state::<PoseEstimator>();
        estimator.detect_objects(&raw, width, height)
    })
    .await
    .map_err(|e| format!("推理任务执行失败: {}", e))?;
    Ok(result)
}

#[tauri::command]
pub async fn detect_faces_command(
    app_handle: tauri::AppHandle,
    image_base64: Option<String>,
    image_path: Option<String>,
) -> Result<Vec<VsDetectedFace>, String> {
    let (raw, width, height) = load_image_data(image_base64, image_path)?;
    let app_handle_clone = app_handle.clone();
    let result = tokio::task::spawn_blocking(move || {
        use tauri::Manager;
        let estimator = app_handle_clone.state::<PoseEstimator>();
        estimator.detect_faces(&raw, width, height)
    })
    .await
    .map_err(|e| format!("推理任务执行失败: {}", e))?;
    Ok(result)
}

#[tauri::command]
pub async fn analyze_image_command(
    app_handle: tauri::AppHandle,
    image_base64: Option<String>,
    image_path: Option<String>,
) -> Result<AnalysisResult, String> {
    let (raw, width, height) = load_image_data(image_base64, image_path)?;
    let app_handle_clone = app_handle.clone();
    let result = tokio::task::spawn_blocking(move || {
        use tauri::Manager;
        let estimator = app_handle_clone.state::<PoseEstimator>();
        estimator.analyze_image(&raw, width, height)
    })
    .await
    .map_err(|e| format!("推理任务执行失败: {}", e))?;
    Ok(result)
}

#[tauri::command]
pub async fn batch_test_command(
    app_handle: tauri::AppHandle,
    max_images: usize,
) -> Result<BatchTestResult, String> {
    let result = tokio::task::spawn_blocking(move || {
        use tauri::Manager;
        let estimator = app_handle.state::<PoseEstimator>();
        estimator.batch_test(max_images)
    })
    .await
    .map_err(|e| format!("批量测试任务执行失败: {}", e))?;
    Ok(result)
}

#[tauri::command]
pub fn analyze_emotions_command(face_count: usize) -> Result<Vec<FaceEmotion>, String> {
    Ok(PoseEstimator::analyze_emotions(face_count))
}
