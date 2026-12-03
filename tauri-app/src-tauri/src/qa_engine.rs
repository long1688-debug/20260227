// QA 问答引擎 + NLLB 字幕翻译模块
// 问答：TinyLlama-1.1B GGUF 本地推理（llama-cpp-python 长驻子进程 + 流式 token）
// 翻译：Python NLLB-200-distilled-600M (CTranslate2 int8)，长驻子进程 + stdin/stdout JSON

use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;

// 内嵌 Python 脚本（避免打包后路径问题）
const TRANSLATE_PY_SCRIPT: &str = include_str!("../resources/nllb_translate_service.py");
const TINYLLAMA_PY_SCRIPT: &str = include_str!("../resources/tinyllama_service.py");

// 全局长驻进程（避免每次调用重新加载模型）
lazy_static::lazy_static! {
    static ref TRANSLATOR: std::sync::Mutex<Option<TranslatorProcess>> =
        std::sync::Mutex::new(None);
    static ref LLAMA: std::sync::Mutex<Option<LlamaProcess>> =
        std::sync::Mutex::new(None);
}

/// Python 推理子进程（TinyLlama GGUF）
struct LlamaProcess {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
}

impl Drop for LlamaProcess {
    fn drop(&mut self) {
        use std::io::Write;
        let _ = writeln!(self.stdin, r#"{{"cmd":"shutdown"}}"#);
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

/// Python 翻译子进程
struct TranslatorProcess {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
}

impl Drop for TranslatorProcess {
    fn drop(&mut self) {
        use std::io::Write;
        let _ = writeln!(self.stdin, r#"{{"cmd":"shutdown"}}"#);
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

// 问答引擎状态
pub struct QaEngineState {
    pub is_loaded: bool,
    pub model_name: String,
}

impl QaEngineState {
    pub fn new() -> Self {
        Self {
            is_loaded: true, // 知识库模式始终可用
            model_name: "知识库模式".to_string(),
        }
    }
}

// 响应结构
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct QaResponse {
    pub success: bool,
    pub answer: String,
    pub error: Option<String>,
}

// 请求结构
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct QaQueryRequest {
    pub question: String,
}

// 翻译请求（实时字幕使用：{ text, target_lang }，source_lang 可选）
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct QaTranslateRequest {
    pub text: String,
    pub target_lang: String,
    #[serde(default)]
    pub source_lang: Option<String>,
}

// 系统提示词
const SYSTEM_PROMPT: &str = "你是实训教学系统的 AI 教学助手，使用简体中文回答教师提出的教学相关问题。\n\n回答规则：\n1. 必须使用简体中文回答，不得使用繁体中文；\n2. 直接给出答案，先说结论，再简要解释；\n3. 语言简洁精炼、准确，能少说就少说，答完即止；\n4. 严禁寒暄、口头语、开场白、结尾客套话，不要重复用户的问题；\n5. 只回答用户问的内容，不展开用户没有问的细节；\n6. 不确定的知识明确说明，不编造。";

// ---------------------------------------------------------------------------
// 翻译子进程管理
// ---------------------------------------------------------------------------

/// 取得 Python 解释器名（Windows 优先 python）
fn python_cmd() -> &'static str {
    #[cfg(windows)]
    {
        "python"
    }
    #[cfg(not(windows))]
    {
        "python3"
    }
}

/// 把内嵌脚本写到应用数据目录（只写一次）
fn write_script(app: &AppHandle, name: &str, content: &str) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("创建应用数据目录失败: {}", e))?;
    let script = dir.join(name);
    let needs_write = match std::fs::read_to_string(&script) {
        Ok(existing) => existing != content,
        Err(_) => true,
    };
    if needs_write {
        std::fs::write(&script, content)
            .map_err(|e| format!("写入脚本 {} 失败: {}", name, e))?;
    }
    Ok(script)
}

fn ensure_script(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    write_script(app, "nllb_translate_service.py", TRANSLATE_PY_SCRIPT)
}

fn ensure_llama_script(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    write_script(app, "tinyllama_service.py", TINYLLAMA_PY_SCRIPT)
}

/// GGUF 模型路径：优先内嵌 models 目录，回退 app_data_dir
fn resolve_model_path(app: &AppHandle) -> String {
    let candidates = [
        // 开发/打包内嵌模型
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("models")
            .join("TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"),
        // 应用数据目录（用户可放置模型）
        app.path()
            .app_data_dir()
            .map(|d| d.join("models").join("TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"))
            .unwrap_or_default(),
    ];
    for p in &candidates {
        if p.is_file() {
            return p.to_string_lossy().to_string();
        }
    }
    candidates[0].to_string_lossy().to_string()
}

/// 获取（或启动）TinyLlama 推理子进程
fn get_or_spawn_llama(app: &AppHandle) -> Result<(), String> {
    let mut guard = LLAMA
        .lock()
        .map_err(|e| format!("推理进程锁已损坏: {}", e))?;
    if guard.is_some() {
        return Ok(());
    }
    let script = ensure_llama_script(app)?;
    use std::process::{Command, Stdio};
    let mut child = Command::new(python_cmd())
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 TinyLlama 进程失败（请确认已安装 Python）: {}", e))?;
    let stdin = child.stdin.take().ok_or("TinyLlama stdin 不可用")?;
    let stdout = child.stdout.take().ok_or("TinyLlama stdout 不可用")?;
    *guard = Some(LlamaProcess {
        child,
        stdin,
        stdout: std::io::BufReader::new(stdout),
    });
    println!("[QA Engine] TinyLlama 推理进程已启动");
    Ok(())
}

/// 从子进程 stdout 读一行并容错转 String。
/// llama.cpp 的 C++ 层会向 stdout 打印非 UTF-8 日志，read_line 会因非法字节报错，
/// 因此改用按字节读取 + from_utf8_lossy，配合调用方跳过非 JSON 行。
fn read_line_lossy(proc: &mut LlamaProcess) -> Result<String, String> {
    use std::io::Read;
    let mut buf = Vec::new();
    loop {
        let mut one = [0u8; 1];
        match proc.stdout.read(&mut one) {
            Ok(0) => break,
            Ok(_) => {
                buf.push(one[0]);
                if one[0] == b'\n' { break; }
            }
            Err(e) => return Err(format!("读取推理进程输出失败: {}", e)),
        }
    }
    Ok(String::from_utf8_lossy(&buf).trim().to_string())
}

/// 向 TinyLlama 进程发送命令并读取一行响应（同步，调用方须在 spawn_blocking 中）
fn llama_call(app: &AppHandle, request: serde_json::Value) -> Result<QaResponse, String> {
    get_or_spawn_llama(app)?;
    let mut guard = LLAMA.lock().map_err(|e| format!("推理进程锁已损坏: {}", e))?;
    let proc = guard.as_mut().ok_or("推理进程不可用")?;
    use std::io::Write;
    let line = serde_json::to_string(&request).map_err(|e| e.to_string())?;
    writeln!(proc.stdin, "{}", line).map_err(|e| format!("写入推理进程失败: {}", e))?;
    proc.stdin.flush().map_err(|e| e.to_string())?;
    // llama.cpp 的 C++ 日志会混入 stdout，逐行跳过直到拿到合法 JSON
    let resp: serde_json::Value = loop {
        let line = read_line_lossy(proc)?;
        if line.is_empty() {
            *guard = None;
            return Err("推理进程无响应（请检查 Python 依赖与模型文件）".to_string());
        }
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
            if v.get("success").is_some() || v.get("type").is_some() {
                break v;
            }
        }
        println!("[QA Engine] 忽略推理进程非协议输出: {}", &line[..line.len().min(120)]);
    };
    Ok(QaResponse {
        success: resp.get("success").and_then(|v| v.as_bool()).unwrap_or(false),
        answer: resp.get("answer").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        error: resp.get("error").and_then(|v| v.as_str()).map(|s| s.to_string()),
    })
}

/// 流式推理：逐 token emit 到前端，最后 emit done
fn llama_stream(app: &AppHandle, question: String) -> Result<QaResponse, String> {
    get_or_spawn_llama(app)?;
    let mut guard = LLAMA.lock().map_err(|e| format!("推理进程锁已损坏: {}", e))?;
    let proc = guard.as_mut().ok_or("推理进程不可用")?;
    use std::io::Write;
    let req = serde_json::json!({"cmd": "query_stream", "question": question});
    writeln!(proc.stdin, "{}", req).map_err(|e| e.to_string())?;
    proc.stdin.flush().map_err(|e| e.to_string())?;

    let mut full = String::new();
    loop {
        let line = read_line_lossy(proc)?;
        if line.is_empty() {
            *guard = None;
            return Err("推理进程提前退出".to_string());
        }
        let msg: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue, // 跳过 llama.cpp 混入的非协议输出
        };
        match msg.get("type").and_then(|v| v.as_str()) {
            Some("token") => {
                let t = msg.get("text").and_then(|v| v.as_str()).unwrap_or("");
                full.push_str(t);
                let _ = app.emit("qa-stream-token", serde_json::json!({"partial_text": full}));
            }
            Some("done") => {
                let answer = msg.get("answer").and_then(|v| v.as_str()).unwrap_or(&full).to_string();
                let _ = app.emit("qa-stream-done", serde_json::json!({"partial_text": answer}));
                return Ok(QaResponse { success: true, answer, error: None });
            }
            Some("error") => {
                let err = msg.get("error").and_then(|v| v.as_str()).unwrap_or("未知错误").to_string();
                return Ok(QaResponse { success: false, answer: String::new(), error: Some(err) });
            }
            _ => {}
        }
    }
}

/// 获取（或启动）翻译子进程
fn get_or_spawn_translator(app: &AppHandle) -> Result<(), String> {
    let mut guard = TRANSLATOR
        .lock()
        .map_err(|e| format!("翻译进程锁已损坏: {}", e))?;
    if guard.is_some() {
        return Ok(());
    }

    let script = ensure_script(app)?;
    use std::process::{Command, Stdio};
    let mut child = Command::new(python_cmd())
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 Python 翻译进程失败（请确认已安装 Python）: {}", e))?;

    let stdin = child.stdin.take().ok_or("翻译进程 stdin 不可用")?;
    let stdout = child.stdout.take().ok_or("翻译进程 stdout 不可用")?;
    *guard = Some(TranslatorProcess {
        child,
        stdin,
        stdout: std::io::BufReader::new(stdout),
    });
    println!("[QA Engine] NLLB 翻译进程已启动");
    Ok(())
}

/// 向翻译进程发送一条命令并读取响应（同步，调用方须在 spawn_blocking 中）
fn translator_call(app: &AppHandle, request: serde_json::Value) -> Result<QaResponse, String> {
    get_or_spawn_translator(app)?;

    let mut guard = TRANSLATOR
        .lock()
        .map_err(|e| format!("翻译进程锁已损坏: {}", e))?;
    let proc = guard.as_mut().ok_or("翻译进程不可用")?;

    use std::io::Write;
    let line = serde_json::to_string(&request)
        .map_err(|e| format!("序列化翻译请求失败: {}", e))?;
    writeln!(proc.stdin, "{}", line)
        .map_err(|e| format!("写入翻译进程失败: {}", e))?;
    proc.stdin
        .flush()
        .map_err(|e| format!("刷新翻译进程输入失败: {}", e))?;

    let mut buf = Vec::new();
    use std::io::Read;
    loop {
        let mut one = [0u8; 1];
        match proc.stdout.read(&mut one) {
            Ok(0) => break,
            Ok(_) => {
                buf.push(one[0]);
                if one[0] == b'\n' { break; }
            }
            Err(e) => return Err(format!("读取翻译结果失败: {}", e)),
        }
    }
    let response = String::from_utf8_lossy(&buf).trim().to_string();
    if response.is_empty() {
        // 进程可能已退出：丢弃并报明确错误，下次调用会重新拉起
        *guard = None;
        return Err("翻译进程无响应（可能缺少依赖或模型，请先下载模型）".to_string());
    }

    let resp: serde_json::Value = serde_json::from_str(response.trim())
        .map_err(|e| format!("解析翻译结果失败: {} / {}", e, response.trim()))?;
    Ok(QaResponse {
        success: resp.get("success").and_then(|v| v.as_bool()).unwrap_or(false),
        answer: resp
            .get("answer")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        error: resp
            .get("error")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
    })
}

/// 彻底停止翻译进程（供模型下载后重启使用）
fn stop_translator() {
    if let Ok(mut guard) = TRANSLATOR.lock() {
        *guard = None;
    }
}

// ---------------------------------------------------------------------------
// Tauri 命令
// ---------------------------------------------------------------------------

/// 加载 TinyLlama GGUF 模型（真正加载，失败时返回错误让前端回退知识库）
#[tauri::command]
pub async fn qa_load_model(
    app: AppHandle,
    state: State<'_, Arc<Mutex<QaEngineState>>>,
) -> Result<QaResponse, String> {
    let model_path = resolve_model_path(&app);
    println!("[QA Engine] TinyLlama 模型路径: {}", model_path);
    let result = tauri::async_runtime::spawn_blocking(move || {
        llama_call(&app, serde_json::json!({"cmd": "load", "model_path": model_path}))
    })
    .await
    .unwrap_or_else(|e| Err(format!("模型加载线程失败: {}", e)))?;

    if result.success {
        let mut engine = state.lock().await;
        engine.is_loaded = true;
        engine.model_name = "TinyLlama-1.1B-Chat Q4_K_M".to_string();
    }
    Ok(result)
}

/// TinyLlama 问答（流式：逐 token emit qa-stream-token / qa-stream-done）
#[tauri::command]
pub async fn qa_query(
    app: AppHandle,
    _state: State<'_, Arc<Mutex<QaEngineState>>>,
    request: QaQueryRequest,
) -> Result<QaResponse, String> {
    let question = request.question.trim().to_string();
    if question.is_empty() {
        return Ok(QaResponse {
            success: false,
            answer: String::new(),
            error: Some("问题不能为空".to_string()),
        });
    }
    println!("[QA Engine] TinyLlama 推理: {}", question);
    let retry_question = question.clone();
    let stream_app = app.clone();
    let mut resp = tauri::async_runtime::spawn_blocking(move || llama_stream(&stream_app, question))
        .await
        .unwrap_or_else(|e| Err(format!("推理线程失败: {}", e)))?;

    // 1.1B 小模型容易陷入复读/自我拆解（"拆分成…再拆分成…"）。
    // 检测到后先用更严格的参数重试一次，重试仍退化才拦截。
    const DEGENERATE_THRESHOLD: usize = 16;
    if resp.success {
        let repeat_len = degenerate_repeat_len(&resp.answer);
        if repeat_len >= DEGENERATE_THRESHOLD {
            println!(
                "[QA Engine] 检测到退化输出（重复 {} 字），尝试严格模式重试",
                repeat_len
            );
            let preview: String = resp.answer.chars().take(120).collect();
            println!("[QA Engine] 退化输出片段: {}", preview);

            let retry_app = app.clone();
            let retry_prompt =
                format!("{}（请用不超过三句话、分点回答，禁止重复语句）", retry_question);
            let retry = tauri::async_runtime::spawn_blocking(move || {
                llama_call(
                    &retry_app,
                    serde_json::json!({
                        "cmd": "query",
                        "question": retry_prompt,
                        "strict": true
                    }),
                )
            })
            .await
            .unwrap_or_else(|e| Err(format!("重试线程失败: {}", e)));

            let mut accepted = false;
            if let Ok(retry_resp) = retry {
                if retry_resp.success && !retry_resp.answer.trim().is_empty() {
                    let retry_repeat = degenerate_repeat_len(&retry_resp.answer);
                    if retry_repeat < DEGENERATE_THRESHOLD {
                        println!("[QA Engine] 严格模式重试成功，采用重试结果");
                        resp.answer = retry_resp.answer;
                        accepted = true;
                    }
                }
            }

            if !accepted {
                println!("[QA Engine] 重试仍为退化输出，已拦截");
                resp.success = false;
                resp.answer.clear();
                resp.error = Some("模型输出质量不佳（重复），已拦截".to_string());
            }
        }
    }

    // 小模型偶发忽略中文约束直接输出英文：用本地 NLLB 翻译兜底，保证默认简体中文
    if resp.success && needs_chinese_fallback(&resp.answer) {
        let english = resp.answer.clone();
        let translate_app = app.clone();
        let translated = tauri::async_runtime::spawn_blocking(move || {
            translate_to_chinese(&translate_app, &english)
        })
        .await
        .unwrap_or(None);
        if let Some(zh) = translated {
            resp.answer = zh;
        }
    }

    Ok(resp)
}

/// 判断回答是否明显为英文（需要中文兜底）
fn needs_chinese_fallback(text: &str) -> bool {
    let mut cjk = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code)
            || (0x3400..=0x4DBF).contains(&code)
            || (0xF900..=0xFAFF).contains(&code)
        {
            cjk += 1;
        } else if ch.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    latin > 40 && cjk * 6 < latin
}

