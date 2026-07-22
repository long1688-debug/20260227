# 修复移动投屏页面"浏览器不支持"误拦截问题

## 问题分析

用户反馈在手机打开投屏页面 (`mobile-cast.html`) 时总是提示"当前浏览器不支持投屏"。从截图来看，用户是在**某个 AI 助手应用的内置 WebView** 中打开的页面（底部导航栏有 "Ai" 标识），而非微信/QQ。

### 当前检测流程

`init()` 函数按以下顺序执行检测：

1. **微信检测** — UA 含 `micromessenger`/`wechat` → 显示微信引导卡片，终止
2. **QQ 内嵌检测** — UA 含 `qq`（非 `mqqbrowser`）→ 显示 QQ 引导卡片，终止
3. **API 能力检测** — `navigator.mediaDevices.getUserMedia` 不存在 → 显示"当前浏览器不支持投屏"，终止 ← **问题出在这里**
4. **Safari 降级** — Safari 不支持 `getDisplayMedia` → 隐藏屏幕共享模式，切到摄像头模式
5. **创建投屏会话** — 调用 `createSession()`

### 根本原因

**Step 3 是误拦截的根源。** 很多内置 WebView（如 AI 助手应用、新闻 App、各类工具 App 内置浏览器）虽然不在微信/QQ 的 UA 检测范围内，但其 WebView 环境对 `navigator.mediaDevices` 的支持不完整，导致 `isCameraApiSupported()` 返回 `false`。

但问题不在于检测逻辑本身有误——这些 WebView 确实不支持投屏所需的 API。**真正的问题是：用户可能并不是有意在 AI 助手应用中打开的，而是通过某种途径被引导到这个页面的，并且页面的引导提示不够明确，没有告诉用户"该在什么浏览器中打开"。**

## 拟定修改方案

### 修改文件
- `f:\20260227\server\web\mobile-cast.html`

### 方案：增强非标准浏览器的识别与引导

1. **扩展 `isInAppBrowser()` 检测范围**，覆盖更多常见内置 WebView：
   - 增加对各类 AI 助手/工具 App WebView 的 UA 特征检测（如 `webview`、`wv`、`inapp` 等 WebView 通用标识）
   - 增加对百度、支付宝、钉钉等常见 App 内置浏览器的检测

2. **改进 `init()` 检测流程**，将通用 WebView 检测插到 Step 2 和 Step 3 之间：
   - 如果检测到是内置 WebView 但非微信/QQ → 显示通用引导卡片（"请在系统浏览器中打开"），终止
   - 这样用户能明确知道"应该用什么浏览器打开"，而不是看到"不支持投屏"的模糊提示

3. **增强 API 检测失败时的引导文案**：
   - 在 Step 3 触发时，除了"当前浏览器不支持"的提示外，增加"复制链接"按钮（复用已有的 `copyUrl()` 函数）
   - 提示用户复制链接到系统浏览器（Chrome/Safari）中打开

4. **增加一个通用的 WebView 检测函数**：
   ```javascript
   function isGenericWebView() {
     const ua = navigator.userAgent.toLowerCase();
     // WebView 通用特征
     if (ua.includes("webview") || ua.includes("wv")) return true;
     // 常见 App 内置浏览器标识
     const appBrowsers = ["dingtalk", "alipay", "baiduboxapp", "ucbrowser", "quark", "头条", "bytedance"];
     for (const app of appBrowsers) {
       if (ua.includes(app)) return true;
     }
     return false;
   }
   ```

5. **调整 `init()` 流程**：
   - 在 QQ 检测之后、API 检测之前，增加通用 WebView 检测
   - 通用 WebView → 显示专属引导卡片（含"复制链接"按钮），终止
   - 非 WebView 但 API 不支持 → 显示增强提示（含"复制链接"按钮 + 具体原因说明），终止

### 不修改的部分
- 不移除 API 能力检测（Step 3），因为它确实能正确识别不支持的浏览器环境
- 不修改 Safari 降级逻辑（Step 4），已经工作正常
- 不修改 WebRTC 投屏核心逻辑

## 验证方式

1. 在系统自带浏览器（Chrome/Safari）中打开页面，确认不会触发任何拦截
2. 在微信/QQ 内置浏览器中打开，确认显示对应的引导卡片
3. 在 AI 助手等非标准 WebView 中打开，确认显示通用引导卡片而非"不支持投屏"
4. 确认"复制链接"按钮功能正常
