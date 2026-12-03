// Whisper 语音识别模块
// 使用 whisper-rs (Rust 绑定 whisper.cpp) 进行语音识别
// 支持条件编译：whisper-feature 启用时使用真实 Whisper，否则使用存根

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;
use tokio::sync::Mutex;

// ==================== 数据结构 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperConfig {
    #[serde(default = "default_model_type")]
    pub model_type: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub translate: bool,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default)]
    pub model_path: Option<String>,
}

fn default_model_type() -> String {
    "small".to_string()
}
fn default_language() -> String {
    "zh".to_string()
}
fn default_sample_rate() -> u32 {
    16000
}

impl Default for WhisperConfig {
    fn default() -> Self {
        Self {
            model_type: "small".to_string(),
            language: "zh".to_string(),
            translate: false,
            sample_rate: 16000,
            model_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResultSegment {
    pub text: String,
    pub start: f32,
    pub end: f32,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResult {
    pub segments: Vec<WhisperResultSegment>,
    pub full_text: String,
    pub processing_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub progress: u32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_kbps: f64,
    pub eta_seconds: u32,
    pub status: String,
    pub error: Option<String>,
}

// ==================== Whisper 识别器 ====================

#[cfg(feature = "whisper-feature")]
mod real_whisper {
    use super::*;
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    pub struct RealWhisperRecognizer {
        ctx: WhisperContext,
        config: WhisperConfig,
    }

    // 繁体转简体（覆盖常见字）并清理括号标记
    fn traditional_to_simplified(input: &str) -> String {
        const TRAD: &str = "龍裡請這個為說對從還麼問樣經過錄製開關點擊鍵盤網絡設備訊號碼區塊歷紀動態應預義務環驗於間節麥聲識別語機體軟腦電統檔資視頻轉換簡結錯誤載連線斷閉狀運敗須繼續執處產異實際參數傳遞時週導構頭尾協議規則違權絕無解析符合類型限約條件要求操作支援現暫試擾耐將後消確認刪復匯複貼剪尋篩排序庫單欄位標籤頁面視窗對話框提示警告詢問詳細更多定偏置進階關說明使用方法功能介紹更新記錄版本開發者授權隱私利政策服務款聯絡我意見反饋題報幫助常指南快門階所系統外觀主切語言區日期格式貨幣單位音量亮度比度大小行距畫效濾鏡效背景樂影直推拉率度幀取元組色空域階透明模銳噪降增益縮裁旋翻放齊分佈層筆刷高邊界圓角陰影光暈漸變長遲重複方向速度位移略覽螢幕擷出品質壓比精平滑抗鋸齒差澤暗亮曝焦深野光白衡快門測閃燈紅眼除臉部偵測笑場物體作勢緒姿為交車牌文條碼維據收發票份證護照名印章浮水印防偽版嵌寫可靜態圖片件D全星銀河宙洋脈泊流城市築道橋樑隧機場港口站園廣館書博覽會中心超便餐咖酒民宿旅度假題遊樂水上動植溫農牧漁風太陽能板力廠核火地熱潮汐波浪生質潮波";
        const SIMP: &str = "龙里请这个为说对从还么问样经过录制开关点击键盘网络设备讯号码区块历纪动态应预义务环验于间节麦声识别语机体软脑电统档资视频转换简结错误载连线断闭状运败须继续执行处理产生异实际参数传递时周导构头尾协议规则违权绝无解析符合类型限约条件要求操作支援现暂试扰耐将后消确认删复汇复贴剪寻筛排序库单栏位标签页面视窗对话框框提示警告错误询问详细更多设定偏置进阶关于说明使用方法功能介绍更新记录版本开发者授权隐私利政策服务款联系我意见反馈题报告帮助常指南快门阶所有系统外观主题切换语言区日期格式货币单位音量亮度对比度大小行距动画效果滤镜效果背景音乐录音影视直播推流拉流率度帧率取样元组色彩空间色域色阶透明模糊锐利噪点降噪增益压缩裁剪旋转翻转放齐分布图层笔刷行高边界圆角阴影光晕渐变动画时长延迟重复方向速度位移缩略预览萤幕截出品质压比精度平滑抗锯齿色差泽暗亮曝光焦距景深视野感光白平衡快门测光闪光灯红眼消除脸部侦测笑脸场景物体动作手势情绪姿态行为交通车牌文字条码维数据收发票份证护照签名印章水印防伪版权嵌入写可见静态图片文件D全景星空银河宇宙海洋山脉湖泊河流城市建筑道路桥梁隧道机场港口车站公园广场馆图书博物馆展览会议中心超市便利店餐厅咖啡厅酒吧夜店民宿度假主题游乐园水上动植物园温室农场牧场渔港码头灯塔风车太阳能板力厂核火地热潮汐波浪生物质潮波";

        let map: std::collections::HashMap<char, char> = TRAD.chars().zip(SIMP.chars()).collect();
        let result: String = input.chars().map(|c| *map.get(&c).unwrap_or(&c)).collect();
        result
            .trim_matches(|c: char| c == '(' || c == ')' || c == '[' || c == ']' || c == '{' || c == '}')
            .trim()
            .to_string()
    }

    // Whisper 幻觉过滤
    // Whisper 在静音/噪声上常产生固定幻觉文本，此处过滤常见模式
    fn filter_hallucination(text: &str) -> String {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return String::new();
        }

        // 常见幻觉短语（Whisper 在噪声上的典型输出）
        const HALLUCINATIONS: &[&str] = &[
            "谢谢", "感谢", "感谢观看", "谢谢大家", "谢谢观看",
            "请订阅", "请关注", "请点赞", "请喜欢",
            "字幕由", "字幕", "由",
            "嗯", "啊", "哦", "呃", "唉",
            "请", "你", "我", "他", "她",
            "是", "的", "了", "在", "有",
            "这个", "那个", "什么",
        ];

        // 1. 完全匹配常见幻觉短语 → 过滤
        if HALLUCINATIONS.contains(&trimmed) {
            return String::new();
        }

        // 2. 单字符且非中文有意义词 → 过滤
        let char_count = trimmed.chars().count();
        if char_count == 1 {
            return String::new();
        }

        // 3. 重复模式检测：如"谢谢谢谢谢谢"、"嗯嗯嗯嗯"
        if char_count >= 4 && char_count <= 20 {
            let chars: Vec<char> = trimmed.chars().collect();
            // 检测 2~4 字符的重复单元
            for unit_len in 2..=4 {
                if char_count % unit_len == 0 {
                    let unit: String = chars[..unit_len].iter().collect();
                    let repeated: String = std::iter::repeat(unit)
                        .take(char_count / unit_len)
                        .collect();
                    if repeated == trimmed {
                        return String::new();
                    }
                }
            }
        }

        // 4. 以"字幕"开头的幻觉（如"字幕由AI生成"）
        if trimmed.starts_with("字幕") || trimmed.starts_with("由") {
            return String::new();
        }

        trimmed.to_string()
    }

    impl RealWhisperRecognizer {
        /// 创建 Whisper 识别器
        pub fn new(config: WhisperConfig) -> Result<Self, String> {
            let model_path = Self::resolve_model_path(&config)?;

            if !std::path::Path::new(&model_path).exists() {
                return Err(format!("模型文件不存在: {}", model_path));
            }

            let ctx_params = WhisperContextParameters::default();

            let ctx = WhisperContext::new_with_params(model_path.as_str(), ctx_params)
                .map_err(|e| format!("加载 Whisper 模型失败: {}", e))?;

            println!("[Whisper] ✅ 模型已加载: {}", model_path);

            Ok(RealWhisperRecognizer { ctx, config })
        }

        /// 解析模型路径
        fn resolve_model_path(config: &WhisperConfig) -> Result<String, String> {
            if let Some(ref path) = config.model_path {
                let p = PathBuf::from(path);
                if p.exists() {
                    return Ok(p.to_string_lossy().to_string());
                }
            }

            // 默认模型路径
            let exe_dir = std::env::current_exe()
                .map_err(|e| format!("获取可执行文件路径失败: {}", e))?;
            let exe_parent = exe_dir.parent().unwrap_or(&exe_dir);

            // 尝试多个可能的路径
            let candidates = vec![
                exe_parent.join("models").join(format!("ggml-{}.bin", config.model_type)),
                exe_parent.join(format!("ggml-{}.bin", config.model_type)),
                // Tauri 打包后资源目录（Windows NSIS 安装到 exe 同级目录下的 resources）
                exe_parent.join("resources").join("models").join(format!("ggml-{}.bin", config.model_type)),
                exe_parent.join("resources").join(format!("ggml-{}.bin", config.model_type)),
                // 开发模式路径
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .unwrap_or(&std::path::Path::new("."))
                    .join("models")
                    .join(format!("ggml-{}.bin", config.model_type)),
                PathBuf::from("models").join(format!("ggml-{}.bin", config.model_type)),
            ];

            for candidate in &candidates {
                if candidate.exists() {
                    return Ok(candidate.to_string_lossy().to_string());
                }
            }

            // 回退到 base 模型（离线模式只预装 base 的情况）
            if config.model_type != "small" {
                println!("[Whisper] ⚠️ 找不到 ggml-{}.bin，回退到 ggml-small.bin", config.model_type);
                let base_candidates = vec![
                    exe_parent.join("models").join("ggml-small.bin"),
                    exe_parent.join("ggml-small.bin"),
                    exe_parent.join("resources").join("models").join("ggml-small.bin"),
                    exe_parent.join("resources").join("ggml-small.bin"),
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .parent()
                        .unwrap_or(&std::path::Path::new("."))
                        .join("models")
                        .join("ggml-small.bin"),
                    PathBuf::from("models").join("ggml-small.bin"),
                ];
                for candidate in &base_candidates {
                    if candidate.exists() {
                        println!("[Whisper] ✅ 回退成功: {}", candidate.display());
                        return Ok(candidate.to_string_lossy().to_string());
                    }
                }
            }

            Err(format!(
                "找不到模型文件 ggml-{}.bin，请确保模型已下载到正确位置",
                config.model_type
            ))
        }

        /// 处理音频数据并返回识别结果
        pub fn process_audio(&self, audio_data: &[f32]) -> Result<WhisperResult, String> {
            let start_time = std::time::Instant::now();

            // 创建 Whisper 状态
            let mut state = self
                .ctx
                .create_state()
                .map_err(|e| format!("创建 Whisper 状态失败: {}", e))?;

            // 配置参数
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some(&self.config.language));
            params.set_translate(self.config.translate);
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_single_segment(false);
            params.set_max_len(0); // 最大文本长度（0=无限）

            // 设置 initial_prompt 引导简体中文输出和特定词汇识别
            let prompt = "以下是简体中文的语音转写。小何小何，开始录制，停止录制，暂停录制，开始直播，停止直播。";
            params.set_initial_prompt(prompt);

            // 执行识别
            state
                .full(params, audio_data)
                .map_err(|e| format!("Whisper 识别失败: {}", e))?;

            // 提取结果（使用 WhisperSegment 迭代器）
            let mut segments = Vec::new();
            let mut full_text = String::new();

            for segment in state.as_iter() {
                // to_str_lossy 返回 Result<Cow<'a, str>, WhisperError>
                let text = match segment.to_str_lossy() {
                    Ok(cow) => cow.into_owned(),
                    Err(_) => continue, // 跳过损坏的段
                };
                // start_timestamp 和 end_timestamp 单位是厘秒 (centiseconds)，转换为秒
                let start = (segment.start_timestamp() as f32) / 100.0;
                let end = (segment.end_timestamp() as f32) / 100.0;

                // 繁体转简体 + 清理括号
                let text_trimmed = traditional_to_simplified(text.trim());
                // 幻觉过滤：过滤 Whisper 在噪声上的典型幻觉输出
                let text_filtered = filter_hallucination(&text_trimmed);
                if !text_filtered.is_empty() {
                    segments.push(WhisperResultSegment {
                        text: text_filtered.clone(),
                        start,
                        end,
                        confidence: 0.8,
                    });
                    if !full_text.is_empty() {
                        full_text.push(' ');
                    }
                    full_text.push_str(&text_filtered);
                }
            }

            let processing_time_ms = start_time.elapsed().as_millis() as u64;

            Ok(WhisperResult {
                segments,
                full_text,
                processing_time_ms,
            })
        }

        pub fn get_sample_rate(&self) -> u32 {
            self.config.sample_rate
        }
    }
}

#[cfg(not(feature = "whisper-feature"))]
mod real_whisper {
    use super::*;

    pub struct RealWhisperRecognizer;

    impl RealWhisperRecognizer {
        pub fn new(_config: WhisperConfig) -> Result<Self, String> {
            Err("Whisper 功能未启用（编译时未启用 whisper-feature）".to_string())
        }

        pub fn process_audio(&self, _audio_data: &[f32]) -> Result<WhisperResult, String> {
            Err("Whisper 功能未启用".to_string())
        }

        pub fn get_sample_rate(&self) -> u32 {
            16000
        }
    }
}

use real_whisper::RealWhisperRecognizer;

// ==================== 全局状态 ====================

#[derive(Clone)]
pub struct WhisperState {
    pub recognizer: Arc<Mutex<Option<RealWhisperRecognizer>>>,
    pub config: Arc<Mutex<Option<WhisperConfig>>>,
}

impl WhisperState {
    pub fn new() -> Self {
        WhisperState {
            recognizer: Arc::new(Mutex::new(None)),
            config: Arc::new(Mutex::new(None)),
        }
    }
}

/// 使用新配置重新初始化识别器（供 update_recognition_settings 热重载调用）
/// 先保存配置，再尝试创建新识别器；若创建失败，旧识别器保持不变，但配置已保存
pub async fn reinit_with_config(state: &WhisperState, config: WhisperConfig) -> Result<(), String> {
    // 1. 保存配置
    {
        let mut config_guard = state.config.lock().await;
        *config_guard = Some(config.clone());
    }

    // 2. 创建新识别器（失败时旧识别器保留，配置已保存）
    let new_recognizer = RealWhisperRecognizer::new(config)?;

    // 3. 替换识别器
    let mut recognizer_guard = state.recognizer.lock().await;
    *recognizer_guard = Some(new_recognizer);
    println!("[Whisper] ✅ 识别器已热重载");
    Ok(())
}

// ==================== Tauri 命令 ====================

/// 初始化 Whisper 识别器
#[tauri::command]
pub async fn init_whisper(
    config: WhisperConfig,
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, WhisperState>,
) -> Result<(), String> {
    println!("[Whisper] 🚀 开始初始化 Whisper 识别器...");
    println!("[Whisper] 📋 配置信息: 模型类型={}, 语言={}, 采样率={}",
        config.model_type, config.language, config.sample_rate);

    let mut recognizer_guard = state.recognizer.lock().await;

    // 如果已经初始化，先释放旧的
    if recognizer_guard.is_some() {
        println!("[Whisper] 🔄 检测到旧实例，正在释放...");
        *recognizer_guard = None;
        println!("[Whisper] ✅ 旧实例已释放");
    }

    // 若前端未显式提供模型路径，尝试从打包资源目录定位预装模型
    let mut resolved_config = config.clone();

    if resolved_config.model_path.is_none() || !PathBuf::from(resolved_config.model_path.clone().unwrap_or_default()).exists() {
        println!("[Whisper] 🔍 未提供模型路径或路径无效，尝试自动定位...");

        // 优先检查打包资源目录
        if let Some(p) = find_model_in_resource_dir(&app_handle, &resolved_config.model_type) {
            println!("[Whisper] ✅ 从打包资源目录定位到模型: {}", p);
            resolved_config.model_path = Some(p);
        } else {
            println!("[Whisper] ⚠️ 打包资源目录中未找到模型，将使用 RealWhisperRecognizer 的内置路径解析逻辑");
        }
    } else {
        println!("[Whisper] 📁 使用提供的模型路径: {:?}", resolved_config.model_path);
    }

    println!("[Whisper] 🎯 正在创建 Whisper 识别器...");
    let recognizer = match RealWhisperRecognizer::new(resolved_config.clone()) {
        Ok(r) => {
            println!("[Whisper] ✅ Whisper 识别器创建成功");
            r
        }
        Err(e) => {
            println!("[Whisper] ❌ Whisper 识别器创建失败: {}", e);
            return Err(e);
        }
    };

    *recognizer_guard = Some(recognizer);

    // 保存配置
    let mut config_guard = state.config.lock().await;
    *config_guard = Some(resolved_config.clone());

    println!("[Whisper] 🎉 Whisper 初始化完成！配置: {:?}", resolved_config);
    Ok(())
}

/// 识别音频数据
#[tauri::command]
pub async fn recognize_audio(
    audio_data: Vec<f32>,
    state: tauri::State<'_, WhisperState>,
) -> Result<WhisperResult, String> {
    // VAD 前置检查：杂音/静音环境下跳过 Whisper 推理，避免幻觉
    if audio_data.len() > 1600 {
        let n = audio_data.len() as f32;
        let rms = (audio_data.iter().map(|&x| x * x).sum::<f32>() / n).sqrt();
        let mut zcr_count = 0u32;
        for i in 1..audio_data.len() {
            if (audio_data[i] >= 0.0) != (audio_data[i - 1] >= 0.0) {
                zcr_count += 1;
            }
        }
        let zcr_rate = zcr_count as f32 / n;
        let silent_samples = audio_data
            .iter()
            .filter(|&&x| x.abs() < 0.008)
            .count();
        let silence_ratio = silent_samples as f32 / n;

        let energy_ok = rms > 0.02;
        let zcr_ok = zcr_rate < 0.25;
        let not_silent = silence_ratio < 0.95;

        if !energy_ok || !zcr_ok || !not_silent {
            println!(
                "[Whisper] recognize_audio VAD 跳过: RMS={:.4} ZCR={:.4} 静音比={:.2} (能量{} ZCR{} 静音{})",
                rms, zcr_rate, silence_ratio,
                if energy_ok { "✓" } else { "✗" },
                if zcr_ok { "✓" } else { "✗" },
                if not_silent { "✓" } else { "✗" },
            );
            return Ok(WhisperResult {
                segments: Vec::new(),
                full_text: String::new(),
                processing_time_ms: 0,
            });
        }
    }

    let guard = state.recognizer.lock().await;
    let recognizer = guard
        .as_ref()
        .ok_or_else(|| "Whisper 未初始化，请先调用 init_whisper".to_string())?;

    recognizer.process_audio(&audio_data)
}

/// 清理 Whisper 识别器
#[tauri::command]
pub async fn cleanup_whisper(
    state: tauri::State<'_, WhisperState>,
) -> Result<(), String> {
    let mut guard = state.recognizer.lock().await;
    *guard = None;

    let mut config_guard = state.config.lock().await;
    *config_guard = None;

    println!("[Whisper] 🗑️ 已清理");
    Ok(())
}

/// 获取 Whisper 状态
#[tauri::command]
pub async fn get_whisper_status(
    state: tauri::State<'_, WhisperState>,
) -> Result<serde_json::Value, String> {
    let guard = state.recognizer.lock().await;
    let initialized = guard.is_some();

    Ok(serde_json::json!({
        "initialized": initialized,
        "disabled": false
    }))
}

/// 列出支持的 Whisper 模型及其本地可用状态
#[tauri::command]
pub fn list_whisper_models(app_handle: tauri::AppHandle) -> Vec<serde_json::Value> {
    const MODELS: [(&str, &str); 4] = [
        ("tiny", "Tiny（最快，约 75MB）"),
        ("base", "Base（快速，约 142MB）"),
        ("small", "Small（推荐，约 466MB）"),
        ("medium", "Medium（精准，约 1.5GB）"),
    ];

    MODELS
        .iter()
        .map(|(id, name)| {
            let path = locate_model_file(&app_handle, id);
            let size_bytes = path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            serde_json::json!({
                "id": id,
                "name": name,
                "available": path.is_some(),
                "path": path.map(|p| p.to_string_lossy().to_string()),
                "sizeBytes": size_bytes,
            })
        })
        .collect()
}

/// 查询 Whisper 模型是否已在本地（离线模式，不发起远程下载）
#[tauri::command]
pub async fn download_whisper_model(
    model_id: String,
    app_handle: tauri::AppHandle,
) -> Result<DownloadProgress, String> {
    // 优先检查打包资源目录（随包预装模型，全新电脑无需下载）
    if let Some(p) = find_model_in_resource_dir(&app_handle, &model_id) {
        if let Ok(metadata) = std::fs::metadata(&p) {
            println!(
                "[Whisper] ✅ 打包资源目录中已有模型: {} ({} bytes)",
                p,
                metadata.len()
            );
            return Ok(DownloadProgress {
                model_id: model_id.clone(),
                progress: 100,
                downloaded_bytes: metadata.len(),
                total_bytes: metadata.len(),
                speed_kbps: 0.0,
                eta_seconds: 0,
                status: "completed".to_string(),
                error: None,
            });
        }
    }

    let models_dir = get_models_dir(&app_handle)?;
    let filename = format!("ggml-{}.bin", model_id);
    let file_path = models_dir.join(&filename);

    if file_path.exists() {
        let metadata = std::fs::metadata(&file_path)
            .map_err(|e| format!("读取模型文件失败: {}", e))?;
        println!(
            "[Whisper] ✅ 本地模型已存在: {} ({} bytes)",
            file_path.display(),
            metadata.len()
        );
        return Ok(DownloadProgress {
            model_id: model_id.clone(),
            progress: 100,
            downloaded_bytes: metadata.len(),
            total_bytes: metadata.len(),
            speed_kbps: 0.0,
            eta_seconds: 0,
            status: "completed".to_string(),
            error: None,
        });
    }

    // 离线模式：模型不存在时直接报错，不尝试远程下载
    Err(format!(
        "离线模式：模型 ggml-{}.bin 不存在。请将模型文件预装到 {} 目录后重试。",
        model_id,
        models_dir.display()
    ))
}

/// 删除 Whisper 模型
#[tauri::command]
pub async fn delete_whisper_model(model_id: String) -> Result<String, String> {
    // 获取可能的模型路径
    let filename = format!("ggml-{}.bin", model_id);

    // 尝试在多个位置查找并删除
    let candidates = vec![
        PathBuf::from("models").join(&filename),
        PathBuf::from(&filename),
    ];

    for path in &candidates {
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| format!("删除模型文件失败: {}", e))?;
            return Ok(format!("模型 {} 已删除", model_id));
        }
    }