/// 计算回答中最长的"原样重复片段"长度（小模型复读时该值会很大）。
/// 正常回答极少出现 16 字以上的整段重复，调用方据此判断退化输出。
fn degenerate_repeat_len(text: &str) -> usize {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.len() < 80 {
        return 0;
    }
    // 限制参与计算的字符数，避免超长输出带来 O(n²) 开销
    let n = chars.len().min(1500);

    let mut prev = vec![0usize; n + 1];
    let mut cur = vec![0usize; n + 1];
    let mut longest = 0usize;

    for i in 1..=n {
        for j in 1..=n {
            if i == j {
                cur[j] = 0;
                continue;
            }
            if chars[i - 1] == chars[j - 1] {
                cur[j] = prev[j - 1] + 1;
                if cur[j] > longest {
                    longest = cur[j];
                }
            } else {
                cur[j] = 0;
            }
        }
        std::mem::swap(&mut prev, &mut cur);
    }

    longest
}

/// 用本地 NLLB 翻译服务把英文答案转成简体中文（best-effort，失败则保留原文）
fn translate_to_chinese(app: &AppHandle, text: &str) -> Option<String> {
    let payload = serde_json::json!({
        "cmd": "translate",
        "text": text,
        "target_lang": "简体中文",
    });
    match translator_call(app, payload) {
        Ok(resp) if resp.success => {
            let zh = resp.answer.trim().to_string();
            if zh.is_empty() {
                println!("[QA Engine] 中文兜底翻译返回空结果");
                None
            } else {
                println!("[QA Engine] 英文回答已转为简体中文");
                Some(zh)
            }
        }
        Ok(resp) => {
            println!("[QA Engine] 中文兜底翻译失败: {:?}", resp.error);
            translate_with_llama(app, text)
        }
        Err(e) => {
            println!("[QA Engine] 中文兜底翻译异常: {}", e);
            translate_with_llama(app, text)
        }
    }
}

