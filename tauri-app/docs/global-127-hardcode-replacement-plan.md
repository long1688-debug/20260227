# 全局 127.0.0.1 硬编码替换任务清单

> 生成时间：2026-09-23 08:06
> 背景：安卓接收端连上教师端后无法显示直播画面，根因之一是链路中多处以 127.0.0.1 为 IP，导致跨设备通信时手机无法到达。本次已修复直播链路（broadcastStreamInfo 写死 127.0.0.1 + 自动开播触发），但项目中仍存在大量同类硬编码，长期存在隐患。

---

## 一、分类统计

| 模块 | 文件数 | 代码行数 | 优先级 |
|------|--------|----------|--------|
| **前端 (tauri-app/src)** | 19 处 | ~39 行 | 中 |
| **Rust 后端 (src-tauri/src)** | 18 处 | ~30 行 | 高 |
| **Node.js 信令服务 (server)** | 8 处 | ~12 行 | 高 |
| **安卓接收端 (android-receiver)** | 2 处 | ~4 行 | 中 |
| **其他子项目** | 3 处 | ~5 行 | 低 |
| **合计** | **50 处** | **~90 行** | — |

---

## 二、必须替换（P0：影响跨设备通信）

> 说明：127.0.0.1 发给手机/外部设备时不可达，必须替换为真实局域网 IP。

### 2.1 前端（tauri-app/src）

| # | 文件路径 | 行号 | 当前代码 | 用途 | 替换方式 |
|---|----------|------|----------|------|----------|
| P0-1 | `components/TeacherWindow.vue` | 563 | `ws://127.0.0.1:8082/ws` | WebSocket 连接信令服务器 | 改为 `ws://${await getLocalIp()}:8082/ws` 或注入全局 teacherIP |
| P0-2 | `components/TeacherWindow.vue` | 599 | `let teacherIP = '127.0.0.1'` | 接收端注册时的 teacherIP 初始值 | ✅ **已修复**：动态获取局域网 IP |
| P0-3 | `components/teacher-window/panels/ReceiversPanel.vue` | 498 | `this.rcv.teacherIP \|\| '127.0.0.1'` | StreamMgr 推流目标 host | 加运行时校验：若 127.0.0.1 则弹窗提示修改 |
| P0-4 | `components/teacher-window/panels/ReceiversPanel.vue` | 562 | `this.rcv.teacherIP \|\| '127.0.0.1'` | 远程桌面连接 host | 同 P0-3 |
| P0-5 | `components/teacher-window/panels/ReceiversPanel.vue` | 601 | `r.teacherIP \|\| '127.0.0.1'` | RTMP 推流 host | 同 P0-3 |
| P0-6 | `views/ReceiverView.vue` | 190 | `server_ip: window.location.hostname \|\| '127.0.0.1'` | 接收端默认信令服务器 IP | 改为输入框必填，禁止默认值 |
| P0-7 | `views/ReceiverSettings.vue` | 214 | `server_ip: window.location.hostname \|\| '127.0.0.1'` | 设置页默认服务器 IP | 同 P0-6 |

### 2.2 Rust 后端（src-tauri/src）

