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

test('模拟 ZLMediaKit 返回含 TCP 候选的 Answer SDP，规整后无 TCP 候选行', () => {
  const mockAnswerSdp = [
    'v=0',
    'o=- 0 0 IN IP4 192.168.10.201',
    's=-',
    't=0 0',
    'm=video 9 UDP/TLS/RTP/SAVPF 96',
    'c=IN IP4 192.168.10.201',
    'a=mid:0',
    UDP_CANDIDATE,
    TCP_CANDIDATE,
    'a=end-of-candidates',
    ''
  ].join('\r\n');

  const { sanitized, report } = sanitizeSdp(mockAnswerSdp, { filterTcpCandidates: true });
  assert.ok(!sanitized.toLowerCase().includes('tcp'), '规整后不应包含 TCP 候选');
  assert.strictEqual(report.tcpFilteredCount, 1);
  assert.ok(sanitized.includes('udp'), 'UDP 候选应保留');
});

test('sanitizeSdp 与 validateSdp 双重防御一致性', () => {
  const mockSdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\n' + UDP_CANDIDATE + '\r\n' + TCP_CANDIDATE + '\r\n';
  const { sanitized } = sanitizeSdp(mockSdp, { filterTcpCandidates: true });
  const result = validateSdp(sanitized);
  assert.strictEqual(result.valid, true, '规整后 SDP 应通过校验');
});

test('fixIceCandidateLines 不带 options 时行为不变（向后兼容回归）', () => {
  const mockSdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\n' + UDP_CANDIDATE + '\r\n';
  const { sanitized } = sanitizeSdp(mockSdp, { filterTcpCandidates: false });
  assert.ok(sanitized.includes('udp'), '不过滤时 UDP 应保留');
});

test('规整后 SDP 通过 validateSdp 校验', () => {
  const mockSdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\n' + UDP_CANDIDATE + '\r\n';
  const { sanitized } = sanitizeSdp(mockSdp);
  const result = validateSdp(sanitized);
  assert.ok(result.valid, '规整后应通过校验');
});

console.log('\nsdp-relay-integration 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
process.exit(failed > 0 ? 1 : 0);
