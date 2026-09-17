\# Tauri + Ollama Sidecar 离线问答助手完整实施方案



> \*\*核心目标\*\*：打造免费、开源、完全离线、跨平台的桌面 AI 问答应用。

> \*\*技术栈\*\*：Tauri v2 + Rust + Vanilla TypeScript + Ollama (Sidecar)



\---



\## 一、 环境准备



1\. \*\*安装 Node.js\*\* (v18+)：https://nodejs.org/

2\. \*\*安装 Rust\*\*：`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`

3\. \*\*安装 Tauri CLI\*\*：`cargo install tauri-cli`

4\. \*\*下载 Ollama 二进制文件\*\*（放入项目 `src-tauri/bin/` 目录）：

&#x20;  - \*\*Windows\*\*: 下载 `ollama.exe` (https://ollama.com/download/OllamaSetup.exe 提取或直接下载 CLI)

&#x20;  - \*\*macOS\*\*: `curl -L https://ollama.com/download/ollama-darwin -o src-tauri/bin/ollama \&\& chmod +x src-tauri/bin/ollama`

&#x20;  - \*\*Linux\*\*: `curl -L https://ollama.com/download/ollama-linux-amd64 -o src-tauri/bin/ollama \&\& chmod +x src-tauri/bin/ollama`



\---



\## 二、 项目初始化与配置



\### 1. 创建项目