| # | 文件路径 | 行号 | 当前代码 | 用途 | 替换方式 |
|---|----------|------|----------|------|----------|
| P0-8 | `commands.rs` | 237 | `TcpListener::bind(("127.0.0.1", port))` | 本地服务监听（有 get_local_ip_address 可复用） | 确认是否需外部访问：若是服务端口改为 `0.0.0.0`，内部通信保留 |
| P0-9 | `stream_router.rs` | 211, 216 | `ws://127.0.0.1:8080/webrtc` | WebRTC 信令地址 | 改为动态获取本机 IP：`get_local_ip_address()` |
| P0-10 | `stream_router.rs` | 418, 423 | `ws://127.0.0.1:8080/webrtc` | WebRTC 信令地址（另一分支） | 同 P0-9 |
| P0-11 | `receiver_commands.rs` | 34 | `server_ip: "127.0.0.1".to_string()` | 接收端配置默认值 | 改为 `get_local_ip_address()` |
| P0-12 | `python_inference_manager.rs` | 23 | `service_url: "http://127.0.0.1:8000"` | Python 推理服务地址 | 若推理服务在同一进程：保留；若可独立部署：改为配置注入 |
| P0-13 | `vision_service.rs` | 6 | `const PYTHON_INFERENCE_URL: &str = "http://127.0.0.1:8000"` | 同上（硬编码常量） | 同 P0-12 |
| P0-14 | `rtsp_stream.rs` | 64 | `http://127.0.0.1:{}/stream.mjpg` | RTSP 转 MJPEG 输出 URL | 若本机预览保留；若需外部播放器：改为 `0.0.0.0` 或真实 IP |

### 2.3 Node.js 信令服务（server）

| # | 文件路径 | 行号 | 当前代码 | 用途 | 替换方式 |
|---|----------|------|----------|------|----------|
| P0-15 | `server.js` | 64 | `zlmHost: process.env.ZLM_HOST \|\| '127.0.0.1'` | ZLMediaKit 媒体服务器地址 | 改为动态获取本机局域网 IP 作为默认值（`getLocalIPs` 已存在） |
| P0-16 | `server.js` | 224 | `const zlmHost = CONFIG.zlmHost \|\| '127.0.0.1'` | 运行时取值 | 同 P0-15 |
| P0-17 | `server.js` | 1632 | `127.0.0.1` 替换逻辑 | WebRTC SDP 内网 IP 替换（**已做正确替换**） | ✅ 保留现有逻辑 |

### 2.4 安卓接收端（android-receiver）

| # | 文件路径 | 行号 | 当前代码 | 用途 | 替换方式 |
|---|----------|------|----------|------|----------|
| P0-18 | `src/composables/useReceiverSignaling.ts` | 34-35 | 检测 127.0.0.1 并提示 | 运行时校验 | ✅ **已正确**：拒绝 127.0.0.1 并提示用户输入教师端 IP |
| P0-19 | `src/types/receiver.ts` | 49 | `server_ip: '127.0.0.1'` | 类型默认值 | 改为空字符串 `''`，强制前端输入 |

---

## 三、建议替换（P1：本机内部通信，但存在配置隐患）

> 说明：当前在同一机器上运行，127.0.0.1 可用。但若后续拆分部署（教师端与信令服务分机器），这些会失效。

### 3.1 前端

