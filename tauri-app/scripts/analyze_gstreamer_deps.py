#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
GStreamer DLL 依赖分析报告生成工具

功能：
1. 枚举 GStreamer bin 目录下的所有 DLL
2. 使用 dumpbin /DEPENDENTS 或 Dependencies.exe 分析每个 DLL 的依赖
3. 生成完整的传递依赖清单
4. 输出 JSON 和 Markdown 报告

使用方法：
    python analyze_gstreamer_deps.py --gst-bin "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin"

依赖：
    - dumpbin.exe（Visual Studio 自带）或 Dependencies.exe
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path
from collections import defaultdict


def find_dumpbin():
    """查找 dumpbin.exe"""
    # 常见 VS 安装路径
    vs_paths = [
        r"C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC",
        r"C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC",
        r"C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Tools\MSVC",
        r"C:\Program Files (x86)\Microsoft Visual Studio\2019\Community\VC\Tools\MSVC",
        r"C:\Program Files (x86)\Microsoft Visual Studio\2019\Professional\VC\Tools\MSVC",
    ]
    for base in vs_paths:
        if os.path.isdir(base):
            # 找最新版本子目录
            versions = [d for d in os.listdir(base) if os.path.isdir(os.path.join(base, d))]
            if versions:
                versions.sort(reverse=True)
                dumpbin = os.path.join(base, versions[0], "bin", "Hostx64", "x64", "dumpbin.exe")
                if os.path.isfile(dumpbin):
                    return dumpbin
    # 尝试 PATH
    for path_dir in os.environ.get("PATH", "").split(os.pathsep):
        candidate = os.path.join(path_dir, "dumpbin.exe")
        if os.path.isfile(candidate):
            return candidate
    return None


def find_dependencies_exe():
    """查找 Dependencies.exe（lucasg/Dependencies）"""
    candidates = [
        r"C:\tools\Dependencies.exe",
        r"C:\Program Files\Dependencies\Dependencies.exe",
        r"C:\Program Files (x86)\Dependencies\Dependencies.exe",
    ]
    for c in candidates:
        if os.path.isfile(c):
            return c
    # 尝试 PATH
    for path_dir in os.environ.get("PATH", "").split(os.pathsep):
        candidate = os.path.join(path_dir, "Dependencies.exe")
        if os.path.isfile(candidate):
            return candidate
    return None


def analyze_with_dumpbin(dll_path, dumpbin_path):
    """使用 dumpbin /DEPENDENTS 分析 DLL 依赖"""
    try:
        result = subprocess.run(
            [dumpbin_path, "/DEPENDENTS", dll_path],
            capture_output=True,
            text=True,
            timeout=30,
        )
        deps = []
        in_deps = False
        for line in result.stdout.splitlines():
            line = line.strip()
            if "Image has the following dependencies:" in line:
                in_deps = True
                continue
            if in_deps:
                # 遇到 Summary 或下一个 section 时退出
                if line.startswith("Summary") or "Dump of file" in line:
                    in_deps = False
                    continue
                # 忽略空行和分隔线
                if not line or line.startswith("---") or line.startswith("Image"):
                    continue
                # DLL 名称可能以 .dll 结尾（大小写不敏感）
                if line.lower().endswith(".dll"):
                    deps.append(line)
        return deps
    except Exception as e:
        print(f"dumpbin 分析失败 {dll_path}: {e}", file=sys.stderr)
        return []


def analyze_with_dependencies(dll_path, deps_exe):
    """使用 Dependencies.exe 分析 DLL 依赖"""
    try:
        result = subprocess.run(
            [deps_exe, "-json", dll_path],
            capture_output=True,
            text=True,
            timeout=30,
        )
        data = json.loads(result.stdout)
        deps = []
        for dep in data.get("Dependencies", []):
            dep_name = dep.get("Name", "")
            if dep_name.endswith(".dll"):
                deps.append(dep_name)
        return deps
    except Exception as e:
        print(f"Dependencies.exe 分析失败 {dll_path}: {e}", file=sys.stderr)
        return []


