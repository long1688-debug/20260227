//! 对比基准采集器
//!
//! 对应 tasks.md 5.2-5.6。三方案 × 十维度 × ≥10 样本采集矩阵。

use super::env_probe;
use super::models::{
    BackendBenchmark, BenchmarkOptions, BenchmarkReport, Dimension, DimensionMetric, RenderBackend,
    WebViewPitStatus,
};
use tauri::Runtime;

/// 运行基准采集
///
/// 编排"三方案 × 十维度 × ≥10 样本"采集事务。
pub fn run_benchmark<R: Runtime>(
    _app_handle: &tauri::AppHandle<R>,
    options: &BenchmarkOptions,
) -> Result<BenchmarkReport, String> {
    let env = env_probe::capture_fingerprint();
    let report_id = format!(
        "bench_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );

    let backends = vec![collect_backend(RenderBackend::Vue, options)];

    Ok(BenchmarkReport {
        report_id,
        env,
        backends,
        options: options.clone(),
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    })
}

/// 采集单方案指标
fn collect_backend(backend: RenderBackend, options: &BenchmarkOptions) -> BackendBenchmark {
    use super::models::PitElimination;

    let metrics: Vec<DimensionMetric> = Dimension::all()
        .iter()
        .map(|dim| DimensionMetric {
            dimension: *dim,
            value: None,
            tool: "skeleton".to_string(),
            sample_count: options.sample_count,
            stat_method: "median".to_string(),
            rationale: Some("骨架实现".to_string()),
            failed: false,
        })
        .collect();

    let pit_status = match backend {
        RenderBackend::Vue => WebViewPitStatus {
            bounding_client_rect: PitElimination::StillExists,
            backdrop_filter: PitElimination::StillExists,
            dynamic_window_init: PitElimination::StillExists,
            always_on_top: PitElimination::StillExists,
        },
        _ => WebViewPitStatus {
            bounding_client_rect: PitElimination::NotApplicable,
            backdrop_filter: PitElimination::NotApplicable,
            dynamic_window_init: PitElimination::NotApplicable,
            always_on_top: PitElimination::Eliminated,
        },
    };

    BackendBenchmark {
        backend,
        metrics,
        quality: None,
        pit_status,
        screenshot_refs: vec![],
    }
}