    Err(format!("未找到模型文件: {}", model_id))
}

/// 检查 Whisper 模型是否存在
#[tauri::command]
pub async fn check_whisper_model_exists(
    model_id: String,
    app_handle: tauri::AppHandle,
) -> Result<serde_json::Value, String> {
    let filename = format!("ggml-{}.bin", model_id);

    let mut candidates = vec![
        PathBuf::from("models").join(&filename),
        PathBuf::from(&filename),
    ];

    // 打包资源目录（随包预装模型）
    if let Some(p) = find_model_in_resource_dir(&app_handle, &model_id) {
        candidates.insert(0, PathBuf::from(p));
    }

    for path in &candidates {
        if path.exists() {
            return Ok(serde_json::json!({
                "exists": true,
                "path": path.to_string_lossy().to_string(),
                "disabled": false
            }));
        }
    }

    Ok(serde_json::json!({
        "exists": false,
        "disabled": false
    }))
}

// ==================== 辅助函数 ====================

/// 在多个可能的位置查找模型文件（打包资源目录 / 用户模型目录 / 可执行文件同级 / 源码目录）
fn locate_model_file(app_handle: &tauri::AppHandle, model_type: &str) -> Option<PathBuf> {
    let filename = format!("ggml-{}.bin", model_type);

    if let Some(p) = find_model_in_resource_dir(app_handle, model_type) {
        return Some(PathBuf::from(p));
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = get_models_dir(app_handle) {
        candidates.push(dir.join(&filename));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("models").join(&filename));
            candidates.push(dir.join(&filename));
        }
    }
    candidates.push(PathBuf::from("models").join(&filename));
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models").join(&filename));

    candidates.into_iter().find(|p| p.exists())
}

/// 在 Tauri 打包资源目录中查找预装的 Whisper 模型
/// 安装包资源的 `../models/ggml-{type}.bin` 会被解包到 resource_dir/models/ 下
fn find_model_in_resource_dir(
    app_handle: &tauri::AppHandle,
    model_type: &str,
) -> Option<String> {
    let filename = format!("ggml-{}.bin", model_type);

    // resource_dir() 是打包后资源根目录
    if let Ok(resource_dir) = app_handle.path().resource_dir() {
        let candidates = [
            resource_dir.join("models").join(&filename),
            resource_dir.join("resources").join("models").join(&filename),
            resource_dir.join(&filename),
        ];
        for p in &candidates {
            if p.exists() {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }

    None
}

fn get_models_dir(app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    // 优先使用应用数据目录
    if let Ok(app_data_dir) = app_handle.path().app_data_dir() {
        let models_dir = app_data_dir.join("models");
        std::fs::create_dir_all(&models_dir).ok();
        return Ok(models_dir);
    }

    // 回退到可执行文件所在目录
    let exe_dir = std::env::current_exe()
        .map_err(|e| format!("获取可执行文件路径失败: {}", e))?
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    Ok(exe_dir.join("models"))
}
