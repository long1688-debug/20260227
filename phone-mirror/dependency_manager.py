"""
依赖管理模块 - 检测和下载外部工具
"""
import os
import json
import urllib.request
import zipfile
import shutil
import threading
import subprocess


# 工具下载地址
TOOL_URLS = {
    "scrcpy": {
        "url": "https://github.com/Genymobile/scrcpy/releases/download/v2.7/scrcpy-win64-v2.7.zip",
        "desc": "scrcpy - Android 投屏工具 v2.7",
        "extract_dir": "scrcpy-win64-v2.7"
    },
    "adb": {
        "url": "https://dl.google.com/android/repository/platform-tools-latest-windows.zip",
        "desc": "Android Platform Tools (含 adb)",
        "extract_dir": "platform-tools"
    },
    "uxplay": {
        "url": "https://github.com/antimof/UxPlay/releases/download/v1.72/UxPlay-1.72-Windows.zip",
        "desc": "UxPlay - AirPlay 接收端 v1.72",
        "extract_dir": "UxPlay"
    },
    "ffmpeg": {
        "url": "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        "desc": "FFmpeg (含 ffplay，用于 iOS 摄像头播放)",
        "extract_dir": "ffmpeg-7.0-essentials_build"
    }
}


class DependencyManager:
    """管理外部工具依赖"""

    def __init__(self, tools_dir):
        self.tools_dir = tools_dir
        os.makedirs(tools_dir, exist_ok=True)
        self.status_file = os.path.join(tools_dir, "deps_status.json")
        self.status = self._load_status()

    def _load_status(self):
        if os.path.exists(self.status_file):
            try:
                with open(self.status_file, "r", encoding="utf-8") as f:
                    return json.load(f)
            except Exception:
                pass
        return {}

    def _save_status(self):
        with open(self.status_file, "w", encoding="utf-8") as f:
            json.dump(self.status, f, indent=2, ensure_ascii=False)

    def check_dependency(self, name):
        """检查依赖是否可用
        返回: {"available": bool, "path": str, "desc": str}
        """
        if name == "scrcpy":
            path = os.path.join(self.tools_dir, "scrcpy.exe")
            if os.path.exists(path):
                return {"available": True, "path": path, "desc": TOOL_URLS[name]["desc"]}
            # 检查 PATH
            import subprocess
            try:
                r = subprocess.run(["scrcpy", "--version"],
                                   capture_output=True, text=True, timeout=5)
                if r.returncode == 0:
                    return {"available": True, "path": "scrcpy", "desc": TOOL_URLS[name]["desc"]}
            except Exception:
                pass

        elif name == "adb":
            path = os.path.join(self.tools_dir, "adb.exe")
            if os.path.exists(path):
                return {"available": True, "path": path, "desc": TOOL_URLS[name]["desc"]}
            try:
                r = subprocess.run(["adb", "version"],
                                   capture_output=True, text=True, timeout=5)
                if r.returncode == 0:
                    return {"available": True, "path": "adb", "desc": TOOL_URLS[name]["desc"]}
            except Exception:
                pass

        elif name == "uxplay":
            path = os.path.join(self.tools_dir, "uxplay.exe")
            if os.path.exists(path):
                return {"available": True, "path": path, "desc": TOOL_URLS[name]["desc"]}

        elif name == "ffmpeg":
            path = os.path.join(self.tools_dir, "ffplay.exe")
            if os.path.exists(path):
                return {"available": True, "path": path, "desc": TOOL_URLS[name]["desc"]}

        return {"available": False, "path": "", "desc": TOOL_URLS.get(name, {}).get("desc", name)}

    def check_all(self):
        """检查所有依赖"""
        results = {}
        for name in TOOL_URLS:
            results[name] = self.check_dependency(name)
        return results

    def download_tool(self, name, progress_callback=None):
        """下载并解压工具
        progress_callback(downloaded, total, status_text)
        返回: (success, message)
        """
        if name not in TOOL_URLS:
            return False, f"未知工具: {name}"

        info = TOOL_URLS[name]
        url = info["url"]
        filename = os.path.basename(url)
        zip_path = os.path.join(self.tools_dir, filename)

        try:
            # 下载
            if progress_callback:
                progress_callback(0, 1, f"正在下载 {info['desc']}...")

            def report_hook(count, block_size, total_size):
                if progress_callback and total_size > 0:
                    downloaded = count * block_size
                    pct = min(downloaded / total_size, 1.0)
                    progress_callback(downloaded, total_size,
                                      f"下载 {info['desc']}... {pct:.0%}")

            urllib.request.urlretrieve(url, zip_path, reporthook=report_hook)

            # 解压
            if progress_callback:
                progress_callback(1, 1, f"正在解压 {info['desc']}...")

            with zipfile.ZipFile(zip_path, 'r') as zf:
                # 确定解压目录
                extract_target = os.path.join(self.tools_dir, info.get("extract_dir", ""))
                zf.extractall(self.tools_dir)

                # 如果解压出来在子目录，把文件移到 tools_dir 根目录
                if info.get("extract_dir") and os.path.isdir(extract_target):
                    for item in os.listdir(extract_target):
                        src = os.path.join(extract_target, item)
                        dst = os.path.join(self.tools_dir, item)
                        if not os.path.exists(dst):
                            shutil.move(src, dst)
                    # 清理空目录
                    try:
                        os.rmdir(extract_target)
                    except Exception:
                        pass

            # 清理 zip
            try:
                os.remove(zip_path)
            except Exception:
                pass

            self.status[name] = "installed"
            self._save_status()

            if progress_callback:
                progress_callback(1, 1, f"{info['desc']} 安装完成")

            return True, f"{info['desc']} 安装成功"

        except Exception as e:
            return False, f"安装失败: {str(e)}"

    def download_tool_async(self, name, callback=None):
        """异步下载工具"""
        def worker():
            success, msg = self.download_tool(name, callback)
            if callback:
                callback(1, 1, msg)

        t = threading.Thread(target=worker, daemon=True)
        t.start()
        return t

    def get_missing_tools(self):
        """获取缺失的工具列表"""
        missing = []
        for name in TOOL_URLS:
            if not self.check_dependency(name)["available"]:
                missing.append(name)
        return missing
