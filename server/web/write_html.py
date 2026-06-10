content = '''<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no">
  <title>投屏到教室</title>
  <style>
    * { margin: 0; padding: 0; box-sizing: border-box; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      background: #1a1a2e;
      color: #fff;
      min-height: 100vh;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
    }
    .container { max-width: 480px; width: 100%; padding: 20px; text-align: center; }
    h1 { font-size: 22px; margin-bottom: 8px; }
    .subtitle { color: #8888aa; font-size: 14px; margin-bottom: 24px; }

    .status-card {
      background: rgba(255,255,255,0.06);
      border-radius: 16px;
      padding: 24px;
      margin-bottom: 20px;
    }
    .status-icon { font-size: 48px; margin-bottom: 12px; }
    .status-text { font-size: 16px; margin-bottom: 4px; }
    .status-detail { font-size: 13px; color: #8888aa; }

    .preview-container {
      position: relative;
      width: 100%;
      aspect-ratio: 16/9;
      background: #000;
      border-radius: 12px;
      overflow: hidden;
      margin-bottom: 20px;
      display: none;
    }
    .preview-container video {
      width: 100%;
      height: 100%;
      object-fit: contain;
    }
    .preview-label {
      position: absolute;
      top: 8px;
      left: 8px;
      background: rgba(0,0,0,0.6);
      padding: 4px 10px;
      border-radius: 6px;
      font-size: 12px;
    }
    .live-dot {
      display: inline-block;
      width: 8px;
      height: 8px;
      background: #ff4444;
      border-radius: 50%;
      margin-right: 4px;
      animation: blink 1s infinite;
    }
    @keyframes blink { 0%,100% { opacity: 1; } 50% { opacity: 0.3; } }

    .btn {
      display: block;
      width: 100%;
      padding: 14px;
      border: none;
      border-radius: 12px;
      font-size: 16px;
      font-weight: 600;
      cursor: pointer;
      transition: all 0.2s;
    }
    .btn-primary { background: #4f46e5; color: #fff; }
    .btn-primary:hover { background: #4338ca; }
    .btn-primary:disabled { background: #333; color: #666; cursor: not-allowed; }
    .btn-danger { background: #dc2626; color: #fff; margin-top: 12px; }
    .btn-danger:hover { background: #b91c1c; }

    .options { margin: 16px 0; text-align: left; }
    .option-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 10px 0;
      border-bottom: 1px solid rgba(255,255,255,0.06);
    }
    .option-label { font-size: 14px; }

    .mode-selector {
      display: flex;
      gap: 8px;
      margin-bottom: 20px;
    }
    .mode-btn {
      flex: 1;
      padding: 12px;
      border: 2px solid rgba(255,255,255,0.1);
      border-radius: 12px;
      background: rgba(255,255,255,0.06);
      color: #8888aa;
      font-size: 14px;
      cursor: pointer;
      transition: all 0.2s;
    }
    .mode-btn.active {
      border-color: #4f46e5;
      background: rgba(79,70,229,0.2);
      color: #fff;
    }
    .mode-btn i { font-size: 20px; display: block; margin-bottom: 4px; }

    .toggle {
      position: relative;
      width: 44px;
      height: 24px;
      background: #333;
      border-radius: 12px;
      cursor: pointer;
      transition: background 0.2s;
    }
    .toggle.active { background: #4f46e5; }
    .toggle::after {
      content: "";
      position: absolute;
      top: 2px;
      left: 2px;
      width: 20px;
      height: 20px;
      background: #fff;
      border-radius: 50%;
      transition: transform 0.2s;
    }
    .toggle.active::after { transform: translateX(20px); }

    .info-box {
      background: rgba(79,70,229,0.1);
      border: 1px solid rgba(79,70,229,0.3);
      border-radius: 10px;
      padding: 12px;
      font-size: 13px;
      margin: 12px 0;
      text-align: left;
    }

    .error-box {
      background: rgba(220,38,38,0.1);
      border: 1px solid rgba(220,38,38,0.3);
      border-radius: 10px;
      padding: 12px;
      font-size: 13px;
      margin: 12px 0;
      text-align: left;
      display: none;
    }

    .wechat-alert {
      background: linear-gradient(135deg, #07c160 0%, #10b981 100%);
      border-radius: 12px;
      padding: 20px;
      margin-bottom: 20px;
      text-align: center;
    }
    .wechat-alert .alert-icon { font-size: 48px; margin-bottom: 12px; }
    .wechat-alert .alert-title { font-size: 18px; font-weight: 600; margin-bottom: 8px; }
    .wechat-alert .alert-desc { font-size: 14px; opacity: 0.9; line-height: 1.6; }
    .wechat-alert .alert-btn {
      display: inline-block;
      margin-top: 16px;
      padding: 10px 24px;
      background: rgba(255,255,255,0.2);
      border-radius: 20px;
      font-size: 14px;
      font-weight: 600;
      text-decoration: none;
      color: #fff;
    }

    .loading-overlay {
      position: fixed;
      top: 0;
      left: 0;
      right: 0;
      bottom: 0;
      background: rgba(26,26,46,0.9);
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      z-index: 1000;
    }
    .loading-spinner {
      width: 40px;
      height: 40px;
      border: 3px solid rgba(255,255,255,0.1);
      border-top-color: #4f46e5;
      border-radius: 50%;
      animation: spin 1s linear infinite;
      margin-bottom: 16px;
    }
    @keyframes spin { to { transform: rotate(360deg); } }
    .loading-text { font-size: 14px; color: #8888aa; }
  </style>
</head>
<body>
  <div class="loading-overlay" id="loading-overlay">
    <div class="loading-spinner"></div>
    <div class="loading-text" id="loading-text">正在连接教师端...</div>
  </div>

  <div class="container" id="main-container" style="display:none;">
    <h1>📲 投屏到教室</h1>
    <p class="subtitle">将您的手机屏幕或摄像头实时分享到教室大屏</p>

    <div class="wechat-alert" id="wechat-alert" style="display:none;">
      <div class="alert-icon">⚠️</div>
      <div class="alert-title">无法在微信/QQ 中使用</div>
      <div class="alert-desc">
        微信/QQ 内置浏览器不支持屏幕共享和摄像头功能。<br>
        请点击右上角 ⋯ 菜单，选择「在浏览器中打开」。
      </div>
      <a href="#" class="alert-btn" onclick="window.location.reload(); return false;">刷新重试</a>
    </div>

    <div id="state-disconnected">
      <div class="status-card">
        <div class="status-icon">📱</div>
        <div class="status-text">准备投屏</div>
        <div class="status-detail">点击下方按钮开始投屏</div>
      </div>

      <div class="mode-selector">
        <button class="mode-btn active" id="mode-screen" onclick="selectMode('screen')">
          <i>🖥️</i>屏幕共享
        </button>
        <button class="mode-btn" id="mode-camera" onclick="selectMode('camera')">
          <i>📷</i>摄像头
        </button>
      </div>

      <div class="options">
        <div class="option-row">
          <span class="option-label">🎙️ 共享麦克风</span>
          <div class="toggle" id="toggle-audio" onclick="this.classList.toggle('active')"></div>
        </div>
      </div>

      <div class="info-box">
        💡 提示：投屏时手机内容将实时显示在教室大屏上。请确保手机和教室电脑在同一WiFi网络下。
      </div>

      <div class="error-box" id="error-box"></div>

      <button class="btn btn-primary" id="btn-start" onclick="startCast()">
        开始投屏
      </button>
    </div>

    <div id="state-casting" style="display:none;">
      <div class="preview-container" id="preview-container">
        <video id="preview-video" autoplay muted playsinline></video>
        <div class="preview-label"><span class="live-dot"></span>投屏中</div>
      </div>

      <div class="status-card">
        <div class="status-icon">🔴</div>
        <div class="status-text" id="casting-status">正在投屏...</div>
        <div class="status-detail" id="casting-detail"></div>
      </div>

      <button class="btn btn-danger" onclick="stopCast()">
        停止投屏
      </button>
    </div>
  </div>

  <script>
    function isWeChatBrowser() {
      const ua = navigator.userAgent.toLowerCase();
      return ua.includes("micromessenger") || ua.includes("wechat");
    }

    function isQQBrowser() {
      const ua = navigator.userAgent.toLowerCase();
      return ua.includes("qq") && !ua.includes("mqqbrowser");
    }

    const params = new URLSearchParams(window.location.search);
    let sessionId = params.get("session") || "";
    const serverIp = params.get("ip") || window.location.hostname;
    const serverPort = params.get("port") || window.location.port || "8080";
    let webrtcPushUrl = params.get("push") || "";

    let pc = null;
    let localStream = null;
    let statsInterval = null;
    let currentMode = "screen";
    let castInfo = null;

    async function init() {
      if (isWeChatBrowser() || isQQBrowser()) {
        document.getElementById("loading-overlay").style.display = "none";
        document.getElementById("main-container").style.display = "block";
        document.getElementById("wechat-alert").style.display = "block";
        document.getElementById("btn-start").disabled = true;
        return;
      }

      try {
        document.getElementById("loading-text").textContent = "正在创建投屏会话...";
        await createSession();
        document.getElementById("loading-overlay").style.display = "none";
        document.getElementById("main-container").style.display = "block";
      } catch (error) {
        document.getElementById("loading-text").textContent = "连接失败";
        console.error("[投屏] 初始化失败:", error);
        setTimeout(() => {
          document.getElementById("loading-overlay").style.display = "none";
          document.getElementById("main-container").style.display = "block";
          document.getElementById("error-box").style.display = "block";
          document.getElementById("error-box").textContent = "连接教师端失败: " + error.message;
        }, 2000);
      }
    }

    async function createSession() {
      const deviceName = navigator.userAgent.includes("Android") ? "Android设备" :
                         navigator.userAgent.includes("iPhone") ? "iPhone" :
                         navigator.userAgent.includes("iPad") ? "iPad" : "移动设备";

      const resp = await fetch("http://" + serverIp + ":" + serverPort + "/api/cast-session/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ device_name: deviceName })
      });

      if (!resp.ok) throw new Error("无法创建投屏会话");
      const data = await resp.json();
      if (data.success && data.data) {
        castInfo = data.data;
        sessionId = castInfo.session_id;
        webrtcPushUrl = castInfo.webrtc_push_url;
        console.log("[投屏] 会话创建成功:", sessionId);
      } else {
        throw new Error(data.message || "创建会话失败");
      }
    }

    function selectMode(mode) {
      currentMode = mode;
      document.getElementById("mode-screen").classList.toggle("active", mode === "screen");
      document.getElementById("mode-camera").classList.toggle("active", mode === "camera");
    }

    async function startCast() {
      const btn = document.getElementById("btn-start");
      btn.disabled = true;
      btn.textContent = "正在连接...";

      try {
        const enableAudio = document.getElementById("toggle-audio").classList.contains("active");
        
        if (currentMode === "screen") {
          localStream = await navigator.mediaDevices.getDisplayMedia({
            video: { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 30 } },
            audio: enableAudio
          });
        } else {
          localStream = await navigator.mediaDevices.getUserMedia({
            video: { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 30 }, facingMode: "environment" },
            audio: enableAudio
          });
        }

        localStream.getVideoTracks()[0].addEventListener("ended", stopCast);

        document.getElementById("preview-video").srcObject = localStream;
        document.getElementById("preview-container").style.display = "block";

        let pushUrl = webrtcPushUrl;
        if (!pushUrl && castInfo) pushUrl = castInfo.webrtc_push_url;
        if (!pushUrl) throw new Error("无法获取推流地址");

        const iceServers = [{ urls: "stun:stun.l.google.com:19302" }];
        pc = new RTCPeerConnection({ iceServers, bundlePolicy: "max-bundle" });

        localStream.getTracks().forEach(track => pc.addTrack(track, localStream));

        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);

        await new Promise((resolve) => {
          if (pc.iceGatheringState === "complete") resolve();
          else {
            pc.addEventListener("icegatheringstatechange", () => {
              if (pc.iceGatheringState === "complete") resolve();
            });
            setTimeout(resolve, 5000);
          }
        });

        const pushResp = await fetch(pushUrl, {
          method: "POST",
          headers: { "Content-Type": "application/sdp" },
          body: pc.localDescription.sdp
        });

        if (!pushResp.ok) {
          const errText = await pushResp.text();
          throw new Error("推流失败 (" + pushResp.status + "): " + errText);
        }

        const answerSdp = await pushResp.text();
        await pc.setRemoteDescription(new RTCSessionDescription({ type: "answer", sdp: answerSdp }));

        try {
          await fetch("http://" + serverIp + ":" + serverPort + "/api/cast-session/" + sessionId + "/connect", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              device_name: navigator.userAgent.includes("Android") ? "Android设备" :
                           navigator.userAgent.includes("iPhone") ? "iPhone" :
                           navigator.userAgent.includes("iPad") ? "iPad" : "移动设备",
              cast_mode: currentMode
            })
          });
        } catch (e) { console.warn("[投屏] 通知服务器失败:", e); }

        document.getElementById("state-disconnected").style.display = "none";
        document.getElementById("state-casting").style.display = "block";
        document.getElementById("casting-status").textContent = currentMode === "screen" ? "屏幕投屏中..." : "摄像头投屏中...";
        
        startStats();
        console.log("[投屏] 投屏已开始");

      } catch (error) {
        console.error("[投屏] 启动失败:", error);
        document.getElementById("error-box").style.display = "block";
        document.getElementById("error-box").textContent = "投屏失败: " + error.message;
        btn.disabled = false;
        btn.textContent = "开始投屏";

        if (localStream) { localStream.getTracks().forEach(t => t.stop()); localStream = null; }
        if (pc) { pc.close(); pc = null; }
      }
    }

    async function stopCast() {
      if (statsInterval) { clearInterval(statsInterval); statsInterval = null; }
      if (pc) { pc.close(); pc = null; }
      if (localStream) { localStream.getTracks().forEach(t => t.stop()); localStream = null; }

      try {
        await fetch("http://" + serverIp + ":" + serverPort + "/api/cast-session/" + sessionId + "/disconnect", { method: "POST" });
      } catch (e) { console.warn("[投屏] 通知服务器断开失败:", e); }

      document.getElementById("state-disconnected").style.display = "block";
      document.getElementById("state-casting").style.display = "none";
      document.getElementById("btn-start").disabled = false;
      document.getElementById("btn-start").textContent = "开始投屏";

      console.log("[投屏] 投屏已停止");
    }

    function startStats() {
      const detailEl = document.getElementById("casting-detail");
      statsInterval = setInterval(async () => {
        if (!pc) return;
        try {
          const stats = await pc.getStats();
          let videoBytesSent = 0, audioBytesSent = 0;
          stats.forEach(report => {
            if (report.type === "outbound-rtp") {
              if (report.kind === "video") videoBytesSent = report.bytesSent || 0;
              if (report.kind === "audio") audioBytesSent = report.bytesSent || 0;
            }
          });
          const totalMB = ((videoBytesSent + audioBytesSent) / 1024 / 1024).toFixed(1);
          detailEl.textContent = "已推送 " + totalMB + " MB";
        } catch (e) {}
      }, 3000);
    }

    window.addEventListener("beforeunload", () => {
      if (pc || localStream) {
        navigator.sendBeacon("http://" + serverIp + ":" + serverPort + "/api/cast-session/" + sessionId + "/disconnect");
      }
    });

    init();
  </script>
</body>
</html>'''

with open(r"f:\20260227\server\web\mobile-cast.html", "w", encoding="utf-8") as f:
    f.write(content)
print("File written successfully")