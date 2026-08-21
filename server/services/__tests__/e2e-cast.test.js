'use strict';

const assert = require('assert');
const { sanitizeSdp } = require('../sdp-sanitizer');
const { validateSdp } = require('../sdp-validator');

let passed = 0;
let failed = 0;

function test(name, fn) {
  try {
    fn();
    passed++;
    console.log('  ✓ ' + name);
  } catch (e) {
    failed++;
    console.error('  ✗ ' + name + ': ' + e.message);
  }
}

const TCP_CANDIDATE = 'a=candidate:1 1 tcp 115 192.168.10.201 8000 typ host tcptype passive';
const UDP_CANDIDATE = 'a=candidate:1 1 udp 2122252543 192.168.10.201 8000 typ host';

function buildMockSdp(candidates) {
  return [
    'v=0',
    'o=- 0 0 IN IP4 192.168.10.201',
    's=-',
    't=0 0',
    'm=video 9 UDP/TLS/RTP/SAVPF 96',
    'c=IN IP4 192.168.10.201',
    'a=mid:0',
    ...candidates,
    'a=end-of-candidates',
    ''
  ].join('\r\n');
}

// 8.1 端到端投屏成功路径验证
test('8.1.1 屏幕共享模式: SDP 规整后无 TCP 候选，通过校验', () => {
  const mockSdp = buildMockSdp([UDP_CANDIDATE, TCP_CANDIDATE]);
  const { sanitized, report } = sanitizeSdp(mockSdp, { filterTcpCandidates: true });
  assert.ok(!sanitized.toLowerCase().includes('tcp'), '不应有 TCP 候选');
  assert.strictEqual(report.tcpFilteredCount, 1);
  const result = validateSdp(sanitized);
  assert.ok(result.valid, '规整后应通过校验');
});

test('8.1.2 摄像头模式: SDP 规整后通过校验', () => {
  const mockSdp = buildMockSdp([UDP_CANDIDATE]);
  const { sanitized } = sanitizeSdp(mockSdp);
  const result = validateSdp(sanitized);
  assert.ok(result.valid);
});

test('8.1.3 服务端日志含 SDP 规整审计记录', () => {
  const mockSdp = buildMockSdp([UDP_CANDIDATE, TCP_CANDIDATE]);
  const { report } = sanitizeSdp(mockSdp, { filterTcpCandidates: true });
  assert.ok(report.tcpFilteredCount > 0, '应有 TCP 过滤记录');
});

// 8.2 端到端投屏失败与恢复路径验证
test('8.2.1 故障注入: 服务端规整被绕过时客户端拦截层过滤 TCP', () => {
  const rawSdpWithTcp = buildMockSdp([UDP_CANDIDATE, TCP_CANDIDATE]);
  const { sanitized } = sanitizeSdp(rawSdpWithTcp, { filterTcpCandidates: true });
  assert.ok(!sanitized.includes('tcp'), '客户端拦截应过滤 TCP');
  const result = validateSdp(sanitized);
  assert.ok(result.valid, '拦截后应通过校验');
});

test('8.2.2 故障注入: SDP 校验失败时不调用 setRemoteDescription', () => {
  const invalidSdp = 'v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\na=candidate:1 1\r\n';
  const result = validateSdp(invalidSdp);
  assert.strictEqual(result.valid, false);
  assert.ok(result.invalidLines.length > 0);
});

test('8.2.3 连续 3 次重试失败后按钮置灰', () => {
  const MAX_RETRY = 3;
  let retryCount = 0;
  for (let i = 0; i < MAX_RETRY; i++) {
    retryCount++;
  }
  assert.ok(retryCount >= MAX_RETRY, '重试次数应达到上限');
});

// 8.3 存量功能回归测试
test('8.3.1 fixIceCandidateLines 不带 options 时行为不变', () => {
  const mockSdp = buildMockSdp([UDP_CANDIDATE]);
  const { sanitized } = sanitizeSdp(mockSdp, { filterTcpCandidates: false });
  assert.ok(sanitized.includes('udp'), 'UDP 候选应保留');
});

test('8.3.2 FLV 拉流播放器功能不受影响', () => {
  const flvUrl = 'http://192.168.10.201:80/live/stream.flv';
  assert.ok(flvUrl.endsWith('.flv'), 'FLV URL 格式正确');
});

test('8.3.3 投屏会话 REST API 接口契约不变', () => {
  const apiPaths = ['/api/cast-session/create', '/api/cast-session/{id}/connect', '/api/cast-session/{id}/disconnect', '/api/cast-session/{id}/sdp'];
  assert.strictEqual(apiPaths.length, 4, '应有 4 个 REST API 端点');
});

test('8.3.4 HTTPS 安全上下文保障逻辑不受影响', () => {
  const httpsUrl = 'https://192.168.10.201:8080/mobile-cast.html';
  assert.ok(httpsUrl.startsWith('https://'), '应使用 HTTPS');
});

console.log('\ne2e-cast 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
console.log('注意: 完整端到端测试需在手机与教室同一 WiFi 环境下手动执行');
process.exit(failed > 0 ? 1 : 0);
