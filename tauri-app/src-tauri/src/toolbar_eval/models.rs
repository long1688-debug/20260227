//! 核心领域数据模型
//!
//! 对应 design.md 2.3.2 核心领域模型类图。
//! 所有类型派生 Serialize/Deserialize 以支持 JSON 序列化。
//! 命名遵循 snake_case（PREFERENCE_1）。

use serde::{Deserialize, Serialize};

// ============================================================================
// 1. 渲染后端枚举
// ============================================================================

/// 悬浮工具栏渲染后端方案
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderBackend {
    /// 现有 Vue3 + WebView2 方案（基线 / 降级兜底）
    Vue,
    /// 方案A：Win32 原生绘图独立进程 + 命名管道
    PlanA,
    /// 方案B：Rust + Direct2D + 分层窗口（进程内）
    PlanB,
}

impl Default for RenderBackend {
    fn default() -> Self {
        RenderBackend::Vue
    }
}

impl std::fmt::Display for RenderBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderBackend::Vue => write!(f, "vue"),
            RenderBackend::PlanA => write!(f, "plan_a"),
            RenderBackend::PlanB => write!(f, "plan_b"),
        }
    }
}

// ============================================================================
// 2. 工具栏状态
// ============================================================================

/// 悬浮工具栏运行时状态（降级时用于状态恢复）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolbarState {
    /// 是否展开（false=收缩态 85×85）
    pub expanded: bool,
    /// 是否处于批注态（true=批注态 800×72）
    pub annotating: bool,
    /// 当前激活的批注工具
    pub active_tool: ToolId,
    /// 画笔颜色（hex 格式，如 "#FF0000"）
    pub brush_color: String,
    /// 画笔粗细（像素）
    pub brush_size: u32,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            expanded: false,
            annotating: false,
            active_tool: ToolId::Pen,
            brush_color: "#FF0000".to_string(),
            brush_size: 4,
        }
    }
}

/// 批注工具标识
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolId {
    Pen,
    Highlighter,
    Arrow,
    Line,
    Rectangle,
    Ellipse,
    Text,
    Eraser,
}

// ============================================================================
// 3. 渲染后端切换数据模型（tasks.md 1.3）
// ============================================================================

/// 切换触发源（用于日志审计区分手动 / 决策器 / 降级恢复）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchTrigger {
    /// 用户手动切换（通过 `switch_render_backend` 命令）
    Manual,
    /// 决策器自动切换（通过 `decision_maker` 评估结果）
    Decision,
    /// 降级恢复切换（通过 `fallback_controller` 恢复原后端）
    FallbackRecovery,
}

impl Default for SwitchTrigger {
    fn default() -> Self {
        SwitchTrigger::Manual
    }
}

/// 切换结果（`switch_render_backend` 返回值）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchResult {
    /// 切换前后端
    pub from: RenderBackend,
    /// 切换后后端
    pub to: RenderBackend,
    /// 切换时间戳（Unix 秒）
    pub at: u64,
}

/// 切换事件载荷（`emit render_backend_switched` 事件）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SwitchedEvent {
    /// 切换前后端（字符串形式：vue / plan_a / plan_b）
    pub from: String,
    /// 切换后后端（字符串形式：vue / plan_a / plan_b）
    pub to: String,
    /// 切换时间戳（Unix 秒）
    pub at: u64,
}

// ============================================================================
// 4. 采集选项
// ============================================================================

/// 基准采集选项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkOptions {
    /// 每维度样本数（默认 15，留 5 余量剔除异常值）
    pub sample_count: u32,
    /// 是否采集截图
    pub capture_screenshots: bool,
    /// 是否采集渲染质量五子项
    pub rate_quality: bool,
    /// 采集场景：静态待机时长（秒）
    pub idle_seconds: u32,
    /// 采集场景：拖拽时长（秒）
    pub drag_seconds: u32,
    /// 采集场景：展开/收缩次数
    pub toggle_count: u32,
    /// 采集场景：工具切换次数
    pub tool_switch_count: u32,
}

impl Default for BenchmarkOptions {
    fn default() -> Self {
        Self {
            sample_count: 15,
            capture_screenshots: true,
            rate_quality: true,
            idle_seconds: 30,
            drag_seconds: 10,
            toggle_count: 10,
            tool_switch_count: 10,
        }
    }
}