| # | 文件路径 | 行号 | 当前代码 | 用途 | 风险 |
|---|----------|------|----------|------|------|
| P1-1 | `components/ForcedLivePlayer.vue` | 171 | `window.location.hostname \|\| '127.0.0.1'` | 强制直播播放器 WebSocket | hostname 在 Tauri 中可能是 `tauri.localhost` |
| P1-2 | `components/ServerPanel.vue` | 97 | `window.location.hostname \|\| '127.0.0.1'` | 服务端配置获取 | 同 P1-1 |
| P1-3 | `composables/useNetworkMonitor.js` | 7, 12 | `localhost \|\| 127.0.0.1` 判断 | 网络状态检测 | 条件判断逻辑正确，但硬编码出现在默认值中 |
| P1-4 | `services/apiService.js` | 8 | 同上 | API 服务地址 | 同上 |
| P1-5 | `services/webrtcService.js` | 15 | 同上 | WebRTC 服务地址 | 同上 |
| P1-6 | `stores/studentStore.js` | 13 | 同上 | 学生端服务地址 | 同上 |
| P1-7 | `stores/liveStreamingStore.js` | 65 | `http://127.0.0.1:801/api/getServerConfig` | ZLMediaKit 配置查询 | 若 ZLM 与教师端分机器会失败 |
| P1-8 | `stores/liveStreamingStore.js` | 314, 357 | `http://127.0.0.1:8080/api/live/broadcast` | Node 信令广播（**已修复**） | ✅ **已修复**：写死 127.0.0.1 但加了注释说明 |
| P1-9 | `views/ServerManagement.vue` | 374 | `window.location.hostname \|\| '127.0.0.1'` | 服务端管理 API | hostname 问题 |
| P1-10 | `views/Student.vue` | 171 | `placeholder="127.0.0.1"` | 学生端 IP 输入占位符 | 误导用户 |
| P1-11 | `views/Student.vue` | 619 | `serverIP: window.location.hostname \|\| '127.0.0.1'` | 学生端默认服务器 IP | hostname 问题 |
| P1-12 | `views/Status.vue` | 417-421 | 多个 127.0.0.1 | 健康检查 URL 列表 | 状态页面仅本机展示，但统一替换更整洁 |
| P1-13 | `views/Status.vue` | 536, 617 | `fetch('http://127.0.0.1:8080/...')` | 系统状态/连接查询 | 同 P1-12 |
| P1-14 | `components/VideoPreview.vue` | 2611 | `hostname === '127.0.0.1'` | 条件判断（rtspUrl 替换） | 逻辑正确，属于白名单判断 |
| P1-15 | `components/VideoPreview.vue` | 2979-2980 | `rtsp://127.0.0.1:554`, `http://127.0.0.1:801` | RTSP/HLS 代理地址 | 若代理服务独立部署需替换 |
| P1-16 | `utils/rtsp-proxy-api.js` | 78-79 | `rtsp://127.0.0.1`, `http://127.0.0.1` | 同上 | 同 P1-15 |
| P1-17 | `components/TeacherWindow.vue` | 1266 | `http://127.0.0.1:8080/web` | WebFeatures 基础 URL | 若 Web 服务独立部署需替换 |
| P1-18 | `views/WebFeatures.vue` | 1441, 1486 | `http://127.0.0.1:8080/web`, `http://127.0.0.1:8080/api/coco/stats` | WebFeatures 服务地址 | 同 P1-17 |
| P1-19 | `stores/visionStore.js` | 1473 | `http://127.0.0.1:8000` | 推理服务 API | 若推理服务独立部署需替换 |

### 3.2 Rust 后端

| # | 文件路径 | 行号 | 当前代码 | 用途 | 风险 |
|---|----------|------|----------|------|------|
| P1-20 | `main.rs` | 331 | `Some("127.0.0.1".to_string())` | 服务监听地址默认值 | 仅本地监听，但可改为 `0.0.0.0` 允许局域网访问 |
| P1-21 | `main.rs` | 1534 | `get_local_ip_address().unwrap_or_else(|| "127.0.0.1")` | 兜底回退 | 兜底逻辑正确，但可改为提示用户 |
| P1-22 | `airplay_service.rs` | 70 | `Some("127.0.0.1".to_string())` | AirPlay 服务地址 | 若 AirPlay 需跨设备发现需替换 |
| P1-23 | `airplay_service.rs` | 87 | `get_local_ip_address().unwrap_or_else(|| "127.0.0.1")` | 兜底回退 | 同 P1-21 |
| P1-24 | `live_streaming.rs` | 82 | `get_local_ip().unwrap_or_else(|| "127.0.0.1")` | 兜底回退 | 同 P1-21 |
| P1-25 | `tcp_streaming.rs` | 519-520 | 兜底回退 `127.0.0.1` | `get_local_ip()` 失败回退 | ⚠️ 高优先级：若 UDP 探测失败，推流 URL 变成 127.0.0.1，手机无法播放 |
| P1-26 | `service_registry.rs` | 88 | `TcpStream::connect(("127.0.0.1", port))` | 本地服务发现连接 | 内部通信，保留 |
| P1-27 | `zlmediakit_manager.rs` | 31, 43, 385, 395, 652 | 多处 127.0.0.1 | ZLMediaKit 配置 | 若 ZLM 与教师端分机器需改为配置注入 |
| P1-28 | `stream_proxy.rs` | 62 | `zlmediakit_host: "127.0.0.1".to_string()` | ZLMediaKit 代理主机 | 同 P1-27 |
| P1-29 | `low_latency_player.rs` | 174, 253, 263, 913, 923, 1005 | 多处 127.0.0.1 | 低延迟播放器服务监听 | 若播放器需局域网访问改为 `0.0.0.0` |
| P1-30 | `rtsp_stream.rs` | 148 | `TcpListener::bind(format!("127.0.0.1:{}"))` | RTSP 转 MJPEG 服务监听 | 同 P1-29 |
| P1-31 | `ollama.rs` | 153 | `127.0.0.1:{}` | Ollama 侧车服务环境变量 | 侧车在同一进程，保留 |
| P1-32 | `ollama_client.rs` | 49 | `http://127.0.0.1:{}` | Ollama 客户端 base URL | 同 P1-31 |
| P1-33 | `utils/file_share_server.rs` | 81 | `get_local_ip().unwrap_or_else(|| "127.0.0.1")` | 文件分享服务器兜底 | 同 P1-25 |

