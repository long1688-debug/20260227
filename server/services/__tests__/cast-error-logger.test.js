'use strict';

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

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

function createLoggerContext() {
  const logMessages = [];
  const ctx = { console: { error: (msg) => logMessages.push(msg) } };
  const loggerCode = fs.readFileSync(path.join(__dirname, '..', '..', 'web', 'js', 'cast-error-logger.js'), 'utf8');
  vm.runInNewContext(loggerCode, ctx);
  return { logCastError: ctx.CastErrorLogger.logCastError, logMessages };
}

test('logCastError 输出 JSON 格式正确', () => {
  const { logCastError, logMessages } = createLoggerContext();
  logCastError({ code: 'SDP_PARSE_ERROR', stage: 'SDP_PARSE', rawSummary: 'test error' }, 'session123');
  assert.ok(logMessages.length > 0);
  assert.ok(logMessages[0].includes('[投屏错误]'));
  const jsonPart = logMessages[0].substring(logMessages[0].indexOf('{'));
  const parsed = JSON.parse(jsonPart);
  assert.strictEqual(parsed.code, 'SDP_PARSE_ERROR');
  assert.strictEqual(parsed.stage, 'SDP_PARSE');
  assert.strictEqual(parsed.sessionId, 'session123');
  assert.ok(typeof parsed.timestamp === 'number');
  assert.ok(parsed.rawSummary);
});

test('rawSummary 中不含完整 IP 拓扑', () => {
  const { logCastError, logMessages } = createLoggerContext();
  logCastError({ code: 'SIGNALING_ERROR', stage: 'SIGNALING', rawSummary: 'connect to 10.0.0.1:9000 failed' }, 'sess1');
  const jsonPart = logMessages[0].substring(logMessages[0].indexOf('{'));
  const parsed = JSON.parse(jsonPart);
  assert.ok(!parsed.rawSummary.includes('10.0.0.1:9000'));
});

test('单条日志 <500 字节', () => {
  const { logCastError, logMessages } = createLoggerContext();
  logCastError({ code: 'SDP_PARSE_ERROR', stage: 'SDP_PARSE', rawSummary: 'x'.repeat(1000) }, 'sess1');
  assert.ok(logMessages[0].length <= 500, '日志长度应 <=500, 实际: ' + logMessages[0].length);
});

test('含 code/stage/sessionId/timestamp/rawSummary 五个字段', () => {
  const { logCastError, logMessages } = createLoggerContext();
  logCastError({ code: 'TEST_CODE', stage: 'SDP_PARSE', rawSummary: 'test' }, 'sess1');
  const jsonPart = logMessages[0].substring(logMessages[0].indexOf('{'));
  const parsed = JSON.parse(jsonPart);
  assert.ok(parsed.code !== undefined);
  assert.ok(parsed.stage !== undefined);
  assert.ok(parsed.sessionId !== undefined);
  assert.ok(parsed.timestamp !== undefined);
  assert.ok(parsed.rawSummary !== undefined);
});

console.log('\ncast-error-logger 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
process.exit(failed > 0 ? 1 : 0);
