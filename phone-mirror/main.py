"""
手机投屏工具 - 主界面
支持 Android 屏幕镜像/摄像头投屏 + iOS 屏幕镜像/摄像头投屏
"""
import tkinter as tk
from tkinter import ttk, messagebox, simpledialog
import threading
import time
import os

from device_manager import DeviceManager, IOSDeviceManager
from mirror_controller import MirrorController
from dependency_manager import DependencyManager


class PhoneMirrorApp:
    """手机投屏主窗口"""

    def __init__(self):
        self.root = tk.Tk()
        self.root.title("手机投屏工具 - PhoneMirror")
        self.root.geometry("820x620")
        self.root.resizable(True, True)

        # 工具目录
        self.tools_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools")
        os.makedirs(self.tools_dir, exist_ok=True)

        # 初始化模块
        self.device_mgr = DeviceManager(self.tools_dir)
        self.ios_mgr = IOSDeviceManager(self.tools_dir)
        self.mirror_ctrl = MirrorController(self.tools_dir)
        self.dep_mgr = DependencyManager(self.tools_dir)

        # 构建 UI
        self._build_ui()

        # 初始检测
        self.root.after(500, self._check_dependencies)
        self.root.after(800, self._refresh_devices)

        # 定时刷新
        self._refresh_timer = None
        self._schedule_refresh()

    def _build_ui(self):
        """构建界面"""
        # 顶部状态栏
        status_frame = ttk.Frame(self.root, padding=5)
        status_frame.pack(fill=tk.X)

        self.status_label = ttk.Label(status_frame, text="就绪", foreground="green")
        self.status_label.pack(side=tk.LEFT)

        self.dep_label = ttk.Label(status_frame, text="依赖检测中...", foreground="gray")
        self.dep_label.pack(side=tk.RIGHT)

        # 主选项卡
        notebook = ttk.Notebook(self.root)
        notebook.pack(fill=tk.BOTH, expand=True, padx=5, pady=5)

        # === Android 选项卡 ===
        android_frame = ttk.Frame(notebook, padding=10)
        notebook.add(android_frame, text="  Android 投屏  ")

        # 设备列表区域
        dev_lf = ttk.LabelFrame(android_frame, text="已连接设备", padding=8)
        dev_lf.pack(fill=tk.X, pady=(0, 10))

        # 设备树
        columns = ("serial", "model", "state", "connection")
        self.device_tree = ttk.Treeview(dev_lf, columns=columns, show="headings", height=4)
        self.device_tree.heading("serial", text="序列号")
        self.device_tree.heading("model", text="设备型号")
        self.device_tree.heading("state", text="状态")
        self.device_tree.heading("connection", text="连接方式")
        self.device_tree.column("serial", width=160)
        self.device_tree.column("model", width=120)
        self.device_tree.column("state", width=80)
        self.device_tree.column("connection", width=100)
        self.device_tree.pack(fill=tk.X)

        btn_row = ttk.Frame(dev_lf)
        btn_row.pack(fill=tk.X, pady=(5, 0))

        ttk.Button(btn_row, text="刷新设备", command=self._refresh_devices).pack(side=tk.LEFT, padx=(0, 5))
        ttk.Button(btn_row, text="WiFi 连接", command=self._wifi_connect_dialog).pack(side=tk.LEFT, padx=(0, 5))
        ttk.Button(btn_row, text="切换 WiFi 模式", command=self._switch_wifi_mode).pack(side=tk.LEFT)

        # 投屏操作区域
        mirror_lf = ttk.LabelFrame(android_frame, text="投屏操作", padding=8)
        mirror_lf.pack(fill=tk.X, pady=(0, 10))

        # 屏幕镜像
        row1 = ttk.Frame(mirror_lf)
        row1.pack(fill=tk.X, pady=3)
        ttk.Label(row1, text="屏幕镜像:", width=12).pack(side=tk.LEFT)
        ttk.Label(row1, text="分辨率:").pack(side=tk.LEFT, padx=(10, 3))
        self.res_var = tk.StringVar(value="自动")
        res_cb = ttk.Combobox(row1, textvariable=self.res_var, width=10,
                              values=["自动", "1920x1080", "1280x720", "960x540"])
        res_cb.pack(side=tk.LEFT, padx=(0, 10))
        ttk.Label(row1, text="码率:").pack(side=tk.LEFT, padx=(0, 3))
        self.bitrate_var = tk.StringVar(value="8M")
        bitrate_cb = ttk.Combobox(row1, textvariable=self.bitrate_var, width=8,
                                  values=["2M", "4M", "8M", "16M", "20M"])
        bitrate_cb.pack(side=tk.LEFT, padx=(0, 10))
        ttk.Button(row1, text="开始屏幕投屏", command=self._start_android_screen).pack(side=tk.RIGHT)

        # 摄像头投屏
        row2 = ttk.Frame(mirror_lf)
        row2.pack(fill=tk.X, pady=3)
        ttk.Label(row2, text="摄像头投屏:", width=12).pack(side=tk.LEFT)
        ttk.Label(row2, text="摄像头:").pack(side=tk.LEFT, padx=(10, 3))
        self.camera_id_var = tk.StringVar(value="0（后置）")
        camera_cb = ttk.Combobox(row2, textvariable=self.camera_id_var, width=12,
                                 values=["0（后置）", "1（前置）", "2（外置）"])
        camera_cb.pack(side=tk.LEFT, padx=(0, 10))
        ttk.Label(row2, text="分辨率:").pack(side=tk.LEFT, padx=(0, 3))
        self.cam_res_var = tk.StringVar(value="1280x720")
        cam_res_cb = ttk.Combobox(row2, textvariable=self.cam_res_var, width=12,
                                  values=["1920x1080", "1280x720", "960x540", "640x480"])
        cam_res_cb.pack(side=tk.LEFT, padx=(0, 10))
        ttk.Button(row2, text="开始摄像头投屏", command=self._start_android_camera).pack(side=tk.RIGHT)

        # === iOS 选项卡 ===
        ios_frame = ttk.Frame(notebook, padding=10)
        notebook.add(ios_frame, text="  iOS 投屏  ")

        # AirPlay 屏幕镜像
        ios_screen_lf = ttk.LabelFrame(ios_frame, text="屏幕镜像 (AirPlay)", padding=8)
        ios_screen_lf.pack(fill=tk.X, pady=(0, 10))

        ios_info = ttk.Label(ios_screen_lf,
                             text="使用 AirPlay 协议将 iPhone/iPad 屏幕投射到电脑\n"
                                  "前提: 手机和电脑在同一 WiFi 网络下",
                             wraplength=600, justify=tk.LEFT, foreground="gray")
        ios_info.pack(anchor=tk.W, pady=(0, 8))

        airplay_row = ttk.Frame(ios_screen_lf)
        airplay_row.pack(fill=tk.X)
        ttk.Label(airplay_row, text="设备名称:").pack(side=tk.LEFT, padx=(0, 3))
        self.airplay_name_var = tk.StringVar(value="PhoneMirror")
        ttk.Entry(airplay_row, textvariable=self.airplay_name_var, width=20).pack(side=tk.LEFT, padx=(0, 10))
        ttk.Button(airplay_row, text="启动 AirPlay 接收", command=self._start_ios_screen).pack(side=tk.LEFT)
        self.ios_screen_status = ttk.Label(airplay_row, text="", foreground="orange")
        self.ios_screen_status.pack(side=tk.LEFT, padx=(10, 0))

        # iOS 摄像头
        ios_cam_lf = ttk.LabelFrame(ios_frame, text="摄像头投屏 (IP 摄像头)", padding=8)
        ios_cam_lf.pack(fill=tk.X, pady=(0, 10))

        cam_info = ttk.Label(ios_cam_lf,
                             text="在 iPhone 上安装「IP 摄像头」App（如 iCam、EpocCam），\n"
                                  "获取 HTTP 视频流地址后填入下方",
                             wraplength=600, justify=tk.LEFT, foreground="gray")
        cam_info.pack(anchor=tk.W, pady=(0, 8))

        cam_row = ttk.Frame(ios_cam_lf)
        cam_row.pack(fill=tk.X)
        ttk.Label(cam_row, text="视频流地址:").pack(side=tk.LEFT, padx=(0, 3))
        self.ios_cam_url_var = tk.StringVar(value="http://192.168.1.xxx:8080/video")
        ttk.Entry(cam_row, textvariable=self.ios_cam_url_var, width=40).pack(side=tk.LEFT, padx=(0, 10))
        ttk.Button(cam_row, text="开始播放", command=self._start_ios_camera).pack(side=tk.LEFT)

        # === 会话管理选项卡 ===
        session_frame = ttk.Frame(notebook, padding=10)
        notebook.add(session_frame, text="  运行中的投屏  ")

        columns2 = ("id", "type", "device", "duration", "status")
        self.session_tree = ttk.Treeview(session_frame, columns=columns2, show="headings", height=8)
        self.session_tree.heading("id", text="会话ID")
        self.session_tree.heading("type", text="类型")
        self.session_tree.heading("device", text="设备")
        self.session_tree.heading("duration", text="时长")
        self.session_tree.heading("status", text="状态")
        self.session_tree.column("id", width=60)
        self.session_tree.column("type", width=120)
        self.session_tree.column("device", width=200)
        self.session_tree.column("duration", width=80)
        self.session_tree.column("status", width=80)
        self.session_tree.pack(fill=tk.BOTH, expand=True)

        sess_btn_row = ttk.Frame(session_frame)
        sess_btn_row.pack(fill=tk.X, pady=(5, 0))
        ttk.Button(sess_btn_row, text="刷新", command=self._refresh_sessions).pack(side=tk.LEFT, padx=(0, 5))
        ttk.Button(sess_btn_row, text="停止选中", command=self._stop_selected_session).pack(side=tk.LEFT, padx=(0, 5))
        ttk.Button(sess_btn_row, text="停止全部", command=self._stop_all_sessions).pack(side=tk.LEFT)

        # === 依赖管理选项卡 ===
        dep_frame = ttk.Frame(notebook, padding=10)
        notebook.add(dep_frame, text="  工具管理  ")

        ttk.Label(dep_frame, text="外部工具依赖管理",
                  font=("", 11, "bold")).pack(anchor=tk.W, pady=(0, 10))

        self.dep_items = {}
        for name, info in {
            "scrcpy": "Android 投屏核心工具（必须）",
            "adb": "Android 调试桥（必须，scrcpy 依赖）",
            "uxplay": "iOS AirPlay 接收端（iOS 屏幕镜像需要）",
            "ffmpeg": "视频播放器含 ffplay（iOS 摄像头需要）"
        }.items():
            row = ttk.Frame(dep_frame)
            row.pack(fill=tk.X, pady=3)
            ttk.Label(row, text=f"{name}:", width=10).pack(side=tk.LEFT)
            status_lbl = ttk.Label(row, text="检测中...", width=12)
            status_lbl.pack(side=tk.LEFT, padx=(0, 10))
            ttk.Label(row, text=info, foreground="gray").pack(side=tk.LEFT, padx=(0, 10))
            install_btn = ttk.Button(row, text="下载安装", width=10)
            install_btn.pack(side=tk.RIGHT)
            self.dep_items[name] = {
                "status_lbl": status_lbl,
                "install_btn": install_btn,
                "row": row
            }
            install_btn.config(command=lambda n=name: self._install_tool(n))

        # 底部日志区
        log_frame = ttk.LabelFrame(self.root, text="日志", padding=3)
        log_frame.pack(fill=tk.X, padx=5, pady=(0, 5))

        self.log_text = tk.Text(log_frame, height=4, wrap=tk.WORD, state=tk.DISABLED,
                                font=("Consolas", 9))
        self.log_text.pack(fill=tk.X)

    def _log(self, msg):
        """输出日志"""
        timestamp = time.strftime("%H:%M:%S")
        line = f"[{timestamp}] {msg}\n"
        self.log_text.config(state=tk.NORMAL)
        self.log_text.insert(tk.END, line)
        self.log_text.see(tk.END)
        self.log_text.config(state=tk.DISABLED)

    def _set_status(self, text, color="green"):
        """更新状态栏"""
        self.status_label.config(text=text, foreground=color)

    # === 依赖检测 ===

    def _check_dependencies(self):
        """检测所有依赖"""
        results = self.dep_mgr.check_all()
        available = 0
        total = len(results)
        for name, info in results.items():
            item = self.dep_items.get(name)
            if not item:
                continue
            if info["available"]:
                item["status_lbl"].config(text="已安装", foreground="green")
                item["install_btn"].config(state=tk.DISABLED, text="已安装")
                available += 1
            else:
                item["status_lbl"].config(text="未安装", foreground="red")
                item["install_btn"].config(state=tk.NORMAL, text="下载安装")

        self.dep_label.config(text=f"依赖: {available}/{total} 已就绪",
                              foreground="green" if available >= 2 else "orange")
        self._log(f"依赖检测完成: {available}/{total} 已就绪")

        # 更新 device manager 的路径
        self.device_mgr.tools_dir = self.tools_dir
        self.device_mgr.adb_path = self.device_mgr._find_adb()

    def _install_tool(self, name):
        """安装指定工具"""
        item = self.dep_items.get(name)
        if item:
            item["install_btn"].config(state=tk.DISABLED, text="下载中...")
            item["status_lbl"].config(text="下载中...", foreground="orange")

        self._log(f"开始下载 {name}...")

        def progress(downloaded, total, status_text):
            short_text = status_text[:20] if status_text else ""
            self.root.after(0, lambda: item["status_lbl"].config(text=short_text))

        def do_install():
            success, msg = self.dep_mgr.download_tool(name, progress)
            self.root.after(0, lambda: self._on_install_done(name, success, msg))

        threading.Thread(target=do_install, daemon=True).start()

    def _on_install_done(self, name, success, msg):
        """安装完成回调"""
        self._log(msg)
        self._check_dependencies()

    # === Android 设备管理 ===

    def _refresh_devices(self):
        """刷新设备列表"""
        # 清空
        for item in self.device_tree.get_children():
            self.device_tree.delete(item)

        if not self.device_mgr.is_adb_available():
            self.device_tree.insert("", tk.END, values=("", "", "ADB 未安装", ""))
            self._set_status("ADB 未安装，请先在工具管理中安装", "red")
            return

        devices = self.device_mgr.get_devices()
        if not devices:
            self.device_tree.insert("", tk.END, values=("", "未检测到设备", "", ""))
            self._set_status("未检测到 Android 设备，请连接手机", "orange")
            return

        for dev in devices:
            conn = "WiFi" if ":" in dev["serial"] else "USB"
            state_text = {
                "device": "已连接",
                "offline": "离线",
                "unauthorized": "未授权"
            }.get(dev["state"], dev["state"])
            self.device_tree.insert("", tk.END, values=(
                dev["serial"], dev["model"], state_text, conn
            ))

        self._set_status(f"检测到 {len(devices)} 个 Android 设备", "green")
        self._log(f"检测到 {len(devices)} 个 Android 设备")

    def _get_selected_device(self):
        """获取选中的设备序列号"""
        selected = self.device_tree.selection()
        if not selected:
            messagebox.showwarning("提示", "请先在设备列表中选择一个设备")
            return None
        values = self.device_tree.item(selected[0], "values")
        serial = values[0]
        if not serial or serial in ("未检测到设备", ""):
            messagebox.showwarning("提示", "请选择有效的设备")
            return None
        return serial

    def _wifi_connect_dialog(self):
        """WiFi 连接对话框"""
        dialog = tk.Toplevel(self.root)
        dialog.title("WiFi 连接设备")
        dialog.geometry("350x160")
        dialog.resizable(False, False)
        dialog.transient(self.root)
        dialog.grab_set()

        ttk.Label(dialog, text="输入手机 IP 地址:").pack(pady=(15, 5))
        ip_var = tk.StringVar()
        ip_entry = ttk.Entry(dialog, textvariable=ip_var, width=25)
        ip_entry.pack(pady=5)
        ip_entry.focus_set()

        ttk.Label(dialog, text="端口 (默认 5555):", foreground="gray").pack()
        port_var = tk.StringVar(value="5555")
        ttk.Entry(dialog, textvariable=port_var, width=10).pack(pady=5)

        def do_connect():
            ip = ip_var.get().strip()
            port = port_var.get().strip() or "5555"
            if not ip:
                messagebox.showwarning("提示", "请输入 IP 地址")
                return
            self._log(f"正在连接 {ip}:{port}...")
            success, msg = self.device_mgr.connect_wifi(ip, int(port))
            self._log(msg)
            if success:
                self._set_status(msg, "green")
                dialog.destroy()
                self._refresh_devices()
            else:
                messagebox.showerror("连接失败", msg)
                self._set_status(msg, "red")

        ttk.Button(dialog, text="连接", command=do_connect).pack(pady=10)

    def _switch_wifi_mode(self):
        """将 USB 设备切换到 WiFi 模式"""
        serial = self._get_selected_device()
        if not serial:
            return
        if ":" in serial:
            messagebox.showinfo("提示", "该设备已通过 WiFi 连接")
            return

        self._log(f"正在将设备 {serial} 切换到 WiFi 模式...")
        self._set_status("正在切换 WiFi 模式...", "orange")

        def do_switch():
            # 获取设备 IP
            ip = self.device_mgr.get_device_ip(serial)
            if not ip:
                self.root.after(0, lambda: messagebox.showerror("错误",
                    "无法获取设备 WiFi IP，请确认设备已连接 WiFi"))
                self.root.after(0, lambda: self._set_status("获取设备 IP 失败", "red"))
                return

            # 启用 TCP/IP
            success, msg = self.device_mgr.enable_tcpip(serial, 5555)
            if not success:
                self.root.after(0, lambda: messagebox.showerror("错误", msg))
                self.root.after(0, lambda: self._set_status(msg, "red"))
                return

            # 通过 WiFi 连接
            time.sleep(1)
            success2, msg2 = self.device_mgr.connect_wifi(ip, 5555)
            self.root.after(0, lambda: self._log(msg2))
            if success2:
                self.root.after(0, lambda: self._set_status(
                    f"WiFi 模式已启用: {ip}:5555", "green"))
                self.root.after(0, self._refresh_devices)
            else:
                self.root.after(0, lambda: messagebox.showerror("连接失败", msg2))
                self.root.after(0, lambda: self._set_status(msg2, "red"))

        threading.Thread(target=do_switch, daemon=True).start()

    # === Android 投屏 ===

    def _start_android_screen(self):
        """开始 Android 屏幕投屏"""
        serial = self._get_selected_device()
        if not serial:
            return

        scrcpy_path = self.device_mgr.get_scrcpy_path()
        if not scrcpy_path:
            messagebox.showerror("错误", "scrcpy 未安装，请先在「工具管理」中安装")
            return

        adb_path = self.device_mgr.adb_path
        res = self.res_var.get()
        max_size = 0
        if res != "自动":
            try:
                max_size = max(int(x) for x in res.split("x"))
            except Exception:
                pass

        bitrate = self.bitrate_var.get()

        self._log(f"启动屏幕投屏: {serial}")
        self._set_status("正在启动屏幕投屏...", "orange")

        session_id, error = self.mirror_ctrl.start_android_screen(
            serial, adb_path, scrcpy_path,
            max_size=max_size, bitrate=bitrate
        )

        if error:
            self._log(f"屏幕投屏失败: {error}")
            self._set_status(f"启动失败: {error[:50]}", "red")
            messagebox.showerror("启动失败", error)
        else:
            self._log(f"屏幕投屏已启动 (会话 #{session_id})")
            self._set_status(f"屏幕投屏运行中 (#{session_id})", "green")

    def _start_android_camera(self):
        """开始 Android 摄像头投屏"""
        serial = self._get_selected_device()
        if not serial:
            return

        scrcpy_path = self.device_mgr.get_scrcpy_path()
        if not scrcpy_path:
            messagebox.showerror("错误", "scrcpy 未安装，请先在「工具管理」中安装")
            return

        adb_path = self.device_mgr.adb_path
        camera_id_str = self.camera_id_var.get()
        camera_id = camera_id_str.split("（")[0] if "（" in camera_id_str else None
        cam_res = self.cam_res_var.get() if self.cam_res_var.get() != "自动" else None

        self._log(f"启动摄像头投屏: {serial}, camera={camera_id}")
        self._set_status("正在启动摄像头投屏...", "orange")

        session_id, error = self.mirror_ctrl.start_android_camera(
            serial, adb_path, scrcpy_path,
            camera_id=camera_id, resolution=cam_res
        )

        if error:
            self._log(f"摄像头投屏失败: {error}")
            self._set_status(f"启动失败: {error[:50]}", "red")
            messagebox.showerror("启动失败", error)
        else:
            self._log(f"摄像头投屏已启动 (会话 #{session_id})")
            self._set_status(f"摄像头投屏运行中 (#{session_id})", "green")

    # === iOS 投屏 ===

    def _start_ios_screen(self):
        """启动 iOS 屏幕镜像"""
        uxplay_path = self.ios_mgr.find_uxplay()
        if not uxplay_path:
            messagebox.showerror("错误", "UxPlay 未安装，请先在「工具管理」中安装")
            return

        name = self.airplay_name_var.get().strip() or "PhoneMirror"

        self._log(f"启动 AirPlay 接收端: {name}")
        self._set_status("正在启动 AirPlay...", "orange")
        self.ios_screen_status.config(text="启动中...", foreground="orange")

        session_id, error = self.mirror_ctrl.start_ios_screen(uxplay_path, name)

        if error:
            self._log(f"AirPlay 启动失败: {error}")
            self._set_status(f"启动失败: {error[:50]}", "red")
            self.ios_screen_status.config(text="失败", foreground="red")
            messagebox.showerror("启动失败", error)
        else:
            self._log(f"AirPlay 已启动 (会话 #{session_id})")
            self._set_status(f"AirPlay 运行中 (#{session_id})", "green")
            self.ios_screen_status.config(
                text="已启动 - 请在 iPhone 控制中心选择屏幕镜像", foreground="green")

    def _start_ios_camera(self):
        """启动 iOS 摄像头投屏"""
        url = self.ios_cam_url_var.get().strip()
        if not url or "xxx" in url:
            messagebox.showwarning("提示",
                "请输入有效的视频流地址\n"
                "例如: http://192.168.1.100:8080/video")
            return

        self._log(f"播放 iOS 摄像头流: {url}")
        self._set_status("正在打开视频流...", "orange")

        session_id, error = self.mirror_ctrl.start_ios_camera(url)

        if error:
            self._log(f"播放失败: {error}")
            self._set_status(f"播放失败: {error[:50]}", "red")
            messagebox.showerror("启动失败", error)
        else:
            self._log(f"iOS 摄像头播放已启动 (会话 #{session_id})")
            self._set_status(f"摄像头播放中 (#{session_id})", "green")

    # === 会话管理 ===

    def _refresh_sessions(self):
        """刷新会话列表"""
        for item in self.session_tree.get_children():
            self.session_tree.delete(item)

        sessions = self.mirror_ctrl.get_active_sessions()
        type_names = {
            "android_screen": "Android 屏幕",
            "android_camera": "Android 摄像头",
            "ios_screen": "iOS 屏幕(AirPlay)",
            "ios_camera": "iOS 摄像头"
        }

        for s in sessions:
            mins, secs = divmod(s["duration"], 60)
            duration_str = f"{mins:02d}:{secs:02d}"
            status_str = "运行中" if s["running"] else "已停止"
            self.session_tree.insert("", tk.END, values=(
                s["id"],
                type_names.get(s["type"], s["type"]),
                s["device"],
                duration_str,
                status_str
            ))

        if not sessions:
            self.session_tree.insert("", tk.END, values=("", "无活跃投屏会话", "", "", ""))

    def _stop_selected_session(self):
        """停止选中的会话"""
        selected = self.session_tree.selection()
        if not selected:
            messagebox.showwarning("提示", "请先选择一个会话")
            return
        values = self.session_tree.item(selected[0], "values")
        try:
            session_id = int(values[0])
        except (ValueError, IndexError):
            return

        self.mirror_ctrl.stop_session(session_id)
        self._log(f"已停止会话 #{session_id}")
        self._set_status(f"会话 #{session_id} 已停止", "orange")
        self._refresh_sessions()

    def _stop_all_sessions(self):
        """停止所有会话"""
        if not self.mirror_ctrl.sessions:
            return
        self.mirror_ctrl.stop_all()
        self._log("已停止所有投屏会话")
        self._set_status("所有会话已停止", "orange")
        self._refresh_sessions()

    # === 定时刷新 ===

    def _schedule_refresh(self):
        """定时刷新会话状态"""
        self._refresh_sessions()
        self._refresh_timer = self.root.after(3000, self._schedule_refresh)

    def run(self):
        """运行应用"""
        self.root.protocol("WM_DELETE_WINDOW", self._on_close)
        self.root.mainloop()

    def _on_close(self):
        """关闭窗口"""
        if self.mirror_ctrl.sessions:
            if not messagebox.askyesno("确认", "还有投屏会话在运行，确定退出吗？"):
                return
        self.mirror_ctrl.stop_all()
        if self._refresh_timer:
            self.root.after_cancel(self._refresh_timer)
        self.root.destroy()


if __name__ == "__main__":
    app = PhoneMirrorApp()
    app.run()
