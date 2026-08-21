'use strict';

const assert = require('assert');
const fs = require('fs');
const path = require('path');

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

const globalScope = {};
const vm = require('vm');
const mapperCode = fs.readFileSync(path.join(__dirname, '..', '..', 'web', 'js', 'cast-error-mapper.js'), 'utf8');
const messagesCode = fs.readFileSync(path.join(__dirname, '..', '..', 'web', 'js', 'cast-error-messages.js'), 'utf8');
vm.runInNewContext(messagesCode, globalScope);
vm.runInNewContext(mapperCode, globalScope);
const { mapCastError } = globalScope.ErrorMapper;

test('含 setRemoteDescription 关键字的异常映射为 SDP_PARSE_ERROR', () => {
  const err = new Error('Failed to execute setRemoteDescription: Invalid SDP');
  const result = mapCastError(err, 'SDP_PARSE');
  assert.strictEqual(result.code, 'SDP_PARSE_ERROR');
});

test('含 ICE failed 映射为 MEDIA_CONNECT_ERROR', () => {
  const err = new Error('ICE failed');
  const result = mapCastError(err, 'MEDIA_CONNECT');
  assert.strictEqual(result.code, 'MEDIA_CONNECT_ERROR');
});

test('含 getUserMedia/NotAllowedError 映射为 CAPTURE_ERROR', () => {
  const err = new Error('getUserMedia failed');
  err.name = 'NotAllowedError';
  const result = mapCastError(err, 'CAPTURE');
  assert.strictEqual(result.code, 'CAPTURE_ERROR');
});

test('userMessage 为非空中文且不含英文原文', () => {
  const err = new Error('Failed to execute setRemoteDescription: some English text');
  const result = mapCastError(err, 'SDP_PARSE');
  assert.ok(result.userMessage.length > 0);
  assert.ok(!result.userMessage.includes('Failed to execute'));
});

test('recoverable/degradable 按阶段正确设置 - SDP_PARSE', () => {
  const result = mapCastError(new Error('test'), 'SDP_PARSE');
  assert.strictEqual(result.recoverable, true);
  assert.strictEqual(result.degradable, true);
});

test('recoverable/degradable 按阶段正确设置 - PRECHECK', () => {
  const result = mapCastError(new Error('test'), 'PRECHECK');
  assert.strictEqual(result.recoverable, false);
  assert.strictEqual(result.degradable, false);
});

test('recoverable/degradable 按阶段正确设置 - CAPTURE', () => {
  const result = mapCastError(new Error('test'), 'CAPTURE');
  assert.strictEqual(result.recoverable, true);
  assert.strictEqual(result.degradable, false);
});

test('非法 stage 归入 SIGNALING 默认分支', () => {
  const result = mapCastError(new Error('test'), 'INVALID_STAGE');
  assert.strictEqual(result.stage, 'SIGNALING');
});

test('rawSummary 脱敏 IP 地址', () => {
  const err = new Error('connect to 192.168.1.100:8080 failed');
  const result = mapCastError(err, 'SIGNALING');
  assert.ok(!result.rawSummary.includes('192.168.1.100:8080'));
});

console.log('\ncast-error-mapper 测试结果: ' + passed + ' 通过, ' + failed + ' 失败');
process.exit(failed > 0 ? 1 : 0);
