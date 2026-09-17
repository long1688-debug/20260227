// Ollama sidecar 进程管理
// 负责定位 ollama 可执行文件、启动 serve 服务、健康检查与生命周期管理
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::Mutex as TokioMutex;

use crate::ollama_client::OllamaClient;

pub struct OllamaSidecar {
    child: Arc<TokioMutex<Option<Child>>>,
    port: u16,
}

impl OllamaSidecar {
    pub fn new(port: u16) -> Self {
        Self {
            child: Arc::new(TokioMutex::new(None)),
            port,
        }
    }

    /// 启动 Ollama serve（若目标端口已有 Ollama 服务则直接复用）
    pub async fn start(&self, app: &AppHandle) -> Result<(), String> {
        let client = OllamaClient::new(self.port);

        // 目标端口已有 Ollama 服务（用户手动启动过）→ 直接复用
        if client.is_server_ready(Duration::from_millis(400)).await {
            println!("[Ollama Sidecar] 端口 {} 已有 Ollama 服务，直接复用", self.port);
            return Ok(());
        }

        let mut child_guard = self.child.lock().await;
        if child_guard.is_some() {
            return Ok(());
        }

        // 候选可执行文件：资源目录(生产) → manifest 目录(开发) → PATH 兜底
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(path) = app
            .path()
            .resolve("bin/ollama.exe", tauri::path::BaseDirectory::Resource)
        {
            candidates.push(path);
        }
        if let Ok(path) = app
            .path()
            .resolve("bin/ollama", tauri::path::BaseDirectory::Resource)
        {
            candidates.push(path);
        }
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin/ollama.exe"));
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bin/ollama"));

        // 按候选路径逐一尝试启动
        for candidate in &candidates {
            if !candidate.exists() {
                continue;
            }
            match spawn_ollama(candidate, self.port) {
                Ok(child) => {
                    *child_guard = Some(child);
                    if client.wait_ready(Duration::from_secs(15)).await {
                        println!("[Ollama Sidecar] 服务启动成功: {}", candidate.display());
                        return Ok(());
                    }
                    // 启动超时：清理进程
                    if let Some(mut c) = child_guard.take() {
                        let _ = c.kill();
                    }
                    return Err(format!(
                        "Ollama 服务启动超时: {}，请检查 ollama 可执行文件是否完整",
                        candidate.display()
                    ));
                }
                Err(e) => {
                    println!("[Ollama Sidecar] 启动 {} 失败: {}", candidate.display(), e);
                }
            }
        }

        // 兜底：PATH 中的 ollama
        match spawn_ollama(&PathBuf::from("ollama"), self.port) {
            Ok(child) => {
                *child_guard = Some(child);
                if client.wait_ready(Duration::from_secs(15)).await {
                    println!("[Ollama Sidecar] 使用 PATH 中的 Ollama 服务启动成功");
                    return Ok(());
                }
                if let Some(mut c) = child_guard.take() {
                    let _ = c.kill();
                }
                Err("Ollama 服务启动超时（PATH 方式）".to_string())
            }
            Err(e) => Err(format!(
                "未找到 Ollama 可执行文件（候选: src-tauri/bin/ollama.exe、资源目录、PATH），\
                 请将 ollama 放入 src-tauri/bin 或安装 Ollama 后重试。错误: {}",
                e
            )),
        }
    }

    /// 停止 Ollama sidecar
    pub async fn stop(&self) {
        let mut child_guard = self.child.lock().await;
        if let Some(mut child) = child_guard.take() {
            let _ = child.kill();
            println!("[Ollama Sidecar] 服务已停止");
        }
    }
}

fn spawn_ollama(bin_path: &std::path::Path, port: u16) -> Result<Child, std::io::Error> {
    let mut cmd = Command::new(bin_path);
    cmd.arg("serve")
        .env("OLLAMA_HOST", format!("127.0.0.1:{}", port))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
}

impl Drop for OllamaSidecar {
    fn drop(&mut self) {
        // 应用退出时兜底清理子进程
        if let Ok(mut guard) = self.child.try_lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
            }
        }
    }
}