# AI 问答中文回答与输入框固定底部

## 任务要求

### 用户原始 QUERY
> 问题：1、默认使用简体中文回答问题。2、下方输入框应该是固定在最下方。

（附图：AI 问答面板，助手回复为英文；底部为输入框 + 自动播放 / 发送按钮）

### 明确调整
无

### 需求清单
- r1（must / content_quality）：AI 助手默认使用简体中文回答（用户用中文提问时不再返回英文）。
- r2（must / content_quality）：消息列表下方的输入区域固定停留在面板最底部，不随消息滚动。
- r3（ideal / content_quality）：不破坏既有功能（自动播报、发送、历史消息渲染）。

## 环境理解
- 项目：`F:\20260227\tauri-app`（Vue 3 + Element Plus + Tauri v2）；存在 `QA_ASSISTANT_GUIDE.md`，说明有 QA 助手模块。
- 截图显示助手回复全英文，提问为中文「轮胎怎么拆？」，说明模型侧未强制中文，需在请求（系统提示/参数）中约束。
- 输入框在截图底部但位于滚动内容之后，需确认其是否为 sticky/fixed 或 flex 布局底部。

## 规划及进度

### 当前计划
- [x] 定位 AI 问答组件、模型请求与系统提示位置
- [x] 在请求层强制简体中文回答（提示词强化 + 英文答案翻译兜底）
- [x] 将输入区改为固定底部布局（flex 不收缩 + 内容区底部留白归零）
- [x] 校验并重建 dist/teacher、cargo check

### 实施结果
- 中文（提示层）：`src-tauri/resources/tinyllama_service.py` 的 SYSTEM_PROMPT 改为「无论用户用什么语言提问，回答必须全部使用简体中文，严禁出现英文句子或英文单词」，并保留直接结论/简洁/不编造约束（文件经 `include_str!` 嵌入二进制，编译后由 `write_script` 覆盖 app_data 旧脚本）。
- 中文（兜底层）：`qa_engine.rs` 新增 `needs_chinese_fallback`（中文字符数 *6 < 拉丁字母数且拉丁字母 >40 判为英文）与 `translate_to_chinese`（调用 NLLB 翻译进程，target_lang=「简体中文」→ zho_Hans）；`qa_query` 在流式返回后检测，若为英文则翻译并用译文覆盖 `answer`，前端最终以该值覆盖消息内容；翻译不可用时保留原文并打日志。
- 输入框：`QaAssistantPanel.vue` 的 `.input-area` 增加 `flex: 0 0 auto`；`SidePanel.vue` 全局块新增 `.sidepanel-content-wrapper:has(> .qa-assistant-panel) { padding-bottom: 0 !important; }`，使问答面板输入区贴住面板最底部，其他面板不受影响。
- 校验：`py_compile` 通过；QaAssistantPanel、SidePanel 两个 SFC parse+compileScript 通过；`npx vite build` 1m23s 成功（`main-XNytYs9x.js`、`main-DiGepyKJ.css`），产物含 `:has(>.qa-assistant-panel)` 与 `flex:0 0 auto`；`cargo check --features role-teacher` 通过（7m34s，仅原有未使用导入警告）；期间发现并修正一处 `??` 误用（E0277）。

### 未生效原因核查（2026-11-26 13:50）
- 中文：`app_data\com.training.teaching.teacher\tinyllama_service.py`（13:47 写入）内容已是新 SYSTEM_PROMPT（含「严禁出现英文句子」），说明运行中的进程已载入新提示词，**提示词层确实生效**；回答仍为英文说明 TinyLlama-1.1B 不遵循中文约束。
- 兜底翻译失效原因：`~/.cache/training-system` 目录**为空，NLLB 翻译模型未下载**，`translate_to_chinese` 调用翻译进程直接报「NLLB 模型未下载」，因此保留英文原文。
- 输入区留白：13:45 启动的窗口加载的是「仅 padding-bottom:0」版本，左侧/顶部与 dialog 自留的 16px 仍在；本轮已改为 `.sidepanel-content-wrapper:has(> .qa-assistant-panel) { padding: 0 !important; }` 并重建，需窗口重新加载才看得到。