// ============================================================================
// 4. 环境指纹
// ============================================================================

/// 环境指纹（同环境采集校验用）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvFingerprint {
    pub cpu_model: String,
    pub gpu_model: String,
    pub memory_mb: u64,
    pub os_version: String,
    pub dpi: u32,
    pub cpu_load_percent: f64,
    /// 采集时间戳（Unix 秒）
    pub captured_at: u64,
}

// ============================================================================
// 5. 对比维度（十维度）
// ============================================================================

/// 十个对比维度
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    /// 1. 帧率（FPS）
    Fps,
    /// 2. 峰值内存（MB）
    PeakMemory,
    /// 3. 平均 CPU（%）
    AvgCpu,
    /// 4. 冷启动延迟（ms）
    ColdStartLatency,
    /// 5. 渲染质量（五子项评级）
    RenderQuality,
    /// 6. 集成改造成本（改动文件数+行数）
    IntegrationCost,
    /// 7. 可维护性（代码量+耦合度）
    Maintainability,
    /// 8. 代码量（行数）
    CodeSize,
    /// 9. 跨平台兼容性
    CrossPlatformCompat,
    /// 10. WebView 坑消除
    WebViewPitElimination,
}

impl Dimension {
    /// 返回全部十维度
    pub fn all() -> [Dimension; 10] {
        [
            Dimension::Fps,
            Dimension::PeakMemory,
            Dimension::AvgCpu,
            Dimension::ColdStartLatency,
            Dimension::RenderQuality,
            Dimension::IntegrationCost,
            Dimension::Maintainability,
            Dimension::CodeSize,
            Dimension::CrossPlatformCompat,
            Dimension::WebViewPitElimination,
        ]
    }

    /// 该维度是否为量化维度（有数值指标）
    pub fn is_quantitative(&self) -> bool {
        matches!(
            self,
            Dimension::Fps
                | Dimension::PeakMemory
                | Dimension::AvgCpu
                | Dimension::ColdStartLatency
                | Dimension::CodeSize
        )
    }
}

/// 单维度采集指标
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionMetric {
    pub dimension: Dimension,
    /// 量化值（量化维度有值，定性维度为 None）
    pub value: Option<f64>,
    /// 测量元数据：工具
    pub tool: String,
    /// 测量元数据：样本数
    pub sample_count: u32,
    /// 测量元数据：统计方法（如 "median"）
    pub stat_method: String,
    /// 定性判定依据（定性维度有值）
    pub rationale: Option<String>,
    /// 该维度是否采集失败
    pub failed: bool,
}

// ============================================================================
// 6. 渲染质量五子项评级
// ============================================================================

/// 四级评定等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Poor,
    Fair,
    Good,
    Excellent,
}

impl std::fmt::Display for Grade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Grade::Excellent => write!(f, "优"),
            Grade::Good => write!(f, "良"),
            Grade::Fair => write!(f, "中"),
            Grade::Poor => write!(f, "差"),
        }
    }
}

/// 渲染质量五子项评级
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderQualityRating {
    /// 1. 抗锯齿正确性
    pub anti_aliasing: Grade,
    /// 2. 圆角/圆形边缘平滑度
    pub corner_smoothness: Grade,
    /// 3. 透明混合正确性
    pub alpha_blend: Grade,
    /// 4. DPI 缩放清晰度
    pub dpi_clarity: Grade,
    /// 5. 图标矢量还原度
    pub icon_fidelity: Grade,
    /// 截图证据路径引用
    pub screenshot_refs: Vec<String>,
}

// ============================================================================
// 7. WebView 坑消除状态
// ============================================================================

/// 单个 WebView 坑的消除状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitElimination {
    /// 该坑在此方案中已消除
    Eliminated,
    /// 该坑在此方案中仍存在
    StillExists,
    /// 该坑对此方案不适用（非 WebView 方案）
    NotApplicable,
}

/// 四类已知 WebView 坑的消除状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebViewPitStatus {
    /// 1. getBoundingClientRect 测量不可靠
    pub bounding_client_rect: PitElimination,
    /// 2. backdrop-filter 渲染异常
    pub backdrop_filter: PitElimination,
    /// 3. 动态创建窗口初始化失败
    pub dynamic_window_init: PitElimination,
    /// 4. 置顶失效
    pub always_on_top: PitElimination,
}

