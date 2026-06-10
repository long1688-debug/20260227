"""
投屏控制模块 - 管理各种投屏进程
"""
import subprocess
import threading
import os
import time
import signal


class MirrorSession:
    """一个投屏会话"""

    def __init__(self, session_id, session_type, process, device_info=""):
        self.session_id = session_id
        self.session_type = session_type  # "android_screen", "android_camera", "ios_screen", "ios_camera"
        self.process = process
        self.device_info = device_info
        self.start_time = time.time()
        self.running = True

    def stop(self):
        """停止投屏会话"""
        if self.process and self.running:
            try:
                self.process.terminate()
                # 等待进程结束
                try:
                    self.process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.process.kill()
            except Exception:
                pass
        self.running = False

    def is_alive(self):
        """检查进程是否仍在运行"""
        if self.process:
            return self.process.poll() is None
        return False


class MirrorController:
    """投屏控制器 - 管理所有投屏会话"""

    def __init__(self, tools_dir):
        self.tools_dir = tools_dir
        self.sessions = {}
        self._session_counter = 0
        self._lock = threading.Lock()

    def _next_id(self):
        with self._lock:
            self._session_counter += 1
            return self._session_counter

    def start_android_screen(self, serial, adb_path, scrcpy_path, wifi_mode=False,
                             resolution=None, bitrate=None, max_size=0):
        """启动 Android 屏幕镜像
        返回: (session_id, error_msg)
        """
        cmd = [scrcpy_path, "-s", serial]
        if max_size > 0:
            cmd.extend(["--max-size", str(max_size)])
        if bitrate:
            cmd.extend(["--video-bit-rate", bitrate])
        # 无边框窗口
        cmd.append("--window-borderless")

        return self._start_scrcpy_session(cmd, "android_screen",
                                           f"Android 屏幕 [{serial}]")

    def start_android_camera(self, serial, adb_path, scrcpy_path,
                             camera_id=None, resolution=None):
        """启动 Android 摄像头投屏
        返回: (session_id, error_msg)
        """
        cmd = [scrcpy_path, "-s", serial, "--video-source=camera"]
        if camera_id:
            cmd.extend(["--camera-id", str(camera_id)])
        if resolution:
            cmd.extend(["--camera-size", resolution])
        cmd.append("--window-borderless")

        return self._start_scrcpy_session(cmd, "android_camera",
                                           f"Android 摄像头 [{serial}]")

    def _start_scrcpy_session(self, cmd, session_type, device_info):
        """启动 scrcpy 进程"""
        try:
            # scrcpy 需要在有显示的环境运行
            startupinfo = None
            if os.name == 'nt':
                startupinfo = subprocess.STARTUPINFO()
                startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW

            env = os.environ.copy()
            # 设置 scrcpy 服务器路径（如果有本地版本）
            scrcpy_server_dir = os.path.join(self.tools_dir, "scrcpy-server")
            if os.path.exists(scrcpy_server_dir):
                env.setdefault("SCRCPY_SERVER_PATH", "")

            process = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                startupinfo=startupinfo,
                env=env
            )

            # 等待一小段时间检查是否立即失败
            time.sleep(1)
            if process.poll() is not None:
                err_out = ""
                if process.stderr:
                    err_out = process.stderr.read().decode('utf-8', errors='replace')
                return None, f"scrcpy 启动失败: {err_out[:500]}"

            session_id = self._next_id()
            session = MirrorSession(session_id, session_type, process, device_info)
            with self._lock:
                self.sessions[session_id] = session

            # 启动监控线程
            t = threading.Thread(target=self._monitor_session, args=(session_id,),
                                 daemon=True)
            t.start()

            return session_id, None

        except FileNotFoundError:
            return None, f"找不到 scrcpy 程序: {cmd[0]}"
        except Exception as e:
            return None, f"启动失败: {str(e)}"

    def start_ios_screen(self, uxplay_path, name="PhoneMirror"):
        """启动 iOS 屏幕镜像 (AirPlay)
        返回: (session_id, error_msg)
        """
        try:
            cmd = [uxplay_path, "-n", name]
            startupinfo = None
            if os.name == 'nt':
                startupinfo = subprocess.STARTUPINFO()
                startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW

            process = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                startupinfo=startupinfo
            )

            time.sleep(2)
            if process.poll() is not None:
                err_out = ""
                if process.stderr:
                    err_out = process.stderr.read().decode('utf-8', errors='replace')
                return None, f"UxPlay 启动失败: {err_out[:500]}"

            session_id = self._next_id()
            session = MirrorSession(session_id, "ios_screen", process,
                                     f"iOS 屏幕 [AirPlay-{name}]")
            with self._lock:
                self.sessions[session_id] = session

            t = threading.Thread(target=self._monitor_session, args=(session_id,),
                                 daemon=True)
            t.start()

            return session_id, None

        except FileNotFoundError:
            return None, f"找不到 uxplay 程序: {uxplay_path}"
        except Exception as e:
            return None, f"启动失败: {str(e)}"

    def start_ios_camera(self, url):
        """启动 iOS 摄像头投屏（通过 IP 摄像头 App 的 HTTP 流）
        使用 VLC 或 ffplay 播放 HTTP 视频流
        返回: (session_id, error_msg)
        """
        # 查找 ffplay
        ffplay_path = self._find_player()
        if not ffplay_path:
            return None, "未找到视频播放器（ffplay 或 vlc）"

        try:
            cmd = [ffplay_path, "-i", url, "-framerate", "30",
                   "-video_size", "1280x720"]
            if "vlc" in ffplay_path.lower():
                cmd = [ffplay_path, url]

            startupinfo = None
            if os.name == 'nt':
                startupinfo = subprocess.STARTUPINFO()
                startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW

            process = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                startupinfo=startupinfo
            )

            time.sleep(1)
            if process.poll() is not None:
                err_out = ""
                if process.stderr:
                    err_out = process.stderr.read().decode('utf-8', errors='replace')
                return None, f"播放器启动失败: {err_out[:300]}"

            session_id = self._next_id()
            session = MirrorSession(session_id, "ios_camera", process,
                                     f"iOS 摄像头 [{url}]")
            with self._lock:
                self.sessions[session_id] = session

            t = threading.Thread(target=self._monitor_session, args=(session_id,),
                                 daemon=True)
            t.start()

            return session_id, None

        except FileNotFoundError:
            return None, f"找不到播放器: {ffplay_path}"
        except Exception as e:
            return None, f"启动失败: {str(e)}"

    def _find_player(self):
        """查找可用的视频播放器"""
        # 查 ffplay
        local_ffplay = os.path.join(self.tools_dir, "ffplay.exe")
        if os.path.exists(local_ffplay):
            return local_ffplay
        try:
            result = subprocess.run(["ffplay", "-version"],
                                    capture_output=True, text=True, timeout=5)
            if result.returncode == 0:
                return "ffplay"
        except Exception:
            pass

        # 查 VLC
        vlc_paths = [
            r"C:\Program Files\VideoLAN\VLC\vlc.exe",
            r"C:\Program Files (x86)\VideoLAN\VLC\vlc.exe",
        ]
        for p in vlc_paths:
            if os.path.exists(p):
                return p

        return None

    def stop_session(self, session_id):
        """停止指定会话"""
        with self._lock:
            session = self.sessions.get(session_id)
            if session:
                session.stop()
                del self.sessions[session_id]
                return True
        return False

    def stop_all(self):
        """停止所有会话"""
        with self._lock:
            for session in self.sessions.values():
                session.stop()
            self.sessions.clear()

    def get_active_sessions(self):
        """获取所有活跃会话"""
        result = []
        with self._lock:
            for sid, session in self.sessions.items():
                result.append({
                    "id": sid,
                    "type": session.session_type,
                    "device": session.device_info,
                    "running": session.is_alive(),
                    "duration": int(time.time() - session.start_time)
                })
        return result

    def _monitor_session(self, session_id):
        """监控会话进程，退出时更新状态"""
        session = self.sessions.get(session_id)
        if not session:
            return
        session.process.wait()
        session.running = False
