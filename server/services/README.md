# SDP 服务模块

本目录包含 SDP（会话描述协议）规整与校验相关模块，用于解决手机端投屏 SDP 解析失败问题。

## 模块清单

### sdp-sanitizer.js

SDP 规整核心模块，导出纯函数 `sanitizeSdp(sdp, options)`。

**接口签名**

```javascript
const { sanitizeSdp } = require('./services/sdp-sanitizer');
const { sanitized, report } = sanitizeSdp(sdp, {
  filterTcpCandidates: true,  // 是否过滤 TCP 候选，默认 true
  fixFormat: true              // 是否修复格式，默认 true
});
```

**返回值**

- `sanitized`: 规整后的 SDP 文本（`\r\n` 换行）
- `report`: 规整报告，含 `tcpFilteredCount`/`formatFixedCount`/`droppedLineCount`/`originalCandidateCount`/`sanitizedCandidateCount`

**异常**

- 输入非字符串或空字符串时抛出 `TypeError`

### sdp-validator.js

SDP 合法性校验模块，导出纯函数 `validateSdp(sdp)`。

**接口签名**

```javascript
const { validateSdp } = require('./services/sdp-validator');
const result = validateSdp(sdp);
// result: { valid: boolean, invalidLines: Array<{line, reason, index}> }
```

**校验规则**

- SDP 文本中至少存在一个 `m=` 行
- 每个 `a=candidate:` 行字段数 ≥6
- 协议类型 ∈ {udp}
- `typ` 关键字存在且后接合法类型（host/srflx/prflx/relay）

## 调用方式

### 服务端 SDP 中转

```javascript
const { sanitizeSdp } = require('./services/sdp-sanitizer');
const { sanitized, report } = sanitizeSdp(answerSdp, { filterTcpCandidates: true });
if (report.tcpFilteredCount > 0) {
  console.log(`[SDP规整] 会话 ${sessionId} 过滤 ${report.tcpFilteredCount} 个 TCP 候选`);
}
res.end(sanitized);
```

### 客户端拦截（setRemoteDescription 前）

```javascript
const { sanitized } = SdpSanitizer.sanitizeSdp(answerSdp, { filterTcpCandidates: true });
const result = SdpValidator.validateSdp(sanitized);
if (!result.valid) {
  throw new Error('SDP 校验失败: ' + result.invalidLines[0].reason);
}
await pc.setRemoteDescription({ type: 'answer', sdp: sanitized });
```

## 双重防御策略

SDP 规整同时部署于：

1. **服务端中转**（server.js SDP 中转路由）：过滤 TCP 候选后再下发给浏览器
2. **客户端拦截**（setRemoteDescription 前）：防止服务端规整遗漏或直连 ZLMediaKit 场景

## 测试

```bash
node services/__tests__/sdp-sanitizer.test.js
node services/__tests__/sdp-validator.test.js
node services/__tests__/sdp-relay-integration.test.js
```