impl WebViewPitStatus {
    /// 是否所有坑均已消除或不适用
    pub fn all_eliminated(&self) -> bool {
        use PitElimination::*;
        !matches!(
            (
                self.bounding_client_rect,
                self.backdrop_filter,
                self.dynamic_window_init,
                self.always_on_top
            ),
            (StillExists, _, _, _)
                | (_, StillExists, _, _)
                | (_, _, StillExists, _)
                | (_, _, _, StillExists)
        )
    }
}

// ============================================================================
// 8. 基准采集报告
// ============================================================================

/// 单方案采集结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendBenchmark {
    pub backend: RenderBackend,
    /// 十维度指标
    pub metrics: Vec<DimensionMetric>,
    /// 渲染质量评级（若采集）
    pub quality: Option<RenderQualityRating>,
    /// WebView 坑消除状态
    pub pit_status: WebViewPitStatus,
    /// 截图路径引用
    pub screenshot_refs: Vec<String>,
}

/// 基准采集报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    /// 报告 ID
    pub report_id: String,
    /// 环境指纹
    pub env: EnvFingerprint,
    /// 三方案采集结果
    pub backends: Vec<BackendBenchmark>,
    /// 采集选项
    pub options: BenchmarkOptions,
    /// 创建时间戳（Unix 秒）
    pub created_at: u64,
}

// ============================================================================
// 9. 决策文档
// ============================================================================

/// 选型策略
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// 采用方案A
    PlanA,
    /// 采用方案B
    PlanB,
    /// 分阶段采用（先验证再全量切换）
    Phased,
    /// 保持现有 Vue3 方案
    KeepVue,
}

/// 文件变更记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    /// 变更类型
    pub change_type: ChangeType,
    /// 新增行数
    pub added_lines: u32,
    /// 删除行数
    pub deleted_lines: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeType {
    Added,
    Modified,
    Deleted,
}

/// 验证计划（分阶段采用时）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationPlan {
    /// 验证范围描述
    pub scope: String,
    /// 指标阈值（如 "fps >= 30"）
    pub thresholds: Vec<String>,
    /// 全量切换条件
    pub full_switch_condition: String,
}

/// 决策文档（六部分）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionDoc {
    /// 1. 最终采用方案
    pub strategy: Strategy,
    /// 2. 决策依据摘要（引用维度数据编号）
    pub evidence_summary: Vec<String>,
    /// 3. 被否决方案及否决原因
    pub rejected: Vec<RenderBackend>,
    pub reject_reason: Vec<String>,
    /// 4. 集成改造影响范围
    pub integration_impact: Vec<FileChange>,
    /// 5. 回退预案
    pub fallback_plan: FallbackPlan,
    /// 6. 验证计划
    pub validation_plan: Option<ValidationPlan>,
    /// 创建时间戳（Unix 秒）
    pub created_at: u64,
}

// ============================================================================
// 10. 回退预案
// ============================================================================

/// 回退触发条件
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackTrigger {
    /// 崩溃率 > 阈值（按日统计）
    CrashRateGt(f64),
    /// FPS 中位数 < 阈值（持续 3 分钟）
    FpsLt(u32),
    /// 手动触发
    ManualOverride,
}

/// 回退原因
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackReason {
    /// 方案A 进程崩溃
    PlanACrash,
    /// 方案A 命名管道断开
    PlanAPipeBroken,
    /// 方案A 启动失败
    PlanAStartupFailed,
    /// 方案B 设备丢失
    PlanBDeviceLost,
    /// 方案B 所有后端失败（硬件 + WARP）
    PlanBAllBackendsFailed,
    /// 崩溃率超阈值
    CrashRateExceeded,
    /// FPS 低于阈值
    FpsBelowThreshold,
    /// 手动触发
    ManualOverride,
}

/// 回退预案
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackPlan {
    /// 触发阈值
    pub triggers: Vec<FallbackTrigger>,
    /// 回退步骤（有序列表）
    pub steps: Vec<String>,
    /// 回退至的后端
    pub fallback_to: RenderBackend,
}

