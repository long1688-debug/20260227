// QA 问答引擎模块 - Ollama Sidecar 方案
// 通过 Tauri sidecar 拉起本地 Ollama 服务，使用 HTTP 流式接口完成问答，
// 保留对外 Tauri 命令与前端流式事件协议不变（qa_load_model / qa_query_stream 等）
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex as TokioMutex;

use crate::ollama::OllamaSidecar;
use crate::ollama_client::{ChatRequest, Message, OllamaClient, OllamaOptions};

/// Ollama 默认服务端口
pub const OLLAMA_PORT: u16 = 11434;

// 对话消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

// 对话历史
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationHistory {
    pub messages: Vec<ChatMessage>,
    pub max_history: usize,
}

impl ConversationHistory {
    pub fn new(max_history: usize) -> Self {
        Self {
            messages: Vec::new(),
            max_history,
        }
    }

    pub fn add_message(&mut self, role: String, content: String) {
        self.messages.push(ChatMessage { role, content });
        // 保留最近的消息
        if self.messages.len() > self.max_history {
            self.messages = self.messages.split_off(self.messages.len() - self.max_history);
        }
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

// 全局问答引擎状态
pub struct QaModelState {
    pub sidecar: Arc<OllamaSidecar>,
    pub client: Arc<OllamaClient>,
    pub is_loaded: bool,
    pub model_name: String,
    pub conversation: Arc<TokioMutex<ConversationHistory>>,
    pub system_prompt: Arc<TokioMutex<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QaModelResponse {
    pub success: bool,
    pub answer: String,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QaQueryRequest {
    pub question: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SetSystemPromptRequest {
    pub prompt: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ClearHistoryRequest {}

// 初始化问答引擎状态
pub fn init_qa_model_state() -> TokioMutex<QaModelState> {
    TokioMutex::new(QaModelState {
        sidecar: Arc::new(OllamaSidecar::new(OLLAMA_PORT)),
        client: Arc::new(OllamaClient::new(OLLAMA_PORT)),
        is_loaded: false,
        model_name: String::new(),
        conversation: Arc::new(TokioMutex::new(ConversationHistory::new(10))),
        system_prompt: Arc::new(TokioMutex::new(
            concat!(
                "你是实训教学系统的 AI 教学助手，使用简体中文回答教师提出的教学相关问题。\n",
                "回答规则：\n",
                "1. 必须使用简体中文回答，不得使用繁体中文；\n",
                "2. 直接给出答案，先说结论，再简要解释；\n",
                "3. 语言简洁精炼、准确，能少说就少说，答完即止；\n",
                "4. 严禁寒暄、口头语、开场白、结尾客套话，不要重复用户的问题；\n",
                "5. 只回答用户问的内容，不展开用户没有问的细节；\n",
                "6. 不确定的知识明确说明，不编造。\n",
            )
            .to_string(),
        )),
    })
}

// TauriCommand: 启动 Ollama sidecar 并选用可用模型
#[tauri::command]
pub async fn qa_load_model(
    app_handle: AppHandle,
    state: State<'_, TokioMutex<QaModelState>>,
) -> Result<QaModelResponse, String> {
    let mut model_state = state.lock().await;

    // 已经就绪，直接返回
    if model_state.is_loaded {
        return Ok(QaModelResponse {
            success: true,
            answer: "模型已加载".to_string(),
            error: None,
        });
    }

    println!("[QA Model] 启动 Ollama sidecar...");
    if let Err(e) = model_state.sidecar.start(&app_handle).await {
        println!("[QA Model] Ollama 启动失败: {}", e);
        return Ok(QaModelResponse {
            success: false,
            answer: String::new(),
            error: Some(e),
        });
    }

    // 获取可用模型列表
    let models = match model_state.client.list_models().await {
        Ok(models) => models,
        Err(e) => {
            return Ok(QaModelResponse {
                success: false,
                answer: String::new(),
                error: Some(format!("获取模型列表失败: {}", e)),
            });
        }
    };
    println!("[QA Model] Ollama 可用模型: {:?}", models);

    // 选用模型：优先 qwen 系列，否则取第一个
    match pick_model(&models) {
        Some(name) => {
            model_state.model_name = name.clone();
            model_state.is_loaded = true;
            println!("[QA Model] 已选用模型: {}", name);
            Ok(QaModelResponse {
                success: true,
                answer: format!("模型加载成功: {}", name),
                error: None,
            })
        }
        None => Ok(QaModelResponse {
            success: false,
            answer: String::new(),
            error: Some("Ollama 中暂无模型，请先在终端执行: ollama pull qwen2.5:7b".to_string()),
        }),
    }
}

// 从模型列表中挑选默认模型：优先更高质量的模型（回答更精准），
// 其次任意 qwen 系列，最后取第一个
fn pick_model(models: &[String]) -> Option<String> {
    // 按优先级排列的候选模型（越大越精准；下载后 Ollama 重启即可自动生效）
    const PREFERENCE: &[&str] = &[
        "qwen2.5:14b",
        "qwen2.5:7b",
        "qwen2.5:3b",
        "qwen2.5:1.5b",
        "llama3.1:8b",
        "llama3.2:3b",
        "glm4:9b",
    ];
    for pref in PREFERENCE {
        if let Some(m) = models.iter().find(|name| name.eq_ignore_ascii_case(pref)) {
            return Some(m.clone());
        }
    }
    models
        .iter()
        .find(|name| name.contains("qwen"))
        .or_else(|| models.first())
        .cloned()
}

// 生成配置（映射到 Ollama options）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GenerationConfig {
    pub max_new_tokens: usize,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: usize,
    pub repetition_penalty: f32,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            max_new_tokens: 200,
            temperature: 0.2,
            top_p: 0.9,
            top_k: 40,
            repetition_penalty: 1.15,
        }
    }
}

// TauriCommand: 问答（Ollama 流式输出）
#[tauri::command]
pub async fn qa_query_stream(
    app_handle: AppHandle,
    state: State<'_, TokioMutex<QaModelState>>,
    request: QaQueryRequest,
) -> Result<QaModelResponse, String> {
    let question = request.question.clone();
    println!("[QA Model] 流式查询: {}", question);

    let model_state = state.lock().await;

    if !model_state.is_loaded {
        return Ok(QaModelResponse {
            success: false,
            answer: String::new(),
            error: Some("模型未加载".to_string()),
        });
    }

    // 提取必要组件
    let client = model_state.client.clone();
    let model_name = model_state.model_name.clone();
    let conversation_arc = model_state.conversation.clone();
    let system_prompt = model_state.system_prompt.lock().await.clone();
    drop(model_state);

    // 构建 Ollama 消息列表：系统提示 + 历史对话 + 新问题
    let mut messages = vec![Message {
        role: "system".to_string(),
        content: system_prompt,
    }];
    {
        let conversation = conversation_arc.lock().await;
        for msg in &conversation.messages {
            messages.push(Message {
                role: msg.role.clone(),
                content: msg.content.clone(),
            });
        }
    }
    messages.push(Message {
        role: "user".to_string(),
        content: question.clone(),
    });

    // 生成参数
    let gen_config = GenerationConfig::default();
    let options = OllamaOptions {
        num_predict: gen_config.max_new_tokens as i64,
        temperature: gen_config.temperature,
        top_p: gen_config.top_p,
        top_k: gen_config.top_k as i64,
        repeat_penalty: gen_config.repetition_penalty,
    };
    let chat_request = ChatRequest {
        model: model_name,
        messages,
        stream: true,
        options: Some(options),
    };

    // 流式收集增量内容并转发给前端
    let app_handle2 = app_handle.clone();
    let mut streamed_text = String::new();
    let result = client
        .chat_stream(&chat_request, |content| {
            streamed_text.push_str(content);

            let _ = app_handle2.emit(
                "qa-stream-token",
                &QaStreamEvent {
                    token: content.to_string(),
                    partial_text: streamed_text.clone(),
                    is_done: false,
                },
            );
        })
        .await;

    // 发送完成事件
    let _ = app_handle.emit(
        "qa-stream-done",
        &QaStreamEvent {
            token: String::new(),
            partial_text: streamed_text.clone(),
            is_done: true,
        },
    );

    // 失败时返回错误信息（前端会降级到本地知识库）
    if let Err(e) = result {
        println!("[QA Model] Ollama 流式请求失败: {}", e);
        return Ok(QaModelResponse {
            success: false,
            answer: String::new(),
            error: Some(e),
        });
    }

    let answer = streamed_text.trim().to_string();

    // 更新对话历史
    let mut conversation = conversation_arc.lock().await;
    conversation.add_message("user".to_string(), question);
    conversation.add_message("assistant".to_string(), answer.clone());
    drop(conversation);

    Ok(QaModelResponse {
        success: true,
        answer,
        error: None,
    })
}

// 流式输出事件
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QaStreamEvent {
    pub token: String,
    pub partial_text: String,
    pub is_done: bool,
}

// TauriCommand: 设置系统提示词
#[tauri::command]
pub async fn qa_set_system_prompt(
    state: State<'_, TokioMutex<QaModelState>>,
    request: SetSystemPromptRequest,
) -> Result<QaModelResponse, String> {
    let model_state = state.lock().await;
    let mut system_prompt = model_state.system_prompt.lock().await;
    *system_prompt = request.prompt.clone();
    drop(system_prompt);
    drop(model_state);

    println!("[QA Model] 系统提示词已更新");

    Ok(QaModelResponse {
        success: true,
        answer: "系统提示词已更新".to_string(),
        error: None,
    })
}

// TauriCommand: 清空对话历史
#[tauri::command]
pub async fn qa_clear_history(
    state: State<'_, TokioMutex<QaModelState>>,
    _request: ClearHistoryRequest,
) -> Result<QaModelResponse, String> {
    let model_state = state.lock().await;
    let mut conversation = model_state.conversation.lock().await;
    conversation.clear();
    drop(conversation);
    drop(model_state);

    println!("[QA Model] 对话历史已清空");

    Ok(QaModelResponse {
        success: true,
        answer: "对话历史已清空".to_string(),
        error: None,
    })
}

// TauriCommand: 获取对话历史
#[tauri::command]
pub async fn qa_get_history(
    state: State<'_, TokioMutex<QaModelState>>,
) -> Result<Vec<ChatMessage>, String> {
    let model_state = state.lock().await;
    let conversation = model_state.conversation.lock().await;
    let messages = conversation.messages.clone();
    drop(conversation);
    drop(model_state);
    Ok(messages)
}

// TauriCommand: 获取模型状态
#[tauri::command]
pub async fn qa_get_status(
    state: State<'_, TokioMutex<QaModelState>>,
) -> Result<QaModelResponse, String> {
    let model_state = state.lock().await;

    Ok(QaModelResponse {
        success: model_state.is_loaded,
        answer: if model_state.is_loaded {
            format!("模型已就绪: {}", model_state.model_name)
        } else {
            "模型未加载".to_string()
        },
        error: None,
    })
}
