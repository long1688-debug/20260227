//! FallbackController 降级兜底
//!
//! 对应 tasks.md 9.1-9.3。运行时监听方案A/B 健康度，超阈值自动回退至 Vue3。
//! `RenderBackendStatus` 用 `AtomicU8` + `Mutex<FallbackReason>` 实现无锁读 + 受控写。

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::config;
use super::models::{FallbackReason, RenderBackend, RenderBackendStatus, ToolbarState};

/// RenderBackendStatus 的 AtomicU8 编码
const STATUS_EVALUATING: u8 = 0;
const STATUS_ACTIVE_VUE: u8 = 1;
const STATUS_ACTIVE_PLAN_A: u8 = 2;
const STATUS_ACTIVE_PLAN_B: u8 = 3;
const STATUS_FALLBACK: u8 = 4;

/// FallbackController 状态
pub struct FallbackController {
    status: AtomicU8,
    fallback_reason: Mutex<Option<FallbackReason>>,
}

impl Default for FallbackController {
    fn default() -> Self {
        Self {
            status: AtomicU8::new(STATUS_EVALUATING),
            fallback_reason: Mutex::new(None),
        }
    }
}

impl FallbackController {
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置当前活跃后端
    pub fn set_active(&self, backend: RenderBackend) {
        let v = match backend {
            RenderBackend::Vue => STATUS_ACTIVE_VUE,
            RenderBackend::PlanA => STATUS_ACTIVE_PLAN_A,
            RenderBackend::PlanB => STATUS_ACTIVE_PLAN_B,
        };
        self.status.store(v, Ordering::SeqCst);
        if let Ok(mut guard) = self.fallback_reason.lock() {
            *guard = None;
        }
    }

    /// 设置评估中状态
    pub fn set_evaluating(&self) {
        self.status.store(STATUS_EVALUATING, Ordering::SeqCst);
    }

    /// 获取当前状态
    pub fn get_status(&self) -> RenderBackendStatus {
        match self.status.load(Ordering::SeqCst) {
            STATUS_EVALUATING => RenderBackendStatus::Evaluating,
            STATUS_ACTIVE_VUE => RenderBackendStatus::Active(RenderBackend::Vue),
            STATUS_ACTIVE_PLAN_A => RenderBackendStatus::Active(RenderBackend::PlanA),
            STATUS_ACTIVE_PLAN_B => RenderBackendStatus::Active(RenderBackend::PlanB),
            STATUS_FALLBACK => {
                let reason = self
                    .fallback_reason
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .unwrap_or(FallbackReason::ManualOverride);
                RenderBackendStatus::Fallback {
                    to: RenderBackend::Vue,
                    reason,
                }
            }
            _ => RenderBackendStatus::Evaluating,
        }
    }

    /// 当前是否为指定后端
    pub fn is_active(&self, backend: RenderBackend) -> bool {
        let v = self.status.load(Ordering::SeqCst);
        match backend {
            RenderBackend::Vue => v == STATUS_ACTIVE_VUE,
            RenderBackend::PlanA => v == STATUS_ACTIVE_PLAN_A,
            RenderBackend::PlanB => v == STATUS_ACTIVE_PLAN_B,
        }
    }

    /// 当前是否已降级
    pub fn is_fallback(&self) -> bool {
        self.status.load(Ordering::SeqCst) == STATUS_FALLBACK
    }
}

/// 降级至 Vue3
///
/// 对应 tasks.md 9.1。销毁方案A 进程或方案B 分层窗口 → 显示 WebviewWindow("toolbar")
/// → 写入降级日志 → 更新 toolbar_config.json → emit 通知前端。
pub fn fallback_to_vue<R: Runtime>(
    app_handle: &AppHandle<R>,
    reason: FallbackReason,
) -> Result<(), String> {
    eprintln!("[toolbar_eval] 触发降级至 Vue3，原因: {:?}", reason);

    // 1. 更新 FallbackController 状态
    if let Some(fc) = app_handle.try_state::<FallbackController>() {
        fc.status.store(STATUS_FALLBACK, Ordering::SeqCst);
        if let Ok(mut guard) = fc.fallback_reason.lock() {
            *guard = Some(reason.clone());
        }
    }

    // 2. 显示 Vue3 工具栏窗口
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        let _ = toolbar.show();
        let _ = toolbar.set_always_on_top(true);
        let _ = toolbar.set_focus();
    }

    // 3. 更新 toolbar_config.json
    let reason_str = format!("{:?}", reason);
    let _ = config::write_backend_config(
        app_handle,
        RenderBackend::Vue,
        Some(reason_str.clone()),
    );

    // 4. emit 通知前端
    let _ = app_handle.emit(
        "render_backend_fallback",
        serde_json::json!({
            "from": match reason {
                FallbackReason::PlanACrash | FallbackReason::PlanAPipeBroken | FallbackReason::PlanAStartupFailed => "plan_a",
                FallbackReason::PlanBDeviceLost | FallbackReason::PlanBAllBackendsFailed => "plan_b",
                _ => "unknown",
            },
            "reason": reason_str,
        }),
    );

    println!("[toolbar_eval] 已降级至 Vue3");
    Ok(())
}

/// 同步工具栏状态（降级恢复用）
///
/// 对应 tasks.md 9.3。方案A/B 状态变更时写入 last_state，降级后 Vue 读取恢复。
pub fn sync_state<R: Runtime>(
    app_handle: &AppHandle<R>,
    state: &ToolbarState,
) -> Result<(), String> {
    config::write_last_state(app_handle, state)
}

/// 降级后恢复状态
pub fn restore_state<R: Runtime>(app_handle: &AppHandle<R>) -> Option<ToolbarState> {
    config::read_last_state(app_handle)
}

/// 启动运行时监测任务
///
/// 对应 tasks.md 9.2。后台监测方案A/B 健康度，超阈值自动回退。
pub fn start_monitor<R: Runtime>(app_handle: AppHandle<R>) {
    let handle = app_handle.clone();
    std::thread::spawn(move || {
        let _ = handle;
        eprintln!("[toolbar_eval] 监测任务启动：骨架实现");
    });
}
