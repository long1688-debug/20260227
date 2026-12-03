#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
TinyLlama GGUF 本地推理服务（教师端，纯 CPU）

模型：models/TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf（约 607MB）
通信：长驻进程 + stdin/stdout 逐行 JSON（避免每次问答重新加载模型）
流式：query_stream 时逐 token 输出 {"type":"token","text":"..."}，
      最后 {"type":"done","text":"<完整回答>"}

协议（每行一个 JSON 对象）：
  输入 {"cmd":"load","model_path":"..."}   → {"success":true,"answer":"模型已加载"}
  输入 {"cmd":"query","question":"..."}    → {"success":true,"answer":"..."}（一次性）
  输入 {"cmd":"query_stream","question":"..."} → 多行 token + done
  输入 {"cmd":"status"}                    → 模型/依赖状态
  输入 {"cmd":"shutdown"}                  → 退出

依赖：pip install llama-cpp-python
      （CPU 版直接装即可；如需 OpenBLAS 加速：CMAKE_ARGS="-DLLAMA_BLAS=ON" pip install --force-reinstall llama-cpp-python）
"""

import json
import os
import sys
import traceback
from pathlib import Path

# Windows 下 stdin/stdout 默认使用 GBK，非 ASCII 字符（中文问题）在管道传输时
# 会产生 surrogate 导致 tokenizer 编码失败。强制重配为 UTF-8。
try:
    sys.stdin.reconfigure(encoding="utf-8", errors="strict")
    sys.stdout.reconfigure(encoding="utf-8", errors="strict")
except Exception:
    pass



DEFAULT_MODEL = str(
    Path(__file__).resolve().parent.parent / "models" / "TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"
)

SYSTEM_PROMPT = (
    "你是一个中文教学助手。回答规则：\n"
    "1. 无论用户用什么语言提问，回答必须全部使用简体中文，严禁出现英文句子或英文单词；\n"
    "2. 直接回答问题，先给结论，再简要说明；\n"
    "3. 简洁，不寒暄、不复述问题、不编造；\n"
    "4. 如果问题超出你的知识范围，直接回答“知识库暂未收录该问题”，不要猜测；\n"
    "5. 不要重复同一句话或同一段话，不要把一句话拆成多层“拆分成……再拆分成……”；\n"
    "6. 回答控制在 5 句话以内。"
)

_llm = None
_model_path = None


def _log(msg):
    # Windows GBK 控制台无法编码部分中文，直接用 buffer 写 UTF-8，忽略编码错误
    try:
        sys.stderr.buffer.write(("[TinyLlama] " + str(msg) + "\n").encode("utf-8", "replace"))
        sys.stderr.buffer.flush()
    except Exception:
        pass


def _emit(obj):
    """stdout 协议输出（流式时逐条 flush）。
    使用 ensure_ascii=True：JSON 中所有非 ASCII 转为 \\uXXXX，
    避免模型输出里偶发的 surrogate 字符在 UTF-8 编码时崩溃。
    Rust/前端 JSON 解析后会自动还原为中文。"""
    print(json.dumps(obj, ensure_ascii=True), flush=True)


def load_model(path=None):
    global _llm, _model_path
    if _llm is not None:
        return True, "模型已加载"

    model = path or DEFAULT_MODEL
    if not os.path.isfile(model):
        return False, f"模型文件不存在: {model}"

    try:
        from llama_cpp import Llama
    except ImportError:
        return False, "缺少依赖 llama-cpp-python，请执行: pip install llama-cpp-python"

    _log(f"加载模型: {model}")
    try:
        _llm = Llama(
            model_path=model,
            n_ctx=2048,
            n_threads=max(2, min(8, (os.cpu_count() or 4) // 2)),
            n_batch=512,
            verbose=False,
        )
        _model_path = model
        _log("模型加载完成")
        return True, "模型已加载"
    except Exception as e:
        return False, f"模型加载失败: {e}"


def build_prompt(question):
    # TinyLlama Chat 使用 Zephyr 风格 chat 模板。
    # 内嵌一组中文示例对话：1.1B 小模型对纯指令约束不敏感，few-shot 能显著提升中文输出率。
    return (
        "<|system|>\n" + SYSTEM_PROMPT + "</s>\n"
        "<|user|>\n什么是形成性评价？</s>\n"
        "<|assistant|>\n形成性评价是在教学过程中进行的评价，用于了解学生学习进展并及时调整教学策略。</s>\n"
        "<|user|>\n" + str(question) + "</s>\n"
        "<|assistant|>\n"
    )


def _safe_text(s):
    """消除字符串里的代理项字符（Windows + llama-cpp tokenizer 对中文会产生 surrogate）"""
    return str(s).encode("utf-8", "ignore").decode("utf-8", "ignore")


def build_messages(question):
    """保留接口兼容；但本模型的 chat_template 处理中文会产生 surrogate，
    实际推理改用 build_prompt + 裸调用（见 query_once/query_stream）。"""
    return [
        {"role": "system", "content": _safe_text(SYSTEM_PROMPT)},
        {"role": "user", "content": _safe_text(question)},
    ]


def query_once(question, strict=False):
    ok, msg = load_model()
    if not ok:
        return False, "", msg
    try:
        # strict：退化输出重试时使用更保守的参数，进一步压复读
        if strict:
            max_tokens, temperature, top_p = 200, 0.1, 0.85
            repeat_penalty, frequency_penalty = 1.35, 0.3
        else:
            max_tokens, temperature, top_p = 320, 0.25, 0.9
            repeat_penalty, frequency_penalty = 1.2, 0.2

        # 使用裸 prompt 调用：本 GGUF 的 chat_template 处理中文会产生 surrogate，
        # 而 build_prompt 手工拼的 Zephyr 模板对中文正常（实测验证）
        out = _llm(
            build_prompt(question),
            max_tokens=max_tokens,
            temperature=temperature,
            top_p=top_p,
            repeat_penalty=repeat_penalty,
            frequency_penalty=frequency_penalty,
            stop=["</s>", "<|user|>", "<|system|>"],
            echo=False,
        )
        text = out["choices"][0]["text"].strip()
        # 清理模型输出里偶发的代理项字符（UTF-16 surrogate），避免 JSON 编码失败
        text = text.encode("utf-8", "replace").decode("utf-8", "replace")
        return True, text, None
    except Exception as e:
        return False, "", f"推理失败: {e}"


def query_stream(question):
    ok, msg = load_model()
    if not ok:
        _emit({"type": "error", "error": msg})
        return
    try:
        full = []
        for chunk in _llm(
            build_prompt(question),
            max_tokens=512,
            temperature=0.3,
            top_p=0.9,
            stop=["</s>", "<|user|>", "<|system|>"],
            echo=False,
            stream=True,
        ):
            piece = chunk["choices"][0].get("text", "")
            if not piece:
                continue
            piece = piece.encode("utf-8", "replace").decode("utf-8", "replace")
            full.append(piece)
            _emit({"type": "token", "text": piece})
        answer = "".join(full).strip()
        _emit({"type": "done", "text": answer, "success": True, "answer": answer, "error": None})
    except Exception as e:
        _log(traceback.format_exc())
        _emit({"type": "error", "error": f"流式推理失败: {e}"})


def cmd_status():
    model_exists = os.path.isfile(DEFAULT_MODEL)
    try:
        import llama_cpp  # noqa: F401
        dep_ok = True
        missing = []
    except ImportError:
        dep_ok = False
        missing = ["llama-cpp-python"]
    return {
        "success": True,
        "answer": "ok",
        "model_path": DEFAULT_MODEL,
        "model_exists": model_exists,
        "dependency_ready": dep_ok,
        "missing_dependencies": missing,
        "loaded": _llm is not None,
    }


def serve_forever():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError as e:
            _emit({"success": False, "answer": "", "error": f"JSON 解析失败: {e}"})
            continue

        cmd = req.get("cmd", "query")
        try:
            if cmd == "ping":
                _emit({"success": True, "answer": "pong", "error": None})
            elif cmd == "status":
                _emit(cmd_status())
            elif cmd == "shutdown":
                _emit({"success": True, "answer": "bye", "error": None})
                break
            elif cmd == "load":
                ok, msg = load_model(req.get("model_path"))
                _emit({"success": ok, "answer": msg if ok else "", "error": None if ok else msg})
            elif cmd == "query":
                ok, text, err = query_once(req.get("question", ""), strict=bool(req.get("strict", False)))
                _emit({"success": ok, "answer": text, "error": err})
            elif cmd == "query_stream":
                query_stream(req.get("question", ""))
            else:
                _emit({"success": False, "answer": "", "error": f"未知命令: {cmd}"})
        except Exception as e:
            _log(traceback.format_exc())
            _emit({"success": False, "answer": "", "error": str(e)})


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "status":
        _emit(cmd_status())
        return
    if len(sys.argv) > 1 and sys.argv[1] == "load":
        ok, msg = load_model(sys.argv[2] if len(sys.argv) > 2 else None)
        _emit({"success": ok, "answer": msg if ok else "", "error": None if ok else msg})
        return
    serve_forever()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