```bash

npm create tauri-app@latest qa-assistant

\# 提示选择时：Vanilla + TypeScript

cd qa-assistant

npm install

2\. 配置 src-tauri/tauri.conf.json

{

&#x20; "$schema": "https://schema.tauri.app/config/2",

&#x20; "productName": "QA-Assistant",

&#x20; "version": "1.0.0",

&#x20; "identifier": "com.qa.assistant",

&#x20; "build": {

&#x20;   "beforeDevCommand": "npm run dev",

&#x20;   "beforeBuildCommand": "npm run build",

&#x20;   "devUrl": "http://localhost:1420",

&#x20;   "frontendDist": "../dist"

&#x20; },

&#x20; "app": {

&#x20;   "windows": \[{ "title": "离线智能问答助手", "width": 1000, "height": 700 }],

&#x20;   "security": {

&#x20;     "csp": null

&#x20;   }

&#x20; },

&#x20; "bundle": {

&#x20;   "active": true,

&#x20;   "targets": "all",

&#x20;   "resources": \["bin/ollama", "bin/ollama.exe"],

&#x20;   "icon": \["icons/32x32.png", "icons/128x128.png", "icons/icon.icns", "icons/icon.ico"]

&#x20; }

}

3\. 配置 src-tauri/Cargo.toml

\[package]

name = "qa-assistant"

version = "1.0.0"

edition = "2021"



\[build-dependencies]

tauri-build = { version = "2", features = \[] }



\[dependencies]

tauri = { version = "2", features = \[] }

serde = { version = "1", features = \["derive"] }

serde\_json = "1"

reqwest = { version = "0.12", features = \["json", "stream"] }

tokio = { version = "1", features = \["full"] }

futures = "0.3"

thiserror = "1"



\[features]

default = \["custom-protocol"]

custom-protocol = \["tauri/custom-protocol"]

三、 Rust 后端核心代码

1\. src-tauri/src/ollama.rs (Sidecar 进程管理)

use std::process::{Child, Command, Stdio};

use std::sync::Arc;

use tokio::sync::Mutex;

use thiserror::Error;



\#\[derive(Error, Debug)]

pub enum OllamaError {

&#x20;   #\[error("Failed to start Ollama: {0}")]

&#x20;   StartFailed(String),

}



pub struct OllamaSidecar {

&#x20;   child: Arc<Mutex<Option<Child>>>,

&#x20;   port: u16,

}



impl OllamaSidecar {

&#x20;   pub fn new(port: u16) -> Self {

&#x20;       Self { child: Arc::new(Mutex::new(None)), port }

&#x20;   }



&#x20;   pub async fn start(\&self) -> Result<(), OllamaError> {

&#x20;       let mut child\_opt = self.child.lock().await;

&#x20;       if child\_opt.is\_some() { return Ok(()); }



&#x20;       let bin\_path = if cfg!(target\_os = "windows") { "bin/ollama.exe" } else { "bin/ollama" };

&#x20;       

&#x20;       let child = Command::new(bin\_path)

&#x20;           .arg("serve")

&#x20;           .env("OLLAMA\_HOST", format!("127.0.0.1:{}", self.port))

&#x20;           .stdout(Stdio::null())

&#x20;           .stderr(Stdio::null())

&#x20;           .spawn()

&#x20;           .map\_err(|e| OllamaError::StartFailed(e.to\_string()))?;



&#x20;       \*child\_opt = Some(child);

&#x20;       tokio::time::sleep(tokio::time::Duration::from\_secs(2)).await; // 等待启动

&#x20;       Ok(())

&#x20;   }



&#x20;   pub async fn stop(\&self) {

&#x20;       let mut child\_opt = self.child.lock().await;

&#x20;       if let Some(mut child) = child\_opt.take() {

&#x20;           let \_ = child.kill();

&#x20;       }

&#x20;   }

}



impl Drop for OllamaSidecar {

&#x20;   fn drop(\&mut self) {

&#x20;       // 生产环境建议使用 tokio runtime 优雅关闭

&#x20;   }

}

2\. src-tauri/src/ollama\_client.rs (API 客户端)

use reqwest::Client;

use serde::{Deserialize, Serialize};

use futures::StreamExt;



\#\[derive(Debug, Serialize)]

pub struct ChatRequest {

&#x20;   pub model: String,

&#x20;   pub messages: Vec<Message>,

&#x20;   pub stream: bool,

}



\#\[derive(Debug, Serialize, Deserialize, Clone)]

pub struct Message {

&#x20;   pub role: String,

&#x20;   pub content: String,

}



\#\[derive(Debug, Deserialize)]

pub struct ChatResponse {

&#x20;   pub message: Message,

&#x20;   pub done: bool,

}



pub struct OllamaClient {

&#x20;   client: Client,

&#x20;   base\_url: String,

}



impl OllamaClient {

&#x20;   pub fn new(port: u16) -> Self {

&#x20;       Self {

&#x20;           client: Client::new(),

&#x20;           base\_url: format!("http://127.0.0.1:{}", port),

&#x20;       }

&#x20;   }



&#x20;   pub async fn chat(\&self, req: ChatRequest) -> Result<String, reqwest::Error> {

&#x20;       let response = self.client.post(format!("{}/api/chat", self.base\_url)).json(\&req).send().await?;

&#x20;       let json: ChatResponse = response.json().await?;

&#x20;       Ok(json.message.content)

&#x20;   }



&#x20;   pub async fn list\_models(\&self) -> Result<Vec<String>, reqwest::Error> {

&#x20;       #\[derive(Deserialize)]

&#x20;       struct ModelsResp { models: Vec<ModelInfo> }

&#x20;       #\[derive(Deserialize)]

&#x20;       struct ModelInfo { name: String }

&#x20;       

&#x20;       let resp = self.client.get(format!("{}/api/tags", self.base\_url)).send().await?;

&#x20;       let json: ModelsResp = resp.json().await?;

&#x20;       Ok(json.models.into\_iter().map(|m| m.name).collect())

&#x20;   }

}

3\. src-tauri/src/main.rs (主入口与 Tauri 命令)

\#!\[cfg\_attr(not(debug\_assertions), windows\_subsystem = "windows")]



mod ollama;

mod ollama\_client;



use ollama::OllamaSidecar;

use ollama\_client::{OllamaClient, ChatRequest, Message};

use std::sync::Arc;

use tauri::{State, Manager};



struct AppState {

&#x20;   sidecar: Arc<OllamaSidecar>,

&#x20;   client: Arc<OllamaClient>,

}



\#\[tauri::command]

async fn start\_ollama(state: State<'\_, AppState>) -> Result<(), String> {

&#x20;   state.sidecar.start().await.map\_err(|e| e.to\_string())

}



\#\[tauri::command]

async fn get\_models(state: State<'\_, AppState>) -> Result<Vec<String>, String> {

&#x20;   state.client.list\_models().await.map\_err(|e| e.to\_string())

}



\#\[tauri::command]

async fn chat(state: State<'\_, AppState>, model: String, messages: Vec<Message>) -> Result<String, String> {

&#x20;   let req = ChatRequest { model, messages, stream: false };

&#x20;   state.client.chat(req).await.map\_err(|e| e.to\_string())

}



fn main() {

&#x20;   let port = 11434;

&#x20;   let app\_state = AppState {

&#x20;       sidecar: Arc::new(OllamaSidecar::new(port)),

&#x20;       client: Arc::new(OllamaClient::new(port)),

&#x20;   };



&#x20;   tauri::Builder::default()

&#x20;       .manage(app\_state)

&#x20;       .invoke\_handler(tauri::generate\_handler!\[start\_ollama, get\_models, chat])

&#x20;       .run(tauri::generate\_context!())

&#x20;       .expect("error while running tauri application");

}

四、 前端核心代码

1\. src/index.html

<!DOCTYPE html>

<html lang="zh-CN">

<head>

&#x20; <meta charset="UTF-8" />

&#x20; <meta name="viewport" content="width=device-width, initial-scale=1.0" />

&#x20; <title>离线问答助手</title>

&#x20; <style>

&#x20;   body { font-family: system-ui, sans-serif; display: flex; flex-direction: column; height: 100vh; margin: 0; background: #f4f4f9; }

&#x20;   header { background: #2563eb; color: white; padding: 1rem; text-align: center; }

&#x20;   #chat-box { flex: 1; overflow-y: auto; padding: 1rem; display: flex; flex-direction: column; gap: 0.8rem; }

&#x20;   .msg { max-width: 80%; padding: 0.8rem; border-radius: 8px; line-height: 1.5; }

&#x20;   .msg.user { align-self: flex-end; background: #2563eb; color: white; }

&#x20;   .msg.ai { align-self: flex-start; background: #e5e7eb; color: #1f2937; }

&#x20;   .input-area { padding: 1rem; display: flex; gap: 0.5rem; background: white; border-top: 1px solid #ddd; }

&#x20;   textarea { flex: 1; padding: 0.8rem; border: 1px solid #ccc; border-radius: 6px; resize: none; }

&#x20;   button { padding: 0.8rem 1.5rem; background: #2563eb; color: white; border: none; border-radius: 6px; cursor: pointer; }

&#x20;   button:disabled { background: #93c5fd; cursor: not-allowed; }

&#x20;   #status { font-size: 0.8rem; color: #ddd; text-align: center; padding: 0.2rem; }

&#x20; </style>

</head>

<body>

&#x20; <header>

&#x20;   <h2>🤖 离线智能问答助手</h2>

&#x20;   <div id="status">正在初始化...</div>

&#x20; </header>

&#x20; 

&#x20; <div id="chat-box">

&#x20;   <div class="msg ai">你好！我是本地离线助手，请问有什么可以帮您？</div>

&#x20; </div>



&#x20; <div class="input-area">

&#x20;   <select id="model-select" style="padding: 0.8rem; border-radius: 6px;"><option>加载中...</option></select>

&#x20;   <textarea id="input" rows="2" placeholder="输入问题 (Shift+Enter 换行)"></textarea>

&#x20;   <button id="send-btn" onclick="sendMessage()">发送</button>

&#x20; </div>



&#x20; <script type="module" src="/main.ts"></script>

</body>

</html>

2\. src/main.ts

import { invoke } from "@tauri-apps/api/core";



let messages: { role: string; content: string }\[] = \[];

let isGenerating = false;



async function init() {

&#x20; try {

&#x20;   await invoke("start\_ollama");

&#x20;   document.getElementById("status")!.innerText = "✅ 本地引擎已就绪";

&#x20;   await loadModels();

&#x20; } catch (e) {

&#x20;   document.getElementById("status")!.innerText = "❌ 启动失败，请检查 bin 目录";

&#x20;   console.error(e);

&#x20; }

}



async function loadModels() {

&#x20; try {

&#x20;   const models = await invoke<string\[]>("get\_models");

&#x20;   const select = document.getElementById("model-select") as HTMLSelectElement;

&#x20;   select.innerHTML = "";

&#x20;   if (models.length === 0) {

&#x20;     select.innerHTML = "<option>暂无模型 (请先在终端运行: ollama pull qwen2.5:7b)</option>";

&#x20;   } else {

&#x20;     models.forEach(m => {

&#x20;       const opt = document.createElement("option");

&#x20;       opt.value = m; opt.innerText = m;

&#x20;       select.appendChild(opt);

&#x20;     });

&#x20;   }

&#x20; } catch (e) { console.error("获取模型失败", e); }

}



async function sendMessage() {

&#x20; const input = document.getElementById("input") as HTMLTextAreaElement;

&#x20; const model = (document.getElementById("model-select") as HTMLSelectElement).value;

&#x20; const text = input.value.trim();

&#x20; 

&#x20; if (!text || isGenerating || !model) return;

&#x20; 

&#x20; messages.push({ role: "user", content: text });

&#x20; appendMessage("user", text);

&#x20; input.value = "";

&#x20; isGenerating = true;

&#x20; document.getElementById("send-btn")!.disabled = true;

&#x20; appendMessage("ai", "思考中...");



&#x20; try {

&#x20;   const reply = await invoke<string>("chat", { model, messages });

&#x20;   // 移除"思考中"

&#x20;   const chatBox = document.getElementById("chat-box")!;

&#x20;   chatBox.lastElementChild?.remove();

&#x20;   

&#x20;   messages.push({ role: "assistant", content: reply });

&#x20;   appendMessage("ai", reply);

&#x20; } catch (e) {

&#x20;   const chatBox = document.getElementById("chat-box")!;

&#x20;   chatBox.lastElementChild!.textContent = "❌ 请求失败，请确保已下载模型 (如: ollama pull qwen2.5:7b)";

&#x20; } finally {

&#x20;   isGenerating = false;

&#x20;   document.getElementById("send-btn")!.disabled = false;

&#x20; }

}



function appendMessage(role: string, text: string) {

&#x20; const div = document.createElement("div");

&#x20; div.className = `msg ${role}`;

&#x20; div.innerText = text;

&#x20; const box = document.getElementById("chat-box")!;

&#x20; box.appendChild(div);

&#x20; box.scrollTop = box.scrollHeight;

}



document.getElementById("input")!.addEventListener("keydown", (e) => {

&#x20; if (e.key === "Enter" \&\& !e.shiftKey) { e.preventDefault(); sendMessage(); }

});



init();



