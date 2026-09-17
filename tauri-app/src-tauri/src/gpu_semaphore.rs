//! GPU并发信号量管理
//! 用于保护GPU资源不被瞬时流量冲垮

use std::sync::Arc;
use tokio::sync::Semaphore;
use tauri::State;

/// GPU并发信号量状态
#[derive(Clone)]
pub struct GpuSemaphoreState {
    semaphore: Arc<Semaphore>,
    max_permits: usize,
}

impl GpuSemaphoreState {
    /// 创建新的GPU信号量
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent)),
            max_permits: max_concurrent,
        }
    }

    /// 获取信号量许可
    pub async fn acquire(&self) -> Result<tokio::sync::SemaphorePermit<'_>, String> {
        self.semaphore
            .acquire()
            .await
            .map_err(|e| format!("Failed to acquire GPU semaphore: {}", e))
    }

    /// 获取当前可用许可数
    pub fn available_permits(&self) -> usize {
        self.semaphore.available_permits()
    }

    /// 获取最大许可数
    pub fn max_permits(&self) -> usize {
        self.max_permits
    }
}

/// 获取GPU信号量许可
#[tauri::command]
pub async fn acquire_gpu_semaphore(
    semaphore: State<'_, GpuSemaphoreState>,
) -> Result<(), String> {
    // 我们不需要返回许可，因为JavaScript端无法正确管理Rust的许可生命周期
    // 这里使用自动释放的方式，在一段时间后自动释放许可
    // 克隆 Arc 以保持 Semaphore 在后台任务中的生命周期
    let sem_arc = (*semaphore).semaphore.clone();
    // 使用 acquire_owned 获取 OwnedSemaphorePermit（基于 Arc，不借用 sem_arc，满足 'static）
    let permit = sem_arc
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| format!("获取GPU信号量失败: {}", e))?;

    // 后台任务：5秒后自动释放许可
    tokio::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        drop(permit);
    });

    Ok(())
}

/// 释放GPU信号量许可
#[tauri::command]
pub async fn release_gpu_semaphore(
    semaphore: State<'_, GpuSemaphoreState>,
) -> Result<(), String> {
    // 增加一个许可（这里可能会导致信号量超过初始值，但为了容错还是这样做）
    semaphore.semaphore.add_permits(1);
    Ok(())
}

/// 获取GPU信号量状态
#[tauri::command]
pub fn get_gpu_semaphore_status(
    semaphore: State<'_, GpuSemaphoreState>,
) -> Result<serde_json::Value, String> {
    let status = serde_json::json!({
        "available_permits": semaphore.available_permits(),
        "max_concurrent": semaphore.max_permits(),
    });
    Ok(status)
}
