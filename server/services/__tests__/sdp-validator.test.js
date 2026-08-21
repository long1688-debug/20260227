'use strict';

const assert = require('assert');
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

const UDP_CANDIDATE = 'a=candidate:1 1 udp 2122252543 192.168.10.201 8000 typ host';
const VALID_SDP = 'v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\nc=IN IP4 0.0.0.0\r\n' + UDP_CANDIDATE + '\r\na=end-of-candidates\r\n';

test('合法 SDP 返回 valid=true', () => {
  const result = validateSdp(VALID_SDP);
  assert.strictEqual(result.valid, true);
  assert.strictEqual(result.invalidLines.length, 0);
});

test('缺 m= 行返回 valid=false 并含原因', () => {
  const sdp = 'v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n' + UDP_CANDIDATE + '\r\n';
  const result = validateSdp(sdp);
  assert.strictEqual(result.valid, false);
  assert.ok(result.invalidLines.some(l => l.reason.includes('m=')));
});

test('候选行字段数 <6 标记非法', () => {
  const sdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=candidate:1 1 udp\r\n';
  const result = validateSdp(sdp);
  assert.strictEqual(result.valid, false);
  assert.ok(result.invalidLines.some(l => l.reason.includes('字段数')));
});

test('协议类型为 tcp 标记非法', () => {
  const sdp = 'm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=candidate:1 1 tcp 115 192.168.10.201 8000 typ host tcptype passive\r\n';
  const result = validateSdp(sdp);
  assert.strictEqual(result.valid, false);
  assert.ok(result.invalidLines.some(l => l.reason.includes('协议类型')));
});

test('空输入返回 valid=false', () => {
  const result = validateSdp('');
  assert.strictEqual(result.valid, false);
  assert.ok(result.invalidLines.length > 0);
});

test('非字符串输入返回 valid=false', () => {
  const result = validateSdp(null);
  assert.strictEqual(result.valid, false);
});

console.log('\nsdp-validator 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
process.exit(failed > 0 ? 1 : 0);