### 本轮新增加固（2026-11-26 13:52）
- `tinyllama_service.py` 的 `build_prompt` 增加一组中文 few-shot 示例对话（user：什么是形成性评价？→ assistant：中文回答），提升 1.1B 模型中文输出率；需重启 dev 重编后生效。
- 前端：问答面板内容区 padding 全归零（消息区与输入区自身保留内边距），`npx vite build` 2m3s 成功，产物 `main-XjSMH2QC.css` 已含 `:has(>.qa-assistant-panel){padding:0!important}`。

### 未解决项与下一步（2026-11-26 13:48 用户反馈未生效）
- 用户复测：回答仍为英文（提问「护理」，回复以 Certainly! Here are some tips… 开头），输入区下方仍有留白，两项均未生效。
- 待核查：运行中的应用 exe 是否为改后重编版本（若未重启 tauri dev，Rust 提示词与翻译兜底均不生效）；窗口加载的是 5182 dev 资源还是 `dist/teacher`；app_data 内嵌 tinyllama_service.py 是否已更新；本地 NLLB 模型是否已下载（未下载时翻译兜底不可用，仅剩提示词约束，小模型可能仍忽略）。
- 输入区留白：即使前端新样式生效，`.el-dialog` 自身 16px padding 与 `.input-area` 12px 内边距仍会保留少量间隙，需确认用户期望是“去掉全部间隙”还是“滚动时保持可见”。

### 用户选择（2026-11-26 13:56）
- 中文回答方案：**下载 NLLB 翻译模型**（而非仅提示词或换模型）。下载完成后，已运行的 `translate_to_chinese` 兜底即可生效，无需重编 Rust（脚本已在 app_data）。
- 网络与依赖现状：`huggingface.co` 不可达（HTTP 000），`hf-mirror.com` 可达（200）→ 下载需设 `HF_ENDPOINT=https://hf-mirror.com`。`ctranslate2/transformers/sentencepiece` 均未安装，已开始安装；`huggingface_hub` 已装 2.4.0。
- 成本修正：脚本原生 `download` 走 `facebook/nllb-200-distilled-600M` 原始权重（~2.4GB）+ 需 torch 转换，远超最初估的 600MB；改用镜像上预转换仓库 `JustFrederik/nllb-200-distilled-600M-ct2-int8`（模型仓已存在），无需 torch，体积接近 int8 模型本身。

### 模型下载与验证（2026-11-26 14:25）
- 依赖已装：ctranslate2 4.9.1、transformers 5.24.1、sentencepiece、huggingface_hub 2.4.0（torch 未装）。
- 经 `HF_ENDPOINT=https://hf-mirror.com` 从镜像 `JustFrederik/nllb-200-distilled-600M-ct2-int8` 下载预转换 int8 模型到 `~/.cache/training-system/nllb-200-distilled-600M-ct2-int8`（618MB，9 个文件齐全：model.bin 622,595,991 B、tokenizer.json、sentencepiece.bpe.model、config.json 等）。
- 首次调 `translate()` 报 `translate_batch(): incompatible function arguments`：排查为脚本把 `target_prefix` 传成了 **token id**（`convert_tokens_to_ids("__zho_Hans__")` → `[[3]]`），而 CTranslate2 需要 token 字符串；属脚本自身缺陷，与模型无关。
- 第二个坑：ctranslate2 4.9 的 `TranslationResult` 字段是 `hypotheses`（不是 `output_tokens`/`sequences`），且 `decode` 需要 token id 而非 token 字符串；已改为 `getattr(...)` 兼容 + `convert_tokens_to_ids` 后再 decode。
- 第三个问题（已解）：源 token 编码正确（`['eng_Latn','▁Sorry',...]`）但翻译结果为**英文原文回显**。实测词表：`__zho_Hans__` → id 3（unk），`zho_Hans` → id 256200（真实语言 token）；改用 `target_prefix=[["zho_Hans"]]` 后成功输出中文。