### 3.3 Node.js 信令服务

| # | 文件路径 | 行号 | 当前代码 | 用途 | 风险 |
|---|----------|------|----------|------|------|
| P1-34 | `server.js` | 958, 968, 985-986, 1042, 1075, 1113 | 多处 127.0.0.1 | IP 收集与证书 SAN 生成 | 证书生成需包含 127.0.0.1，保留；IP 收集逻辑已正确排除 127.0.0.1 |

---

## 四、可保留（P2：本地内部通信，无跨设备风险）

| # | 文件路径 | 行号 | 当前代码 | 保留理由 |
|---|----------|------|----------|----------|
| P2-1 | `server/check_cert.js` | 59-60 | 检查 SAN 包含 127.0.0.1 | 证书必须包含 127.0.0.1，用于本地 HTTPS |
| P2-2 | `components/VisionAnalysisWindow.vue` | 1974 | dev 模式资产 URL | 仅开发模式使用 |
| P2-3 | `composables/useNetworkMonitor.js` | localhost/127.0.0.1 判断 | 白名单逻辑 | 条件判断正确 |
| P2-4 | `services/mobileScreenService.ts` | 467 | 注释说明避免降级到 127.0.0.1 | 已有正确意识 |
| P2-5 | `ptz/onvif.rs` | 449, 454-455 | ONVIF RTSP URL 替换 | 正确替换 127.0.0.1 为摄像头实际 IP |
| P2-6 | `rtsp_resolver.rs` | 852 | `rtsp://127.0.0.1` 替换 | 正确替换为 fallback_host |
| P2-7 | `video-management-system/vite.config.js` | 16 | Vite 代理 target | 仅开发服务器代理 |
| P2-8 | `video-management-system/tauri.conf.json` | 32 | CSP 策略中的 127.0.0.1 | Tauri 安全策略必需 |
| P2-9 | `teacher-qa-assistant-tauri/download-model.js` | 172, 200 | 代理设置示例 | 仅脚本中的代理示例 |

---

## 五、关键风险与修复建议

### 5.1 最高风险：tcp_streaming.rs 的 get_local_ip() 回退

```rust
// tcp_streaming.rs:509-520
fn get_local_ip() -> String {
    // 尝试通过 UDP socket 获取本机 IP
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    // 回退到 127.0.0.1  ← ⚠️ 问题在此
    "127.0.0.1".to_string()
}
```

**风险**：
- 若运行环境无互联网（UDP 连 8.8.8.8 失败），`get_local_ip()` 返回 127.0.0.1
- 生成的 mjpeg_url 变成 `http://127.0.0.1:190xx/live/canvas.mjpeg`
- 安卓端收到广播后无法连接，画面黑屏

