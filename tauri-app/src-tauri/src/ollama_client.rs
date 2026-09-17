// Ollama HTTP API 客户端
// 通过 REST 接口调用本地 Ollama 服务：模型列表、流式对话（NDJSON 逐行解析）
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

/// 对话消息（与 Ollama /api/chat 的 messages 结构一致）
#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// /api/chat 请求体
#[derive(Debug, Clone, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<OllamaOptions>,
}

/// 生成参数（映射到 Ollama options 字段）
#[derive(Debug, Clone, Serialize)]
pub struct OllamaOptions {
    #[serde(rename = "num_predict")]
    pub num_predict: i64,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: i64,
    #[serde(rename = "repeat_penalty")]
    pub repeat_penalty: f32,
}

#[derive(Debug, Clone)]
pub struct OllamaClient {
    client: Client,
    base_url: String,
}

impl OllamaClient {
    pub fn new(port: u16) -> Self {
        Self {
            client: Client::new(),
            base_url: format!("http://127.0.0.1:{}", port),
        }
    }

    /// 探测服务是否就绪（限时）
    pub async fn is_server_ready(&self, timeout: Duration) -> bool {
        tokio::time::timeout(timeout, self.list_models())
            .await
            .is_ok()
    }

    /// 轮询等待服务就绪
    pub async fn wait_ready(&self, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        while tokio::time::Instant::now() < deadline {
            if self.is_server_ready(Duration::from_millis(500)).await {
                return true;
            }
            sleep(Duration::from_millis(500)).await;
        }
        self.is_server_ready(Duration::from_millis(500)).await
    }

    /// 获取已安装模型列表（/api/tags）
    pub async fn list_models(&self) -> Result<Vec<String>, String> {
        #[derive(Deserialize)]
        struct ModelsResp {
            models: Vec<ModelInfo>,
        }
        #[derive(Deserialize)]
        struct ModelInfo {
            name: String,
        }

        let resp = self
            .client
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await
            .map_err(|e| format!("连接 Ollama 失败: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("Ollama API 错误: {}", resp.status()));
        }
        let json: ModelsResp = resp
            .json()
            .await
            .map_err(|e| format!("解析模型列表失败: {}", e))?;
        Ok(json.models.into_iter().map(|m| m.name).collect())
    }

    /// 流式对话：逐段调用回调返回增量内容，返回完整回答文本
    pub async fn chat_stream<F>(
        &self,
        request: &ChatRequest,
        mut on_content: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        let url = format!("{}/api/chat", self.base_url);
        let response = self
            .client
            .post(&url)
            .json(request)
            .send()
            .await
            .map_err(|e| format!("请求 Ollama 失败: {}", e))?;
        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(format!("Ollama API 错误 {}: {}", status, text));
        }

        let mut stream = response.bytes_stream();
        let mut buffer: Vec<u8> = Vec::new();
        let mut full_text = String::new();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("读取 Ollama 流失败: {}", e))?;
            buffer.extend_from_slice(&chunk);

            // 按行解析 NDJSON
            while let Some(pos) = buffer.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = buffer.drain(..=pos).collect();
                let line_str = String::from_utf8_lossy(&line);
                let line_str = line_str.trim();
                if line_str.is_empty() {
                    continue;
                }

                let value: serde_json::Value = serde_json::from_str(line_str)
                    .map_err(|e| format!("解析 Ollama 响应行失败: {}", e))?;

                // 错误字段
                if let Some(err) = value.get("error").and_then(|e| e.as_str()) {
                    return Err(err.to_string());
                }

                // 增量内容
                if let Some(content) = value
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                {
                    if !content.is_empty() {
                        full_text.push_str(content);
                        on_content(content);
                    }
                }

                // 流结束
                if value.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                    return Ok(full_text);
                }
            }
        }

        Ok(full_text)
    }
}