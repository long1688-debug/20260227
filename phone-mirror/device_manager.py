"""
设备管理模块 - ADB 设备检测与 WiFi 连接
"""
import subprocess
import re
import socket
import time
import os
import platform
import threading


class DeviceManager:
    """管理 Android 设备的检测和连接"""

    def __init__(self, tools_dir):
        self.tools_dir = tools_dir
        self.adb_path = self._find_adb()

    def _find_adb(self):
        """查找 adb 可执行文件"""
        # 先在 tools 目录查找
        local_adb = os.path.join(self.tools_dir, "adb.exe")
        if os.path.exists(local_adb):
            return local_adb
        # 再查系统 PATH
        try:
            result = subprocess.run(["adb", "version"],
                                    capture_output=True, text=True, timeout=5)
            if result.returncode == 0:
                return "adb"
        except Exception:
            pass
        return None

    def is_adb_available(self):
        return self.adb_path is not None

    def _run_adb(self, args, timeout=10):
        """执行 adb 命令"""
        if not self.adb_path:
            return None, "ADB 不可用"
        cmd = [self.adb_path] + args
        try:
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
            return result.stdout.strip(), result.stderr.strip()
        except subprocess.TimeoutExpired:
            return None, "命令超时"
        except Exception as e:
            return None, str(e)

    def get_devices(self):
        """获取已连接的 Android 设备列表
        返回: [{"serial": "xxx", "state": "device/offline/unauthorized", "model": "Pixel 6"}]
        """
        out, err = self._run_adb(["devices", "-l"])
        if out is None:
            return []

        devices = []
        for line in out.splitlines():
            line = line.strip()
            if not line or line.startswith("List of devices"):
                continue
            parts = line.split()
            if len(parts) >= 2:
                serial = parts[0]
                state = parts[1]
                model = "未知设备"
                for p in parts[2:]:
                    if p.startswith("model:"):
                        model = p.split(":", 1)[1]
                if state in ("device", "offline", "unauthorized"):
                    devices.append({
                        "serial": serial,
                        "state": state,
                        "model": model
                    })
        return devices

    def get_device_ip(self, serial):
        """获取设备的 WiFi IP 地址"""
        out, _ = self._run_adb(["-s", serial, "shell",
                                "ip addr show wlan0"])
        if out:
            match = re.search(r'inet\s+(\d+\.\d+\.\d+\.\d+)', out)
            if match:
                return match.group(1)
        return None

    def connect_wifi(self, ip, port=5555):
        """通过 WiFi 连接设备
        返回: (success: bool, message: str)
        """
        # 先尝试 adb connect
        out, err = self._run_adb(["connect", f"{ip}:{port}"], timeout=10)
        if out and "connected" in out.lower():
            return True, f"已连接到 {ip}:{port}"
        if out and "already connected" in out.lower():
            return True, f"已连接到 {ip}:{port}（之前已连接）"
        return False, f"连接失败: {out or err}"

    def disconnect_wifi(self, ip, port=5555):
        """断开 WiFi 连接"""
        self._run_adb(["disconnect", f"{ip}:{port}"])

    def enable_tcpip(self, serial, port=5555):
        """在 USB 连接的设备上启用 TCP/IP 模式
        必须先通过 USB 连接
        返回: (success: bool, message: str)
        """
        out, err = self._run_adb(["-s", serial, "tcpip", str(port)], timeout=10)
        if out and "restarting" in out.lower():
            time.sleep(2)
            return True, f"已启用 TCP/IP 模式，端口 {port}"
        return False, f"启用 TCP/IP 失败: {out or err}"

    def get_scrcpy_path(self):
        """查找 scrcpy 可执行文件"""
        local_scrcpy = os.path.join(self.tools_dir, "scrcpy.exe")
        if os.path.exists(local_scrcpy):
            return local_scrcpy
        # 查 PATH
        try:
            result = subprocess.run(["scrcpy", "--version"],
                                    capture_output=True, text=True, timeout=5)
            if result.returncode == 0:
                return "scrcpy"
        except Exception:
            pass
        return None

    def is_scrcpy_available(self):
        return self.get_scrcpy_path() is not None


class IOSDeviceManager:
    """iOS 设备管理 - 主要通过 AirPlay 协议"""

    def __init__(self, tools_dir):
        self.tools_dir = tools_dir

    def find_uxplay(self):
        """查找 UxPlay 可执行文件"""
        local = os.path.join(self.tools_dir, "uxplay.exe")
        if os.path.exists(local):
            return local
        try:
            result = subprocess.run(["uxplay", "-h"],
                                    capture_output=True, text=True, timeout=5)
            if result.returncode is not None:
                return "uxplay"
        except Exception:
            pass
        return None

    def is_uxplay_available(self):
        return self.find_uxplay() is not None

    def get_airplay_service(self):
        """检测本机 AirPlay 接收服务状态"""
        return self.is_uxplay_available()