/// NLLB 不可用（如缺少 ctranslate2/sentencepiece 等 Python 依赖）时，
/// 用已经加载好的 TinyLlama 做一次翻译兜底，避免英文回答直接透给用户。
fn translate_with_llama(app: &AppHandle, text: &str) -> Option<String> {
    let prompt = format!(
        "把下面这段英文翻译成简体中文，只输出译文，不要解释、不要加引号：\n\n{}",
        text
    );
    match llama_call(app, serde_json::json!({"cmd": "query", "question": prompt})) {
        Ok(resp) if resp.success => {
            let zh = resp.answer.trim().to_string();
            if zh.is_empty() {
                println!("[QA Engine] TinyLlama 翻译返回空结果，保留英文原文");
                None
            } else {
                println!("[QA Engine] 已用 TinyLlama 将英文回答翻译为中文");
                Some(zh)
            }
        }
        Ok(resp) => {
            println!("[QA Engine] TinyLlama 翻译失败: {:?}", resp.error);
            None
        }
        Err(e) => {
            println!("[QA Engine] TinyLlama 翻译异常: {}", e);
            None
        }
    }
}

/// 查询 TinyLlama 状态（模型/依赖是否就绪）
#[tauri::command]
pub async fn qa_model_status(app: AppHandle) -> Result<QaResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        llama_call(&app, serde_json::json!({"cmd": "status"}))
    })
    .await
    .unwrap_or_else(|e| Err(format!("状态查询线程失败: {}", e)))
}

