# 双向教师远程互动功能

## 功能概述

实现了两个教师端之间的双向视频互动功能，支持：
- ✅ P2P 视频通话（基于 WebRTC）
- ✅ 双画面布局（本地 + 远程）
- ✅ 自动信号源注册
- ✅ 音视频同步传输

## 使用步骤

### 教师 A 端（发起方）

1. 打开教师示教窗口
2. 点击工具栏的 **"远程互动"** 按钮
3. 在弹出的对话框中点击 **"生成"** 按钮，系统会生成一个会议ID
4. 将会议ID告知教师 B（可通过微信、QQ等）
5. 点击 **"连接"** 按钮加入会议
6. 等待教师 B 加入

### 教师 B 端（加入方）

1. 打开教师示教窗口
2. 点击工具栏的 **"远程互动"** 按钮
3. 在弹出的对话框中输入教师 A 提供的会议ID
4. 点击 **"连接"** 按钮加入会议
5. 连接成功后，系统会自动切换到双画面布局

## 连接成功后

- **画面 1**：显示本地教师的摄像头画面
- **画面 2**：显示远程教师的视频流
- 系统自动切换到 **2分屏布局**
- 远程视频流自动注册为本地信号源

## 断开连接

- 点击工具栏的 **"远程互动中"** 按钮
- 或在远程互动组件中点击 **"断开连接"**

## 技术实现

### 核心组件

1. **RemoteTeacherInteraction.vue** - 远程互动主组件
   - 连接对话框
   - WebRTC 连接管理
   - 远程流注册

2. **VideoOperationToolbar.vue** - 工具栏
   - 添加远程互动按钮
   - 显示连接状态

3. **TeacherWindow.vue** - 教师主窗口
   - 集成远程互动组件
   - 处理远程流事件

### 数据流

```
教师A ──WebRTC──> 信令服务器 <──WebRTC── 教师B
   │                                       │
   ├─ 画面1: 本地摄像头                     ├─ 画面1: 本地摄像头
   └─ 画面2: 教师B视频流                    └─ 画面2: 教师A视频流
```

### 关键代码

```javascript
// 1. 初始化 WebRTC
await webrtcService.initialize()

// 2. 获取本地流
await webrtcService.getLocalStream({ video: true, audio: true })

// 3. 加入会议
await webrtcService.joinMeeting({
  id: meetingId,
  name: `教师互动-${meetingId}`,
  password: meetingPassword
})

// 4. 监听远程流
webrtcService.onRemoteStream = (peerId, stream) => {
  // 注册为信号源
  addSource(remoteSource)

  // 切换到2分屏
  setLayout(LAYOUT_INDICES.LAYOUT_2)

  // 设置画面2为远程流
  setCanvasSource(2, remoteSource)
}
```

## 注意事项

1. **信令服务器必须运行**
   - 默认地址：`ws://localhost:8082/webrtc`
   - 启动命令：`node server/webrtc-signaling-server.js`

2. **网络要求**
   - 两个教师端需要能够互相访问（同一局域网或公网）
   - 使用 STUN 服务器进行 NAT 穿透

3. **浏览器要求**
   - 需要支持 WebRTC 的现代浏览器
   - 需要允许摄像头和麦克风权限

4. **性能优化**
   - 视频分辨率：1920x1080
   - 帧率：30fps
   - 音频：回声消除 + 噪音抑制

## 故障排查

### 连接失败
- 检查信令服务器是否运行
- 检查网络连接
- 查看浏览器控制台错误信息

### 无视频画面
- 检查摄像头权限
- 确认摄像头未被其他应用占用
- 检查 WebRTC 连接状态

### 无音频
- 检查麦克风权限
- 检查系统音频设置
- 确认音频轨道已添加

## 扩展功能（可选）

- [ ] 屏幕共享
- [ ] 实时批注同步
- [ ] 多人会议（>2人）
- [ ] 会议录制
- [ ] 虚拟背景
- [ ] 美颜滤镜
