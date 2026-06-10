use crate::ptz::PtzDeviceManager;
use image::{GenericImageView, RgbaImage};
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Detection {
    pub label: String,
    pub confidence: f32,
    pub xmin: f32,
    pub ymin: f32,
    pub xmax: f32,
    pub ymax: f32,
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
}

#[derive(Debug, Clone)]
pub struct TrackingStatus {
    pub is_tracking: bool,
    pub target_label: String,
    pub target_confidence: f32,
    pub frame_count: usize,
    pub detection_count: usize,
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
            track_interval: Duration::from_millis(100),
            frame_count: Mutex::new(0),
            detection_count: Mutex::new(0),
            current_target: Mutex::new(None),
        }
    }

    pub fn set_ptz_manager(&self, manager: Arc<PtzDeviceManager>) {
        *self.ptz_manager.lock().unwrap() = Some(manager);
    }

    pub async fn load_model(&self, model_path: &str) -> Result<String, String> {
        log::info!("[AiTracker] 加载模型: {}", model_path);

        #[cfg(target_os = "windows")]
        {
            ort::init().commit();
        }
        #[cfg(not(target_os = "windows"))]
        {
            ort::init().commit();
        }

        let model_path_clone = model_path.to_string();
        let session = tokio::task::spawn_blocking(move || {
            let mut builder = Session::builder()
                .map_err(|e| format!("创建Session失败: {}", e))?;

            builder = builder
                .with_optimization_level(GraphOptimizationLevel::Level1)
                .map_err(|e| format!("设置优化级别失败: {}", e))?;

            let session = builder
                .commit_from_file(&model_path_clone)
                .map_err(|e| format!("加载模型失败: {}", e))?;

            Ok::<Session, String>(session)
        })
        .await
        .map_err(|e| format!("任务执行失败: {}", e))?;

        let session = session?;

        *self.session.lock().unwrap() = Some(session);
        *self.model_path.lock().unwrap() = Some(model_path.to_string());

        log::info!("[AiTracker] 模型加载成功");
        Ok("模型加载成功".to_string())
    }

    pub fn is_model_loaded(&self) -> bool {
        self.session.lock().unwrap().is_some()
    }

    pub fn set_target_device(&self, device_id: &str) {
        *self.target_device_id.lock().unwrap() = device_id.to_string();
    }

    pub fn set_target_type(&self, target_type: &str) {
        *self.target_type.lock().unwrap() = target_type.to_string();
    }

    pub fn set_tracking_enabled(&self, enabled: bool) {
        *self.tracking_enabled.lock().unwrap() = enabled;
        if !enabled {
            *self.current_target.lock().unwrap() = None;
        }
    }

    pub fn get_status(&self) -> TrackingStatus {
        TrackingStatus {
            is_tracking: *self.tracking_enabled.lock().unwrap(),
            target_label: self.current_target.lock().unwrap().as_ref().map_or("".to_string(), |d| d.label.clone()),
            target_confidence: self.current_target.lock().unwrap().as_ref().map_or(0.0, |d| d.confidence),
            frame_count: *self.frame_count.lock().unwrap(),
            detection_count: *self.detection_count.lock().unwrap(),
        }
    }

    pub fn process_frame(&self, frame_data: &[u8], width: u32, height: u32) -> Option<Detection> {
        let mut session_guard = self.session.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return None,
        };

        if !*self.tracking_enabled.lock().unwrap() {
            return None;
        }

        *self.frame_count.lock().unwrap() += 1;

        let target_type = self.target_type.lock().unwrap().clone();

        if let Some(img) = RgbaImage::from_raw(width, height, frame_data.to_vec()) {
            self.run_inference(session, &img, width, height, &target_type)
        } else {
            log::error!("[AiTracker] 创建图像失败");
            None
        }
    }

    pub fn process_jpeg_frame(&self, jpeg_data: &[u8]) -> Option<Detection> {
        let mut session_guard = self.session.lock().unwrap();
        let session = match session_guard.as_mut() {
            Some(s) => s,
            None => return None,
        };

        if !*self.tracking_enabled.lock().unwrap() {
            return None;
        }

        *self.frame_count.lock().unwrap() += 1;

        let target_type = self.target_type.lock().unwrap().clone();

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
        let resized = image::imageops::resize(img, 640, 640, image::imageops::FilterType::Nearest);

        let mut input_data = Vec::with_capacity(1 * 3 * 640 * 640);
        for y in 0..640 {
            for x in 0..640 {
                let pixel = resized.get_pixel(x, y);
                input_data.push(pixel[2] as f32 / 255.0);
                input_data.push(pixel[1] as f32 / 255.0);
                input_data.push(pixel[0] as f32 / 255.0);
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

        let (_, output) = outputs["output0"].try_extract_tensor::<f32>().map_err(|e| {
            log::error!("[AiTracker] 获取输出张量失败: {}", e);
            e
        }).ok()?;

        let detections = self.parse_yolov8_output(output, width, height, target_type);

        if let Some(detection) = detections.into_iter().max_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(std::cmp::Ordering::Equal)) {
            *self.detection_count.lock().unwrap() += 1;
            *self.current_target.lock().unwrap() = Some(detection.clone());
            return Some(detection);
        }

        None
    }

    fn parse_yolov8_output(&self, output: &[f32], original_width: u32, original_height: u32, target_type: &str) -> Vec<Detection> {
        let mut detections = Vec::new();
        let num_classes = 80;
        let stride = 5 + num_classes;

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
            let confidence = output[offset + 4];

            if confidence < 0.5 {
                continue;
            }

            let class_start = offset + 5;
            let class_end = class_start + num_classes;

            if class_end > output.len() {
                continue;
            }

            let class_probs = &output[class_start..class_end];
            let (class_idx, &class_prob) = class_probs
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();

            let class_name = self.get_class_name(class_idx);

            if !target_type.is_empty() && !class_name.to_lowercase().contains(&target_type.to_lowercase()) {
                continue;
            }

            let xmin = ((x_center - w / 2.0) / 640.0 * original_width as f32).max(0.0);
            let ymin = ((y_center - h / 2.0) / 640.0 * original_height as f32).max(0.0);
            let xmax = ((x_center + w / 2.0) / 640.0 * original_width as f32).min(original_width as f32);
            let ymax = ((y_center + h / 2.0) / 640.0 * original_height as f32).min(original_height as f32);

            detections.push(Detection {
                label: class_name,
                confidence: confidence * class_prob,
                xmin,
                ymin,
                xmax,
                ymax,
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

    pub async fn track_target(&self, detection: &Detection, frame_width: u32, frame_height: u32) {
        let now = Instant::now();
        let last_time = *self.last_track_time.lock().unwrap();

        if now.duration_since(last_time) < self.track_interval {
            return;
        }

        *self.last_track_time.lock().unwrap() = now;

        let device_id = self.target_device_id.lock().unwrap().clone();
        if device_id.is_empty() {
            return;
        }

        let ptz_manager = match self.ptz_manager.lock().unwrap().as_ref() {
            Some(m) => m.clone(),
            None => return,
        };

        let center_x = detection.center_x() / frame_width as f32;
        let center_y = detection.center_y() / frame_height as f32;

        let pan = center_x * 2.0 - 1.0;
        let tilt = 1.0 - center_y * 2.0;

        let center_offset_x = (center_x - 0.5).abs();
        let center_offset_y = (center_y - 0.5).abs();

        let max_offset = center_offset_x.max(center_offset_y);

        if max_offset < 0.05 {
            return;
        }

        let base_speed = 0.3;
        let max_speed = 0.8;
        let speed = base_speed + (max_offset * 2.0) * (max_speed - base_speed);
        let speed = speed.clamp(base_speed, max_speed);

        log::info!(
            "[AiTracker] 跟踪目标: pan={:.3}, tilt={:.3}, speed={:.3}, offset_x={:.3}, offset_y={:.3}",
            pan, tilt, speed, center_offset_x, center_offset_y
        );

        let _ = ptz_manager.continuous_move(&device_id, pan as f64, tilt as f64, 0.0).await;
    }

    pub async fn process_and_track(&self, frame_data: &[u8], width: u32, height: u32) {
        if let Some(detection) = self.process_frame(frame_data, width, height) {
            self.track_target(&detection, width, height).await;
        }
    }
}

unsafe impl Send for AiTracker {}
unsafe impl Sync for AiTracker {}