### 翻译链路修复与验证（2026-11-26 14:40）
- `src-tauri/resources/nllb_translate_service.py` 的 `translate()` 共修正 4 处：① `target_prefix` 改用 `target_code`（`zho_Hans`，不再包双下划线）；② 源端先设 `_tokenizer.src_lang` 再 `encode`，确保带 `eng_Latn` 标记；③ 结果字段兼容 `hypotheses/sequences/output_tokens` 取首个序列；④ decode 前 `convert_tokens_to_ids`，并关闭 `clean_up_tokenization_spaces`（BPE 会被破坏）。同时移除与当前 ctranslate2 不兼容的 `use_vmap/min_decoding_length` 参数。
- 已 `cp` 同步到 `AppData\Roaming\com.training.teaching.teacher\nllb_translate_service.py`；`py_compile` 通过。
- 实测（脚本直调，模型常驻加载约 15s）：
  - “Sorry, I do not have access to your specific device. To unlock the back of a car…” → “很抱歉,我无法访问您的特定设备. 要解锁汽车后面,您通常使用钥匙或遥控器打开门.”
  - “Formative assessment is an evaluation conducted during the teaching process…” → “培训评估是在教学过程中进行的评估,以了解学生的进步.”
- 进程影响：`qa_engine.rs` 的 `translate_to_chinese` 调用同一脚本；此前模型缺失时子进程已失效置空，下次问答会重新拉起并加载 app_data 新脚本，**无需重启应用**；但 `tinyllama_service.py` 的中文 few-shot 需重编 Rust 才生效（兜底已可独立保证中文）。
- 待用户刷新窗口（Ctrl+R）加载新 CSS，确认输入区贴底；真实问答输出待复测。

## 关键证据及证据分析
- 中文问题：Rust `src-tauri/src/qa_engine.rs:93` 已有 SYSTEM_PROMPT 要求简体中文；`src-tauri/resources/tinyllama_service.py:42` 的系统提示仅为「你是实训教学助手，用简体中文简洁回答教学问题，不编造」，`build_prompt` 只拼 Zephyr 模板、无中文示例。模型为 TinyLlama-1.1B-Chat（英文语料为主），1.1B 中文指令遵循弱，故仍输出英文。请求链路：QaAssistantPanel → useQaEngine.query → `invoke('qa_query')` → `llama_stream`（流式 emit `qa-stream-token`/`qa-stream-done`）→ 前端 `messages[replyIndex].content = answer` 最终覆盖。
- 翻译能力：`nllb_translate_service.py` 支持 `{"cmd":"translate","text","target_lang"}`，返回 `answer`；可用于英文答案兜底转中文。
- 输入框问题（已更正）：复查 SidePanel.vue 全局块 1155-1171 发现 `.el-dialog__body` 已有 `display:flex; flex-direction:column`，`.sidepanel-content-wrapper` 也有 `flex:1; min-height:0; display:flex; column`，即外层高度链路是通的，早前“body 未设 flex”的判断不成立。实际差异在：`.qa-assistant-panel` 的 `.input-area` 只有 `display:flex; padding:12px`，未声明 `flex-shrink:0`（在 flex 列中默认可收缩）；且 `.sidepanel-content-wrapper` 对所有面板统一 `padding:16px`，问答面板输入区下方因此多出 16px 留白，视觉上未贴住面板底部。截图底边到输入区约 65px（dialog padding 16 + wrapper padding 16 + input-area padding 12 等叠加）。

## 工具使用与问题反馈
- 无

## 中间产物与文档
- 无