def analyze_directory(gst_bin_dir, output_dir):
    """分析 GStreamer bin 目录下的所有 DLL"""
    gst_bin = Path(gst_bin_dir)
    if not gst_bin.is_dir():
        print(f"错误：目录不存在 {gst_bin_dir}", file=sys.stderr)
        sys.exit(1)

    # 查找分析工具
    dumpbin = find_dumpbin()
    deps_exe = find_dependencies_exe()

    analyzer = None
    analyzer_name = ""
    if deps_exe:
        analyzer = lambda p: analyze_with_dependencies(p, deps_exe)
        analyzer_name = f"Dependencies.exe ({deps_exe})"
    elif dumpbin:
        analyzer = lambda p: analyze_with_dumpbin(p, dumpbin)
        analyzer_name = f"dumpbin ({dumpbin})"
    else:
        print("警告：未找到 dumpbin.exe 或 Dependencies.exe，将仅枚举 DLL 列表", file=sys.stderr)

    # 枚举所有 DLL
    dll_files = sorted([f for f in gst_bin.iterdir() if f.suffix.lower() == ".dll"])
    print(f"发现 {len(dll_files)} 个 DLL 文件")

    # 分析依赖
    dll_deps = {}
    all_deps = defaultdict(set)

    for dll_file in dll_files:
        dll_name = dll_file.name
        if analyzer:
            deps = analyzer(str(dll_file))
            dll_deps[dll_name] = deps
            for dep in deps:
                all_deps[dep].add(dll_name)
            print(f"  {dll_name}: {len(deps)} 个依赖")
        else:
            dll_deps[dll_name] = []
            print(f"  {dll_name}: [未分析]")

    # 生成报告
    os.makedirs(output_dir, exist_ok=True)

    # JSON 报告
    report = {
        "gst_bin_dir": str(gst_bin),
        "analyzer": analyzer_name,
        "total_dlls": len(dll_files),
        "dll_list": [f.name for f in dll_files],
        "dependencies": dll_deps,
        "reverse_dependencies": {k: sorted(list(v)) for k, v in all_deps.items()},
    }

    json_path = Path(output_dir) / "gstreamer_deps.json"
    with open(json_path, "w", encoding="utf-8") as f:
        json.dump(report, f, indent=2, ensure_ascii=False)
    print(f"\nJSON 报告已保存: {json_path}")

    # Markdown 报告
    md_path = Path(output_dir) / "gstreamer_deps_report.md"
    with open(md_path, "w", encoding="utf-8") as f:
        f.write("# GStreamer DLL 依赖分析报告\n\n")
        f.write(f"**分析目录**: `{gst_bin}`\n\n")
        f.write(f"**分析工具**: {analyzer_name or '无（仅枚举）'}\n\n")
        f.write(f"**DLL 总数**: {len(dll_files)}\n\n")

        f.write("## 一、全部 DLL 清单\n\n")
        for dll_name in report["dll_list"]:
            f.write(f"- `{dll_name}`\n")

        if analyzer:
            f.write("\n## 二、每个 DLL 的直接依赖\n\n")
            for dll_name, deps in dll_deps.items():
                f.write(f"### {dll_name}\n\n")
                if deps:
                    for dep in deps:
                        f.write(f"- `{dep}`\n")
                else:
                    f.write("- *(无外部依赖或分析失败)*\n")
                f.write("\n")

            # 核心 DLL（被最多其他 DLL 依赖的）
            f.write("## 三、核心依赖 DLL（按被引用次数排序）\n\n")
            sorted_deps = sorted(all_deps.items(), key=lambda x: len(x[1]), reverse=True)
            for dep_name, dependants in sorted_deps[:30]:
                f.write(f"- `{dep_name}` — 被 {len(dependants)} 个 DLL 引用\n")

            # 独立 DLL（无外部依赖）
            standalone = [k for k, v in dll_deps.items() if not v]
            if standalone:
                f.write(f"\n## 四、无外部依赖的独立 DLL ({len(standalone)} 个)\n\n")
                for dll_name in standalone:
                    f.write(f"- `{dll_name}`\n")

    print(f"Markdown 报告已保存: {md_path}")
    return report


def main():
    parser = argparse.ArgumentParser(description="GStreamer DLL 依赖分析工具")
    parser.add_argument(
        "--gst-bin",
        default=r"C:\Program Files\gstreamer\1.0\msvc_x86_64\bin",
        help="GStreamer bin 目录路径",
    )
    parser.add_argument(
        "--output",
        default=r"F:\20260227\tauri-app\src-tauri\gstreamer_analysis",
        help="输出目录",
    )
    args = parser.parse_args()

    analyze_directory(args.gst_bin, args.output)


if __name__ == "__main__":
    main()