/// 字幕翻译（前端 useRealtimeSubtitle.js 调用）
#[tauri::command]
pub async fn qa_translate(
    app: AppHandle,
    _state: State<'_, Arc<Mutex<QaEngineState>>>,
    request: QaTranslateRequest,
) -> Result<QaResponse, String> {
    let text = request.text.trim().to_string();
    if text.is_empty() {
        return Ok(QaResponse {
            success: false,
            answer: String::new(),
            error: Some("待翻译文本为空".to_string()),
        });
    }
    let target = request.target_lang;
    let source = request.source_lang;
    println!("[QA Engine] 翻译请求: {} -> {}", text, target);

    // 同步进程 IO 放到阻塞线程池，避免卡住 Tauri 异步运行时
    tauri::async_runtime::spawn_blocking(move || {
        let mut payload = serde_json::json!({
            "cmd": "translate",
            "text": text,
            "target_lang": target,
        });
        if let Some(s) = source {
            payload["source_lang"] = serde_json::Value::String(s);
        }
        translator_call(&app, payload)
    })
    .await
    .unwrap_or_else(|e| Err(format!("翻译线程执行失败: {}", e)))
}

/// 查询翻译模型/依赖状态（前端可用来提示是否下载）
#[tauri::command]
pub async fn qa_translate_status(app: AppHandle) -> Result<QaResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        translator_call(&app, serde_json::json!({ "cmd": "status" }))
    })
    .await
    .unwrap_or_else(|e| Err(format!("状态查询线程失败: {}", e)))
}

