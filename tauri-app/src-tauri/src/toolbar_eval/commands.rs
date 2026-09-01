//! 评估子系统 Tauri 命令实现
//!
//! 对应 tasks.md 8.5。注册 7 个新命令供前端 invoke 调用。

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::benchmark;
use super::config;
use super::decision_maker;
use super::fallback_controller::{self, FallbackController};
use super::models::{
    BenchmarkOptions, RenderBackend, RenderBackendStatus, SwitchResult, SwitchTrigger,
    SwitchedEvent,
};

/// 切换锁（串行化切换请求，spec 5.2.3 异常场景3）
static SWITCH_LOCK: Mutex<()> = Mutex::new(());

/// 运行基准采集
#[tauri::command]
pub fn run_benchmark<R: Runtime>(
    app_handle: AppHandle<R>,
    options: Option<BenchmarkOptions>,
) -> Result<serde_json::Value, String> {
    let opts = options.unwrap_or_default();
    let report = benchmark::run_benchmark(&app_handle, &opts)?;

    // 序列化写入 app_data_dir/benchmark_report.json
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    let report_path = app_data_dir.join("benchmark_report.json");
    let json =
        serde_json::to_string_pretty(&report).map_err(|e| format!("序列化报告失败: {}", e))?;
    std::fs::write(&report_path, json).map_err(|e| format!("写入报告失败: {}", e))?;

    serde_json::to_value(&report).map_err(|e| format!("序列化失败: {}", e))
}

/// 获取基准采集报告
#[tauri::command]
pub fn get_benchmark_report<R: Runtime>(
    app_handle: AppHandle<R>,
) -> Result<serde_json::Value, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    let report_path = app_data_dir.join("benchmark_report.json");
    if !report_path.exists() {
        return Err("报告不存在，请先运行 run_benchmark".to_string());
    }
    let content =
        std::fs::read_to_string(&report_path).map_err(|e| format!("读取报告失败: {}", e))?;
    serde_json::from_str(&content).map_err(|e| format!("解析报告失败: {}", e))
}

/// 生成决策书
#[tauri::command]
pub fn make_decision<R: Runtime>(app_handle: AppHandle<R>) -> Result<serde_json::Value, String> {
    // 读取基准报告
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    let report_path = app_data_dir.join("benchmark_report.json");
    if !report_path.exists() {
        return Err("基准报告不存在，请先运行 run_benchmark".to_string());
    }
    let content =
        std::fs::read_to_string(&report_path).map_err(|e| format!("读取报告失败: {}", e))?;
    let report: super::models::BenchmarkReport =
        serde_json::from_str(&content).map_err(|e| format!("解析报告失败: {}", e))?;

    // 生成决策书
    let decision = decision_maker::make_decision(&report)?;

    // 写入 decision_doc.json
    let decision_path = app_data_dir.join("decision_doc.json");
    let json =
        serde_json::to_string_pretty(&decision).map_err(|e| format!("序列化决策书失败: {}", e))?;
    std::fs::write(&decision_path, json).map_err(|e| format!("写入决策书失败: {}", e))?;

    // 更新 toolbar_config.json
    // 当前只有 Vue 前端方案，所有策略都映射到 Vue
    let backend = RenderBackend::Vue;
    let _ = config::write_backend_config(&app_handle, backend, None);

    serde_json::to_value(&decision).map_err(|e| format!("序列化失败: {}", e))
}

/// 获取决策书
#[tauri::command]
pub fn get_decision_doc<R: Runtime>(app_handle: AppHandle<R>) -> Result<serde_json::Value, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    let decision_path = app_data_dir.join("decision_doc.json");
    if !decision_path.exists() {
        return Err("决策书不存在，请先运行 make_decision".to_string());
    }
    let content =
        std::fs::read_to_string(&decision_path).map_err(|e| format!("读取决策书失败: {}", e))?;
    serde_json::from_str(&content).map_err(|e| format!("解析决策书失败: {}", e))
}

/// 切换渲染后端（运行时即时生效）
///
/// 对应 tasks.md 3.2-3.6。编排事务：加锁 → 读旧后端 → 校验 → 销毁旧 →
/// 写新配置 → set_active → 显示新 → 日志 + emit。
#[tauri::command]
pub fn switch_render_backend<R: Runtime>(
    app_handle: AppHandle<R>,
    target: RenderBackend,
    trigger: Option<SwitchTrigger>,
) -> Result<SwitchResult, String> {
    let _guard = SWITCH_LOCK
        .lock()
        .map_err(|_| "切换锁 poisoned".to_string())?;

    let trigger = trigger.unwrap_or_default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // 读取旧后端
    let from = config::read_backend_config(&app_handle);

    // target == old 时直接返回（spec 5.2.1 规则4 可逆规则）
    if target == from {
        return Ok(SwitchResult {
            from,
            to: target,
            at: now,
        });
    }

    // 销毁旧后端（spec 5.2.1 规则2 即时生效）
    #[cfg(windows)]
    {
        crate::receiver_commands::destroy_current_toolbar(&app_handle, from);
    }
    #[cfg(not(windows))]
    {
        let _ = (&app_handle, from);
    }

    // 写新配置（spec 5.2.1 规则3 持久化）
    config::write_backend_config(&app_handle, target, None).map_err(|e| {
        // 配置写入失败时 FallbackController 状态不更新（spec 5.2.3 异常场景4）
        eprintln!("[toolbar_eval] 切换配置写入失败: {}", e);
        e
    })?;

    // 更新 FallbackController 状态
    if let Some(fc) = app_handle.try_state::<FallbackController>() {
        fc.set_active(target);
    }

    // 若工具栏当前可见（处于批注模式），按新后端重新显示
    let toolbar_visible = app_handle
        .get_webview_window("toolbar")
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false);
    if toolbar_visible {
        // 无论目标后端是什么，统一走 Vue 路径
        crate::receiver_commands::show_toolbar_vue_internal(&app_handle);
    }

    println!(
        "[toolbar_eval] backend switch: {} -> {} at {} (trigger: {:?})",
        from, target, now, trigger
    );

    // emit 事件（spec 5.2.1 规则5）
    let event = SwitchedEvent {
        from: from.to_string(),
        to: target.to_string(),
        at: now,
    };
    let _ = app_handle.emit("render_backend_switched", &event);

    Ok(SwitchResult {
        from,
        to: target,
        at: now,
    })
}

/// 设置渲染后端（`switch_render_backend` 的内部别名，兼容前端已有调用）
///
/// 对应 tasks.md 3.4。保留命令签名不变，内部转调 `switch_render_backend`。
#[tauri::command]
pub fn set_render_backend<R: Runtime>(
    app_handle: AppHandle<R>,
    backend: RenderBackend,
) -> Result<(), String> {
    let _ = switch_render_backend(app_handle, backend, Some(SwitchTrigger::Manual))?;
    Ok(())
}

/// 获取渲染后端状态
#[tauri::command]
pub fn get_render_backend_status<R: Runtime>(
    app_handle: AppHandle<R>,
) -> Result<RenderBackendStatus, String> {
    if let Some(fc) = app_handle.try_state::<FallbackController>() {
        return Ok(fc.get_status());
    }
    Ok(RenderBackendStatus::Evaluating)
}