**建议修复**：
```rust
fn get_local_ip() -> String {
    // 1. UDP 探测（优先）
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        // 优先连局域网网关而非公共 DNS
        if socket.connect("192.168.1.1:80").is_ok() || socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && !ip.starts_with("0.") {
                    return ip;
                }
            }
        }
    }
    // 2. 枚举网卡接口
    if let Ok(addrs) = get_if_addrs::get_if_addrs() {
        for addr in addrs {
            let ip = addr.addr.ip().to_string();
            if !ip.starts_with("127.") && !ip.starts_with("0.") && !ip.starts_with("::1") && !ip.contains(":") {
                return ip;
            }
        }
    }
    // 3. 最终回退
    "127.0.0.1".to_string()
}
```

### 5.2 次高风险：StreamMgr / matrix 推流链路

```javascript
// ReceiversPanel.vue:498-499
const pushHost = this.rcv.teacherIP || '127.0.0.1'
const url = `ws://${pushHost}:8080/matrix/${streamId}`
```

**风险**：
- 当 `teacherIP` 未正确设置时，推流到 `ws://127.0.0.1:8080/matrix/...`
- server.js 中没有 `/matrix/` WebSocket 端点（grep 验证），此链路是死路
- 安卓端不消费 matrix 流，永远收不到画面

**建议**：
- 保留 ReceiversPanel 现有逻辑不做大改（功能非本次目标）
- 但需加校验：若 teacherIP 为 127.0.0.1 且接收端为外部设备，阻止推流并提示

### 5.3 中风险：Tauri 中 window.location.hostname

在 Tauri WebView 中，`window.location.hostname` 的值：
- **dev 模式**：`127.0.0.1` 或 `localhost`（正常）
- **生产模式**：`tauri.localhost`（异常！fetch 到 `http://tauri.localhost:8080/...` 会失败）

**已修复**：`broadcastStreamInfo` 已写死 `http://127.0.0.1:8080/api/live/broadcast`
**待处理**：P1-1, P1-2, P1-9, P1-11 等使用 `window.location.hostname` 的位置仍有风险

---

## 六、执行顺序建议

| 阶段 | 目标 | 预估工作量 | 依赖 |
|------|------|------------|------|
| **阶段 1**（已部分完成） | 直播链路紧急修复 | 2 处 | 无 |
| **阶段 2** | tcp_streaming.rs get_local_ip 增强 | 1 处 | 无 |
| **阶段 3** | Rust 后端所有对外地址改为动态 IP | 5 处 | 需确认 get_local_ip_address API |
| **阶段 4** | 前端所有 hostname 兜底改为 127.0.0.1 | 8 处 | 无 |
| **阶段 5** | 安卓端默认 server_ip 改为空字符串 | 1 处 | 需修改 UI 逻辑 |
| **阶段 6** | Node 服务 ZLMediaKit 地址动态化 | 2 处 | 需确认 ZLM 部署方式 |
| **阶段 7** | 清理 StreamMgr matrix 死路链路 | 3 处 | 需确认 ReceiversPanel 设计意图 |

---

## 七、验收标准

完成全部 P0 替换后，应满足：
1. 安卓接收端在**无互联网环境**下也能正确获取教师端局域网 IP
2. 教师端控制台不再出现 `127.0.0.1` 出现在推流 URL、信令地址中的 warn 日志
3. `live_stream_started` 广播中的 `mjpeg_url` 始终为 `http://192.168.x.x:190xx/live/canvas.mjpeg` 格式
4. 安卓端画面加载时间 < 3 秒（接收端连接后自动开播 + 广播链路）

---

*备注：本清单基于代码搜索生成，部分位置需结合运行时行为二次确认。建议按阶段分批实施，每阶段验证后再推进下一阶段。*