/// 下载 NLLB 模型并转换为 CT2 int8（耗时较长，在阻塞线程执行）
#[tauri::command]
pub async fn qa_translate_download_model(app: AppHandle) -> Result<QaResponse, String> {
    stop_translator();
    tauri::async_runtime::spawn_blocking(move || {
        let script = ensure_script(&app)?;
        let output = std::process::Command::new(python_cmd())
            .arg(&script)
            .arg("download")
            .output()
            .map_err(|e| format!("执行模型下载失败: {}", e))?;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        if !output.status.success() {
            return Ok(QaResponse {
                success: false,
                answer: String::new(),
                error: Some(format!("模型下载失败: {} {}", stdout, stderr)),
            });
        }
        let resp: serde_json::Value = serde_json::from_str(stdout.trim())
            .map_err(|e| format!("解析下载结果失败: {}", e))?;
        Ok(QaResponse {
            success: resp.get("success").and_then(|v| v.as_bool()).unwrap_or(false),
            answer: resp
                .get("model_dir")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            error: resp
                .get("error")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        })
    })
    .await
    .unwrap_or_else(|e| Err(format!("下载线程执行失败: {}", e)))
}

// 初始化问答引擎状态
pub fn init_qa_engine_state() -> Arc<Mutex<QaEngineState>> {
    Arc::new(Mutex::new(QaEngineState::new()))
}
