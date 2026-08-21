'use strict';

const assert = require('assert');
const { sanitizeSdp } = require('../sdp-sanitizer');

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
const VALID_SDP = 'v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\nc=IN IP4 0.0.0.0\r\n' + UDP_CANDIDATE + '\r\na=end-of-candidates\r\n';

test('含 TCP passive 候选的 SDP 过滤后无 TCP 行', () => {
  const sdp = VALID_SDP + TCP_CANDIDATE + '\r\n';
  const { sanitized, report } = sanitizeSdp(sdp, { filterTcpCandidates: true });
  assert.ok(!sanitized.includes('tcp'), '过滤后不应包含 tcp 候选');
  assert.strictEqual(report.tcpFilteredCount, 1);
});

test('字段数 <6 的候选行被丢弃', () => {
  const sdp = VALID_SDP + 'a=candidate:1 1 udp\r\n';
  const { report } = sanitizeSdp(sdp);
  assert.ok(report.droppedLineCount >= 1, '应丢弃字段不足的行');
});

test('tcptypepassive 格式修复', () => {
  const sdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=candidate:1 1 udp 2122252543 192.168.10.201 8000 typ host tcptypepassive\r\n';
  const { sanitized } = sanitizeSdp(sdp, { filterTcpCandidates: false });
  assert.ok(sanitized.includes('tcptype passive'), '应修复为 tcptype passive');
});

test('UDP 候选行原样保留', () => {
  const { sanitized } = sanitizeSdp(VALID_SDP);
  assert.ok(sanitized.includes('udp'), 'UDP 候选应保留');
});

test('空输入抛 TypeError', () => {
  assert.throws(() => sanitizeSdp(''), TypeError);
  assert.throws(() => sanitizeSdp(null), TypeError);
});

test('filterTcpCandidates: false 时保留 TCP 行', () => {
  const sdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\n' + TCP_CANDIDATE + '\r\n';
  const { sanitized, report } = sanitizeSdp(sdp, { filterTcpCandidates: false });
  assert.ok(sanitized.includes('tcp'), '不过滤时应保留 TCP 候选');
  assert.strictEqual(report.tcpFilteredCount, 0);
});

test('report 含五个非负整数字段', () => {
  const { report } = sanitizeSdp(VALID_SDP);
  assert.ok(report.tcpFilteredCount >= 0);
  assert.ok(report.formatFixedCount >= 0);
  assert.ok(report.droppedLineCount >= 0);
  assert.ok(report.originalCandidateCount >= 0);
  assert.ok(report.sanitizedCandidateCount >= 0);
});

console.log('\nsdp-sanitizer 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
process.exit(failed > 0 ? 1 : 0);
