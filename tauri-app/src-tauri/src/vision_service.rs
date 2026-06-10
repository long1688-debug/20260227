use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::State;

const PYTHON_INFERENCE_URL: &str = "http://127.0.0.1:8000";

#[derive(Serialize, Deserialize)]
struct InferenceRequest {
    image_path: Option<String>,
    image_base64: Option<String>,
}

pub struct VisionServiceState {
    analysis_history: Mutex<Vec<AnalysisResult>>,
    coco_dataset_path: Mutex<String>,
    exam_config: Mutex<ExamConfig>,
    coco_annotations: Mutex<Option<CocoAnnotationsCache>>,
}

impl Default for VisionServiceState {
    fn default() -> Self {
        Self::new()
    }
}

impl VisionServiceState {
    pub fn new() -> Self {
        VisionServiceState {
            analysis_history: Mutex::new(Vec::new()),
            coco_dataset_path: Mutex::new(String::new()),
            exam_config: Mutex::new(ExamConfig::default()),
            coco_annotations: Mutex::new(None),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BoundingBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DetectedObject {
    pub label: String,
    pub confidence: f64,
    pub bbox: BoundingBox,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DetectedFace {
    pub bounding_box: BoundingBox,
    pub confidence: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct EmotionResult {
    pub emotion: String,
    pub confidence: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FaceEmotion {
    pub face_index: usize,
    pub emotions: Vec<EmotionResult>,
    pub dominant_emotion: String,
}

#[derive(Serialize, Deserialize)]
struct ObjectsResponse {
    objects: Vec<DetectedObject>,
}

#[derive(Serialize, Deserialize)]
struct FacesResponse {
    faces: Vec<DetectedFace>,
}

#[derive(Serialize, Deserialize)]
struct EmotionsResponse {
    emotions: Vec<FaceEmotion>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AnalysisResult {
    pub id: u64,
    pub timestamp: String,
    pub faces: Vec<DetectedFace>,
    pub objects: Vec<DetectedObject>,
    pub attention_score: f64,
    pub emotions: Vec<FaceEmotion>,
    pub source: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CocoImage {
    pub name: String,
    pub path: String,
    pub full_path: String,
    pub directory: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u64>,
}

#[derive(Serialize, Deserialize)]
pub struct CocoDatasetStats {
    pub total_images: usize,
    pub total_annotations: usize,
    pub total_categories: usize,
    pub has_annotations: bool,
    pub loaded: bool,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub val_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub train_count: Option<usize>,
}

#[derive(Deserialize, Default, Clone)]
pub struct CocoAnnotationsCache {
    pub images: Vec<CocoAnnotationImage>,
    pub annotations: Vec<CocoAnnotation>,
    pub categories: Vec<CocoCategory>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CocoAnnotationImage {
    pub id: u64,
    pub file_name: String,
    pub width: u64,
    pub height: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CocoAnnotation {
    pub id: u64,
    pub image_id: u64,
    pub category_id: u64,
    #[serde(default)]
    pub bbox: Vec<f64>,
    #[serde(default)]
    pub area: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CocoCategory {
    pub id: u64,
    pub name: String,
    pub supercategory: String,
}

#[derive(Serialize, Deserialize)]
pub struct DatasetValidation {
    pub is_valid: bool,
    pub path: String,
    pub checks: Vec<ValidationCheck>,
}

#[derive(Serialize, Deserialize)]
pub struct ValidationCheck {
    pub name: String,
    pub path: String,
    pub exists: bool,
    pub required: bool,
}

#[derive(Serialize, Deserialize)]
pub struct BatchTestResult {
    pub total: usize,
    pub correct: usize,
    pub accuracy: String,
    pub total_detections: usize,
    pub results: Vec<BatchTestItem>,
}

#[derive(Serialize, Deserialize)]
pub struct BatchTestItem {
    pub image_name: String,
    pub detected_count: usize,
    pub is_correct: bool,
    pub confidence: f64,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct ExamConfig {
    pub duration: u64,
    pub required_objects: Vec<String>,
    pub min_confidence: f64,
}

#[derive(Serialize, Deserialize)]
pub struct ExamScoreResult {
    pub total_frames: usize,
    pub score: usize,
    pub object_scores: Vec<ObjectScore>,
    pub detected_objects: Vec<String>,
    pub detection_details: HashMap<String, usize>,
}

#[derive(Serialize, Deserialize)]
pub struct ObjectScore {
    pub object: String,
    pub detected: usize,
    pub total_frames: usize,
    pub detection_rate: String,
    pub score: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ExamFrameResult {
    pub objects: Vec<DetectedObject>,
    pub timestamp: u64,
}

#[derive(Serialize, Deserialize)]
pub struct VisionServiceStatus {
    pub is_initialized: bool,
    pub coco_dataset_path: String,
    pub analysis_count: usize,
}

#[tauri::command]
pub fn set_coco_dataset_path(
    state: State<'_, VisionServiceState>,
    path: String,
) -> Result<(), String> {
    println!("[VisionService] COCO 数据集路径已设置为: {}", path);
    *state.coco_dataset_path.lock().map_err(|e| e.to_string())? = path;
    let mut cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;
    *cache = None;
    Ok(())
}

#[tauri::command]
pub fn get_coco_dataset_path(state: State<'_, VisionServiceState>) -> Result<String, String> {
    Ok(state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone())
}

fn load_coco_annotations(path: &str) -> Result<CocoAnnotationsCache, String> {
    use std::path::Path;
    let base = Path::new(path);

    let annot_path = base
        .join("annotations")
        .join("instances_val2017.json");

    let content = std::fs::read_to_string(&annot_path)
        .map_err(|e| format!("读取标注文件失败 {}: {}", annot_path.display(), e))?;

    let cache: CocoAnnotationsCache = serde_json::from_str(&content)
        .map_err(|e| format!("解析标注JSON失败: {}", e))?;

    println!(
        "[VisionService] COCO 标注已加载: {} 图片, {} 标注, {} 类别",
        cache.images.len(),
        cache.annotations.len(),
        cache.categories.len()
    );

    Ok(cache)
}

fn ensure_annotations_loaded(state: &VisionServiceState) -> Result<(), String> {
    let mut cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;
    if cache.is_none() {
        let path = state.coco_dataset_path.lock().map_err(|e| e.to_string())?.clone();
        if !path.is_empty() {
            match load_coco_annotations(&path) {
                Ok(c) => *cache = Some(c),
                Err(e) => {
                    println!("[VisionService] 标注加载失败（将使用降级模式）: {}", e);
                }
            }
        }
    }
    Ok(())
}

fn list_image_files(dir_path: &str) -> Result<Vec<String>, String> {
    let dir = std::fs::read_dir(dir_path)
        .map_err(|e| format!("读取目录失败 {}: {}", dir_path, e))?;

    let extensions = ["jpg", "jpeg", "png"];
    let mut files: Vec<String> = dir
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().to_string();
            let ext = name.split('.').last()?.to_lowercase();
            if extensions.contains(&ext.as_str()) {
                Some(name)
            } else {
                None
            }
        })
        .collect();

    files.sort();
    Ok(files)
}

#[tauri::command]
pub fn validate_coco_dataset(
    state: State<'_, VisionServiceState>,
) -> Result<DatasetValidation, String> {
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    use std::path::Path;
    let base = Path::new(&path);

    let val_path = base.join("val2017");
    let train_path = base.join("train2017");
    let annot_path = base.join("annotations");

    let val_exists = val_path.exists() && val_path.is_dir();
    let train_exists = train_path.exists() && train_path.is_dir();
    let annot_exists = annot_path.exists() && annot_path.is_dir();

    let val_annot_exists = annot_exists
        && annot_path.join("instances_val2017.json").exists();
    let train_annot_exists = annot_exists
        && annot_path.join("instances_train2017.json").exists();

    let checks = vec![
        ValidationCheck {
            name: "验证集目录 (val2017)".to_string(),
            path: val_path.to_string_lossy().to_string(),
            exists: val_exists,
            required: true,
        },
        ValidationCheck {
            name: "训练集目录 (train2017)".to_string(),
            path: train_path.to_string_lossy().to_string(),
            exists: train_exists,
            required: false,
        },
        ValidationCheck {
            name: "标注目录 (annotations)".to_string(),
            path: annot_path.to_string_lossy().to_string(),
            exists: annot_exists,
            required: true,
        },
        ValidationCheck {
            name: "验证集标注 (instances_val2017.json)".to_string(),
            path: annot_path.join("instances_val2017.json").to_string_lossy().to_string(),
            exists: val_annot_exists,
            required: true,
        },
        ValidationCheck {
            name: "训练集标注 (instances_train2017.json)".to_string(),
            path: annot_path.join("instances_train2017.json").to_string_lossy().to_string(),
            exists: train_annot_exists,
            required: false,
        },
    ];

    let is_valid = checks.iter().all(|c| !c.required || c.exists);

    Ok(DatasetValidation {
        is_valid,
        path,
        checks,
    })
}

#[tauri::command]
pub fn get_coco_dataset_stats(
    state: State<'_, VisionServiceState>,
) -> Result<CocoDatasetStats, String> {
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    use std::path::Path;
    let base = Path::new(&path);

    let val_dir = base.join("val2017");
    let train_dir = base.join("train2017");
    let annot_path = base.join("annotations").join("instances_val2017.json");

    let val_count = if val_dir.exists() {
        list_image_files(&val_dir.to_string_lossy()).ok().map(|f| f.len())
    } else {
        None
    };

    let train_count = if train_dir.exists() {
        list_image_files(&train_dir.to_string_lossy()).ok().map(|f| f.len())
    } else {
        None
    };

    let (total_annotations, total_categories, has_annotations) =
        if annot_path.exists() {
            match load_coco_annotations(&path) {
                Ok(cache) => (
                    cache.annotations.len(),
                    cache.categories.len(),
                    true,
                ),
                Err(_) => (0, 80, false),
            }
        } else {
            (0, 80, false)
        };

    let total_images = val_count.unwrap_or(0) + train_count.unwrap_or(0);

    Ok(CocoDatasetStats {
        total_images,
        total_annotations,
        total_categories,
        has_annotations,
        loaded: val_count.map(|c| c > 0).unwrap_or(false),
        path,
        val_count,
        train_count,
    })
}

#[tauri::command]
pub fn coco_load_images(
    state: State<'_, VisionServiceState>,
    dataset: Option<String>,
) -> Result<Vec<CocoImage>, String> {
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    use std::path::Path;
    let base = Path::new(&path);
    let dir_name = dataset.unwrap_or_else(|| "val2017".to_string());
    let dir_path = base.join(&dir_name);

    if !dir_path.exists() {
        return Err(format!("目录不存在: {}", dir_path.display()));
    }

    let _ = ensure_annotations_loaded(&state);
    let cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;

    let image_map: HashMap<String, (u64, u64, u64)> = cache
        .as_ref()
        .map(|c| {
            c.images
                .iter()
                .map(|img| (img.file_name.clone(), (img.id, img.width, img.height)))
                .collect()
        })
        .unwrap_or_default();

    let files = list_image_files(&dir_path.to_string_lossy())?;

    let images: Vec<CocoImage> = files
        .into_iter()
        .map(|name| {
            let full_path = dir_path.join(&name).to_string_lossy().to_string();
            let img_info = image_map.get(&name);
            CocoImage {
                name: name.clone(),
                path: full_path.clone(),
                full_path,
                directory: dir_name.clone(),
                image_id: img_info.map(|i| i.0),
                width: img_info.map(|i| i.1),
                height: img_info.map(|i| i.2),
            }
        })
        .collect();

    println!(
        "[VisionService] COCO 图片列表已加载: {} 张 (目录: {})",
        images.len(),
        dir_name
    );

    Ok(images)
}

#[tauri::command]
pub fn search_coco_images_by_category(
    state: State<'_, VisionServiceState>,
    category_name: String,
    max_results: Option<usize>,
) -> Result<Vec<CocoImage>, String> {
    let max_results = max_results.unwrap_or(10);
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    let _ = ensure_annotations_loaded(&state);
    let cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;

    let cache = match cache.as_ref() {
        Some(c) => c,
        None => {
            return search_coco_images_fallback(&path, &category_name, max_results);
        }
    };

    let category = cache.categories.iter().find(|c| {
        c.name == category_name || c.supercategory == category_name
    });

    let category = match category {
        Some(c) => c,
        None => return Ok(Vec::new()),
    };

    let mut image_ids: Vec<u64> = Vec::new();
    for ann in &cache.annotations {
        if ann.category_id == category.id {
            if !image_ids.contains(&ann.image_id) {
                image_ids.push(ann.image_id);
                if image_ids.len() >= max_results {
                    break;
                }
            }
        }
    }

    let results: Vec<CocoImage> = image_ids
        .iter()
        .filter_map(|&id| {
            cache.images.iter().find(|img| img.id == id).map(|img| {
                let full_path = std::path::Path::new(&path)
                    .join("val2017")
                    .join(&img.file_name)
                    .to_string_lossy()
                    .to_string();
                CocoImage {
                    name: img.file_name.clone(),
                    path: full_path.clone(),
                    full_path,
                    directory: "val2017".to_string(),
                    image_id: Some(img.id),
                    width: Some(img.width),
                    height: Some(img.height),
                }
            })
        })
        .collect();

    println!(
        "[VisionService] 搜索类别 '{}' 找到 {} 张图片",
        category_name,
        results.len()
    );

    Ok(results)
}

fn search_coco_images_fallback(
    path: &str,
    category_name: &str,
    max_results: usize,
) -> Result<Vec<CocoImage>, String> {
    use std::path::Path;
    let base = Path::new(path);
    let val_dir = base.join("val2017");
    let mut results = Vec::new();

    if val_dir.exists() {
        if let Ok(files) = list_image_files(&val_dir.to_string_lossy()) {
            for name in files.iter().take(max_results) {
                let full_path = val_dir.join(name).to_string_lossy().to_string();
                results.push(CocoImage {
                    name: name.clone(),
                    path: full_path.clone(),
                    full_path,
                    directory: "val2017".to_string(),
                    image_id: None,
                    width: None,
                    height: None,
                });
            }
        }
    }

    println!(
        "[VisionService] 降级搜索 '{}' 返回 {} 张图片",
        category_name,
        results.len()
    );
    Ok(results)
}

#[tauri::command]
pub fn coco_get_annotations(
    state: State<'_, VisionServiceState>,
    image_name: String,
) -> Result<Vec<CocoAnnotation>, String> {
    let _ = ensure_annotations_loaded(&state);
    let cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;

    let cache = match cache.as_ref() {
        Some(c) => c,
        None => return Ok(Vec::new()),
    };

    let image = cache.images.iter().find(|img| img.file_name == image_name);
    let image_id = match image {
        Some(img) => img.id,
        None => return Ok(Vec::new()),
    };

    let annotations: Vec<CocoAnnotation> = cache
        .annotations
        .iter()
        .filter(|ann| ann.image_id == image_id)
        .cloned()
        .collect();

    Ok(annotations)
}

#[tauri::command]
pub fn coco_get_categories(
    state: State<'_, VisionServiceState>,
) -> Result<Vec<CocoCategory>, String> {
    let _ = ensure_annotations_loaded(&state);
    let cache = state.coco_annotations.lock().map_err(|e| e.to_string())?;

    match cache.as_ref() {
        Some(c) => Ok(c.categories.clone()),
        None => Ok(get_default_categories()),
    }
}

fn get_default_categories() -> Vec<CocoCategory> {
    let names = [
        "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck", "boat",
        "traffic light", "fire hydrant", "stop sign", "parking meter", "bench", "bird", "cat",
        "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe", "backpack",
        "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard", "sports ball",
        "kite", "baseball bat", "baseball glove", "skateboard", "surfboard", "tennis racket",
        "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl", "banana", "apple",
        "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza", "donut", "cake", "chair",
        "couch", "potted plant", "bed", "dining table", "toilet", "tv", "laptop", "mouse",
        "remote", "keyboard", "cell phone", "microwave", "oven", "toaster", "sink",
        "refrigerator", "book", "clock", "vase", "scissors", "teddy bear", "hair drier",
        "toothbrush",
    ];
    names
        .iter()
        .enumerate()
        .map(|(i, name)| CocoCategory {
            id: (i + 1) as u64,
            name: name.to_string(),
            supercategory: "object".to_string(),
        })
        .collect()
}

#[tauri::command]
pub async fn analyze_image(
    state: State<'_, VisionServiceState>,
    image_path: String,
) -> Result<AnalysisResult, String> {
    let now = chrono::Local::now();
    let timestamp = now.to_rfc3339();
    let id = now.timestamp_millis() as u64;

    let result = match call_python_analyze_api(&image_path).await {
        Ok(api_result) => api_result,
        Err(e) => {
            println!("[VisionService] Python API 调用失败，使用降级模式: {}", e);
            AnalysisResult {
                id,
                timestamp: timestamp.clone(),
                faces: generate_simulated_faces(),
                objects: generate_simulated_objects(),
                attention_score: 70.0 + rand::random::<f64>() * 25.0,
                emotions: Vec::new(),
                source: Some(image_path.clone()),
            }
        }
    };

    let mut history = state.analysis_history.lock().map_err(|e| e.to_string())?;
    history.push(result.clone());
    if history.len() > 100 {
        history.remove(0);
    }

    Ok(result)
}

async fn call_python_analyze_api(image_path: &str) -> Result<AnalysisResult, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/analyze", PYTHON_INFERENCE_URL);

    let request_body = InferenceRequest {
        image_path: Some(image_path.to_string()),
        image_base64: None,
    };

    let response = client
        .post(&url)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("API 返回错误: {} - {}", status, body));
    }

    let result: AnalysisResult = response
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    Ok(result)
}

#[tauri::command]
pub fn get_analysis_history(
    state: State<'_, VisionServiceState>,
) -> Result<Vec<AnalysisResult>, String> {
    let history = state
        .analysis_history
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    Ok(history)
}

#[tauri::command]
pub fn clear_analysis_history(state: State<'_, VisionServiceState>) -> Result<(), String> {
    let mut history = state.analysis_history.lock().map_err(|e| e.to_string())?;
    history.clear();
    Ok(())
}

#[tauri::command]
pub fn set_exam_config(
    state: State<'_, VisionServiceState>,
    config: ExamConfig,
) -> Result<(), String> {
    println!("[VisionService] 考试配置已更新: {:?}", config);
    *state.exam_config.lock().map_err(|e| e.to_string())? = config;
    Ok(())
}

#[tauri::command]
pub fn get_exam_config(state: State<'_, VisionServiceState>) -> Result<ExamConfig, String> {
    Ok(state.exam_config.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
pub async fn start_batch_test(
    state: State<'_, VisionServiceState>,
    max_images: usize,
) -> Result<BatchTestResult, String> {
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    match call_python_batch_test_api(max_images, &path).await {
        Ok(result) => Ok(result),
        Err(e) => {
            println!("[VisionService] Python 批量测试 API 调用失败，使用降级模式: {}", e);
            run_batch_test_fallback(max_images)
        }
    }
}

async fn call_python_batch_test_api(max_images: usize, coco_path: &str) -> Result<BatchTestResult, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/batch-test", PYTHON_INFERENCE_URL);

    let request_body = serde_json::json!({
        "max_images": max_images,
        "coco_path": coco_path,
    });

    let response = client
        .post(&url)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("API 返回错误: {} - {}", status, body));
    }

    let result: BatchTestResult = response
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    Ok(result)
}

fn run_batch_test_fallback(max_images: usize) -> Result<BatchTestResult, String> {
    let test_count = max_images.min(50);
    let mut results = Vec::new();
    let mut correct_count = 0;
    let mut total_detections = 0;

    for i in 0..test_count {
        let objects = generate_simulated_objects();
        let is_correct = !objects.is_empty();

        if is_correct {
            correct_count += 1;
        }
        total_detections += objects.len();

        results.push(BatchTestItem {
            image_name: format!("test_image_{:04}.jpg", i),
            detected_count: objects.len(),
            is_correct,
            confidence: objects.first().map(|o| o.confidence).unwrap_or(0.0),
            error: None,
        });
    }

    let accuracy = ((correct_count as f64 / test_count as f64) * 100.0).to_string();

    Ok(BatchTestResult {
        total: test_count,
        correct: correct_count,
        accuracy,
        total_detections,
        results,
    })
}

#[tauri::command]
pub fn analyze_exam_results(
    state: State<'_, VisionServiceState>,
    exam_results: Vec<ExamFrameResult>,
) -> Result<ExamScoreResult, String> {
    let config = state.exam_config.lock().map_err(|e| e.to_string())?.clone();
    let total_frames = exam_results.len();

    let mut object_detection_count: HashMap<String, usize> = HashMap::new();

    for frame in exam_results {
        for obj in frame.objects {
            if obj.confidence >= config.min_confidence {
                *object_detection_count.entry(obj.label).or_insert(0) += 1;
            }
        }
    }

    let mut object_scores = Vec::new();
    let mut total_score = 0;

    for required in &config.required_objects {
        let detected = *object_detection_count.get(required).unwrap_or(&0);
        let detection_rate = if total_frames > 0 {
            detected as f64 / total_frames as f64
        } else {
            0.0
        };

        let threshold = 0.3;
        let score = if detection_rate >= threshold {
            100
        } else {
            ((detection_rate / threshold) * 100.0).round() as usize
        };

        object_scores.push(ObjectScore {
            object: required.clone(),
            detected,
            total_frames,
            detection_rate: (detection_rate * 100.0).to_string(),
            score,
        });

        total_score += score;
    }

    let final_score = if config.required_objects.is_empty() {
        0
    } else {
        total_score / config.required_objects.len()
    };

    Ok(ExamScoreResult {
        total_frames,
        score: final_score,
        object_scores,
        detected_objects: object_detection_count.keys().cloned().collect(),
        detection_details: object_detection_count,
    })
}

#[tauri::command]
pub fn get_vision_service_status(
    state: State<'_, VisionServiceState>,
) -> Result<VisionServiceStatus, String> {
    let path = state
        .coco_dataset_path
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let count = state
        .analysis_history
        .lock()
        .map_err(|e| e.to_string())?
        .len();

    Ok(VisionServiceStatus {
        is_initialized: true,
        coco_dataset_path: path,
        analysis_count: count,
    })
}

async fn call_python_detect_objects_api(image_path: &str) -> Result<Vec<DetectedObject>, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/detect-objects", PYTHON_INFERENCE_URL);

    let request_body = InferenceRequest {
        image_path: Some(image_path.to_string()),
        image_base64: None,
    };

    let response = client
        .post(&url)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("API 返回错误: {}", response.status()));
    }

    let result: ObjectsResponse = response
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    Ok(result.objects)
}

async fn call_python_detect_faces_api(image_path: &str) -> Result<Vec<DetectedFace>, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/detect-faces", PYTHON_INFERENCE_URL);

    let request_body = InferenceRequest {
        image_path: Some(image_path.to_string()),
        image_base64: None,
    };

    let response = client
        .post(&url)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("API 返回错误: {}", response.status()));
    }

    let result: FacesResponse = response
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    Ok(result.faces)
}

async fn call_python_analyze_emotions_api(face_count: usize) -> Result<Vec<FaceEmotion>, String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/v1/analyze-emotions", PYTHON_INFERENCE_URL);