impl Default for FallbackPlan {
    fn default() -> Self {
        Self {
            triggers: vec![
                FallbackTrigger::CrashRateGt(0.05),
                FallbackTrigger::FpsLt(30),
                FallbackTrigger::ManualOverride,
            ],
            steps: vec![
                "监测器检测到触发条件".to_string(),
                "写入降级日志".to_string(),
                "FallbackController.fallback_to_vue".to_string(),
                "显示 WebviewWindow(toolbar)".to_string(),
                "更新 toolbar_config.json backend=vue".to_string(),
                "emit render_backend_fallback + 上报日志服务".to_string(),
            ],
            fallback_to: RenderBackend::Vue,
        }
    }
}

// ============================================================================
// 11. 渲染后端运行时状态
// ============================================================================

/// 渲染后端运行时状态
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderBackendStatus {
    /// 评估中（尚未决策）
    Evaluating,
    /// 正常运行
    Active(RenderBackend),
    /// 已降级至指定后端，附带降级原因
    Fallback { to: RenderBackend, reason: FallbackReason },
}

impl Default for RenderBackendStatus {
    fn default() -> Self {
        RenderBackendStatus::Evaluating
    }
}

// ============================================================================
// 12. Direct2D 错误类型
// ============================================================================

/// 方案B Direct2D 错误
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum D2DError {
    /// 硬件设备不可用
    HardwareUnavailable,
    /// 所有后端均失败（硬件 + WARP）
    AllBackendsFailed,
    /// 设备丢失
    DeviceLost,
    /// 重建 RenderTarget 失败
    RecreateTargetFailed,
    /// 渲染失败
    RenderFailed,
    /// 无效状态
    InvalidState,
}

impl std::fmt::Display for D2DError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            D2DError::HardwareUnavailable => write!(f, "硬件设备不可用"),
            D2DError::AllBackendsFailed => write!(f, "所有后端均失败（硬件 + WARP）"),
            D2DError::DeviceLost => write!(f, "设备丢失"),
            D2DError::RecreateTargetFailed => write!(f, "重建 RenderTarget 失败"),
            D2DError::RenderFailed => write!(f, "渲染失败"),
            D2DError::InvalidState => write!(f, "无效状态"),
        }
    }
}

impl std::error::Error for D2DError {}

// ============================================================================
// 13. 采集事务结果
// ============================================================================

/// 单次采集事务结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleResult {
    /// 样本序号
    pub index: u32,
    /// 采集值
    pub value: Option<f64>,
    /// 是否失败
    pub failed: bool,
    /// 失败原因（若 failed）
    pub error: Option<String>,
}

/// 中位数统计结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedianResult {
    pub dimension: Dimension,
    pub samples: Vec<SampleResult>,
    pub median: Option<f64>,
    pub valid_count: u32,
}

// ============================================================================
// 单元测试（tasks.md 10.3）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_backend_default_is_vue() {
        assert_eq!(RenderBackend::default(), RenderBackend::Vue);
    }

    #[test]
    fn render_backend_serialize_roundtrip() {
        for backend in [RenderBackend::Vue, RenderBackend::PlanA, RenderBackend::PlanB] {
            let json = serde_json::to_string(&backend).unwrap();
            let back: RenderBackend = serde_json::from_str(&json).unwrap();
            assert_eq!(back, backend);
        }
    }

    #[test]
    fn toolbar_state_default() {
        let s = ToolbarState::default();
        assert!(!s.expanded);
        assert!(!s.annotating);
        assert_eq!(s.active_tool, ToolId::Pen);
    }

    #[test]
    fn dimension_all_has_ten() {
        assert_eq!(Dimension::all().len(), 10);
    }

    #[test]
    fn grade_ordering() {
        assert!(Grade::Excellent > Grade::Good);
        assert!(Grade::Good > Grade::Fair);
        assert!(Grade::Fair > Grade::Poor);
    }

    #[test]
    fn webview_pit_all_eliminated() {
        use PitElimination::*;
        let ok = WebViewPitStatus {
            bounding_client_rect: Eliminated,
            backdrop_filter: NotApplicable,
            dynamic_window_init: Eliminated,
            always_on_top: Eliminated,
        };
        assert!(ok.all_eliminated());
    }

    #[test]
    fn fallback_plan_default() {
        let p = FallbackPlan::default();
        assert_eq!(p.fallback_to, RenderBackend::Vue);
        assert_eq!(p.steps.len(), 6);
    }
}
