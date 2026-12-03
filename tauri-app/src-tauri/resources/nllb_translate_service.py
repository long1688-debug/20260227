#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
NLLB-200 翻译服务（教师端离线字幕翻译，纯 CPU 可运行）

模型：facebook/nllb-200-distilled-600M（CTranslate2 int8 量化，约 450MB）
通信：长驻进程 + stdin/stdout 逐行 JSON（避免每次调用重新加载模型）

协议（每行一个 JSON 对象）：
  输入 {"cmd":"translate","text":"...","target_lang":"英语","source_lang":"中文"}
  输出 {"success":true,"answer":"...","error":null,"target_code":"eng_Latn"}

  输入 {"cmd":"ping"}                  → {"success":true,"answer":"pong"}
  输入 {"cmd":"status"}                → 模型/依赖状态
  输入 {"cmd":"shutdown"}              → 退出

下载模式（独立命令，不进入长驻循环）：
  python nllb_translate_service.py download
  下载原始模型 → CT2 int8 转换 → 存放到默认模型目录

依赖（首次下载会检查并提示）：
  pip install ctranslate2 transformers sentencepiece torch huggingface_hub
"""

import json
import os
import sys
import traceback
from pathlib import Path

# Windows 默认 stdout/stdin 编码为 GBK/CP936，Rust 侧 read_line 要求 UTF-8，
# 翻译结果含中文时会导致 "stream did not contain valid UTF-8" 错误
try:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stdin.reconfigure(encoding="utf-8")
except Exception:
    pass

# ---------------------------------------------------------------------------
# 语言映射：前端 TRANSLATE_LANGUAGES 的 15 种语言 → NLLB-200 语言代码
# 源语言默认简体中文（zho_Hans）；Whisper 输出已是简体
# ---------------------------------------------------------------------------
LANG_TO_CODE = {
    "中文": "zho_Hans",
    "简体中文": "zho_Hans",
    "繁体中文": "zho_Hant",
    "英语": "eng_Latn",
    "日语": "jpn_Jpan",
    "韩语": "kor_Hang",
    "法语": "fra_Latn",
    "德语": "deu_Latn",
    "西班牙语": "spa_Latn",
    "俄语": "rus_Cyrl",
    "葡萄牙语": "por_Latn",
    "意大利语": "ita_Latn",
    "阿拉伯语": "ara_Arab",
    "泰语": "tha_Thai",
    "越南语": "vie_Latn",
    "印尼语": "ind_Latn",
    "印地语": "hin_Deva",
}

# NLLB 语言代码兜底：允许前端直接传代码
ALL_CODES = set(LANG_TO_CODE.values())

DEFAULT_MODEL_DIR = os.environ.get(
    "NLLB_MODEL_DIR",
    str(Path.home() / ".cache" / "training-system" / "nllb-200-distilled-600M-ct2-int8"),
)
SOURCE_MODEL = os.environ.get("NLLB_SOURCE_MODEL", "facebook/nllb-200-distilled-600M")

_translator = None
_tokenizer = None
_model_dir = DEFAULT_MODEL_DIR


def _log(msg):
    """日志走 stderr，不污染 stdout 的 JSON 协议"""
    print("[NLLB] " + str(msg), file=sys.stderr, flush=True)


def resolve_lang(lang, default="zho_Hans"):
    if not lang:
        return default
    lang = str(lang).strip()
    if lang in ALL_CODES:
        return lang
    code = LANG_TO_CODE.get(lang)
    if code:
        return code
    # 容错：英文 code / 大小写 / 常见别名
    lowered = lang.lower()
    aliases = {
        "english": "eng_Latn", "en": "eng_Latn",
        "japanese": "jpn_Jpan", "ja": "jpn_Jpan",
        "korean": "kor_Hang", "ko": "kor_Hang",
        "french": "fra_Latn", "fr": "fra_Latn",
        "german": "deu_Latn", "de": "deu_Latn",
        "spanish": "spa_Latn", "es": "spa_Latn",
        "russian": "rus_Cyrl", "ru": "rus_Cyrl",
        "portuguese": "por_Latn", "pt": "por_Latn",
        "italian": "ita_Latn", "it": "ita_Latn",
        "arabic": "ara_Arab", "ar": "ara_Arab",
        "thai": "tha_Thai", "th": "tha_Thai",
        "vietnamese": "vie_Latn", "vi": "vie_Latn",
        "indonesian": "ind_Latn", "id": "ind_Latn",
        "hindi": "hin_Deva", "hi": "hin_Deva",
        "chinese": "zho_Hans", "zh": "zho_Hans",
        "zh-hant": "zho_Hant", "zh-hans": "zho_Hans",
    }
    return aliases.get(lowered, default)


def check_dependencies(need_convert=False):
    required = ["ctranslate2", "transformers", "sentencepiece"]
    if need_convert:
        required += ["torch", "huggingface_hub"]
    missing = []
    for mod in required:
        try:
            __import__(mod)
        except ImportError:
            missing.append(mod)
    return missing


def ensure_model():
    """加载翻译模型（延迟到首次请求，启动快）"""
    global _translator, _tokenizer, _model_dir
    if _translator is not None:
        return True

    if not os.path.isdir(_model_dir):
        raise RuntimeError(
            "NLLB 模型未下载，请先运行: python nllb_translate_service.py download"
        )

    missing = check_dependencies()
    if missing:
        raise RuntimeError("缺少 Python 依赖: " + ", ".join(missing))

    import ctranslate2
    from transformers import AutoTokenizer

    _log(f"加载模型: {_model_dir}")
    _translator = ctranslate2.Translator(_model_dir, device="cpu", inter_threads=2)
    _tokenizer = AutoTokenizer.from_pretrained(
        _model_dir, local_files_only=True, use_fast=False
    )
    _log("模型加载完成")
    return True


def translate(text, target_lang, source_lang=None):
    ensure_model()

    if not text or not str(text).strip():
        return ""

    target_code = resolve_lang(target_lang)
    source_code = resolve_lang(source_lang, default="zho_Hans") if source_lang else "zho_Hans"

    # 源端必须先设置 src_lang，encode 才会带上源语言标记（如 eng_Latn）
    _tokenizer.src_lang = source_code
    source_tokens = _tokenizer.convert_ids_to_tokens(_tokenizer.encode(str(text)))
    if not source_tokens:
        return ""

    # target_prefix 必须用 tokenizer 里的语言 token（zho_Hans）。
    # 双下划线形式 __zho_Hans__ 不在词表（id=3 即 unk），模型会失去目标语言引导、直接回显原文。
    results = _translator.translate_batch(
        [source_tokens],
        target_prefix=[[target_code]],
        max_batch_size=8,
        beam_size=4,
        max_decoding_length=256,
    )
    # ctranslate2 4.x 结果字段为 hypotheses（旧版为 sequences / output_tokens）
    result = results[0]
    output_tokens = (
        getattr(result, "hypotheses", None)
        or getattr(result, "sequences", None)
        or getattr(result, "output_tokens", None)
        or []
    )
    if output_tokens and isinstance(output_tokens[0], list):
        output_tokens = output_tokens[0]
    # decode 需要 token id；BPE tokenizer 不能开启 clean_up_tokenization_spaces
    text_out = _tokenizer.decode(
        _tokenizer.convert_tokens_to_ids(output_tokens),
        skip_special_tokens=True,
        clean_up_tokenization_spaces=False,
    )
    return str(text_out).strip()


def cmd_status():
    model_exists = os.path.isdir(_model_dir)
    missing = check_dependencies()
    return {
        "success": True,
        "answer": "ok",
        "model_dir": _model_dir,
        "model_ready": model_exists and not missing,
        "model_exists": model_exists,
        "missing_dependencies": missing,
        "loaded": _translator is not None,
        "languages": list(LANG_TO_CODE.keys()),
    }


def cmd_download():
    """下载原始模型并转换为 CTranslate2 int8 量化版"""
    missing = check_dependencies(need_convert=True)
    if missing:
        return {
            "success": False,
            "answer": "",
            "error": "缺少依赖，请先执行: pip install " + " ".join(missing),
        }

    try:
        from huggingface_hub import snapshot_download
        import subprocess

        _log(f"下载原始模型: {SOURCE_MODEL}")
        src_dir = snapshot_download(
            repo_id=SOURCE_MODEL,
            allow_patterns=[
                "config.json", "tokenizer.json", "tokenizer_config.json",
                "special_tokens_map.json", "sentencepiece.bpe.model",
                "pytorch_model.bin", "model.safetensors",
            ],
        )

        out_dir = Path(_model_dir)
        out_dir.parent.mkdir(parents=True, exist_ok=True)
        if out_dir.exists():
            import shutil
            shutil.rmtree(out_dir)

        _log(f"转换为 CTranslate2 int8: {out_dir}")
        subprocess.run(
            [
                sys.executable, "-m", "ctranslate2.converters.transformer",
                "--model", src_dir,
                "--output_dir", str(out_dir),
                "--quantization", "int8",
            ],
            check=True,
        )

        return {
            "success": True,
            "answer": str(out_dir),
            "error": None,
            "model_dir": str(out_dir),
        }
    except Exception as e:
        return {
            "success": False,
            "answer": "",
            "error": f"模型下载/转换失败: {e}",
        }


def serve_forever():
    """长驻模式：逐行读取 JSON 请求，逐行输出 JSON 响应"""
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError as e:
            print(json.dumps({"success": False, "answer": "", "error": f"JSON 解析失败: {e}"}, ensure_ascii=False), flush=True)
            continue

        cmd = req.get("cmd", "translate")
        try:
            if cmd == "ping":
                resp = {"success": True, "answer": "pong", "error": None}
            elif cmd == "status":
                resp = cmd_status()
            elif cmd == "shutdown":
                print(json.dumps({"success": True, "answer": "bye", "error": None}, ensure_ascii=False), flush=True)
                break
            elif cmd == "download":
                resp = cmd_download()
            elif cmd == "translate":
                answer = translate(
                    req.get("text", ""),
                    req.get("target_lang") or req.get("targetLang"),
                    req.get("source_lang"),
                )
                resp = {
                    "success": True,
                    "answer": answer,
                    "error": None,
                    "target_code": resolve_lang(req.get("target_lang") or req.get("targetLang")),
                }
            else:
                resp = {"success": False, "answer": "", "error": f"未知命令: {cmd}"}
        except Exception as e:
            _log(traceback.format_exc())
            resp = {"success": False, "answer": "", "error": str(e)}

        print(json.dumps(resp, ensure_ascii=False), flush=True)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "download":
        resp = cmd_download()
        print(json.dumps(resp, ensure_ascii=False), flush=True)
        sys.exit(0 if resp.get("success") else 1)
    if len(sys.argv) > 1 and sys.argv[1] == "status":
        print(json.dumps(cmd_status(), ensure_ascii=False), flush=True)
        sys.exit(0)
    serve_forever()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