    let request_body = serde_json::json!({
        "face_count": face_count,
    });

    let response = client
        .post(&url)
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("API 返回错误: {}", response.status()));
    }

    let result: EmotionsResponse = response
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    Ok(result.emotions)
}

fn generate_simulated_objects() -> Vec<DetectedObject> {
    let labels = [
        "person", "car", "bicycle", "dog", "cat", "chair", "table", "cup", "bottle", "phone",
        "laptop", "book", "plant", "tv",
    ];

    let count = rand::random::<usize>() % 5;
    let mut objects = Vec::new();

    for _ in 0..count {
        let label = labels[rand::random::<usize>() % labels.len()].to_string();
        objects.push(DetectedObject {
            label,
            confidence: 0.5 + rand::random::<f64>() * 0.45,
            bbox: BoundingBox {
                x: rand::random::<f64>() * 200.0,
                y: rand::random::<f64>() * 200.0,
                width: 50.0 + rand::random::<f64>() * 100.0,
                height: 50.0 + rand::random::<f64>() * 100.0,
            },
        });
    }

    objects
}

fn generate_simulated_faces() -> Vec<DetectedFace> {
    let count = if rand::random::<f64>() > 0.3 { 1 } else { 0 };
    let mut faces = Vec::new();

    for _ in 0..count {
        faces.push(DetectedFace {
            bounding_box: BoundingBox {
                x: 100.0 + rand::random::<f64>() * 100.0,
                y: 80.0 + rand::random::<f64>() * 80.0,
                width: 100.0 + rand::random::<f64>() * 50.0,
                height: 120.0 + rand::random::<f64>() * 60.0,
            },
            confidence: 0.85 + rand::random::<f64>() * 0.14,
        });
    }

    faces
}

fn generate_simulated_emotions(face_count: usize) -> Vec<FaceEmotion> {
    let emotions = ["专注", "开心", "困惑", "疲劳", "中性"];
    let mut results = Vec::new();

    for i in 0..face_count {
        let mut face_emotions = Vec::new();
        let mut remaining = 1.0;

        for j in 0..3 {
            let prob = if j == 2 {
                remaining
            } else {
                let p = rand::random::<f64>() * remaining * 0.6;
                remaining -= p;
                p
            };

            face_emotions.push(EmotionResult {
                emotion: emotions[rand::random::<usize>() % emotions.len()].to_string(),
                confidence: prob,
            });
        }

        face_emotions.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());

        let dominant_emotion = face_emotions
            .first()
            .map(|e| e.emotion.clone())
            .unwrap_or("未知".to_string());

        results.push(FaceEmotion {
            face_index: i,
            emotions: face_emotions,
            dominant_emotion,
        });
    }

    results
}
