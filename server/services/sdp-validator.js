'use strict';

const VALID_PROTOCOLS = ['udp'];
const VALID_CANDIDATE_TYPES = ['host', 'srflx', 'prflx', 'relay'];

function validateSdp(sdp) {
  if (typeof sdp !== 'string' || sdp.length === 0) {
    return { valid: false, invalidLines: [{ line: '', reason: 'SDP 为空', index: -1 }] };
  }

  const normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  const lines = normalized.split('\n');
  const invalidLines = [];
  let hasMLine = false;

  lines.forEach((line, index) => {
    if (line.startsWith('m=')) {
      hasMLine = true;
    }

    if (line.startsWith('a=candidate:')) {
      const rest = line.substring('a=candidate:'.length).trim();
      const fields = rest.split(/\s+/);

      if (fields.length < 6) {
        invalidLines.push({ line, reason: `候选行字段数不足 (${fields.length} < 6)`, index });
        return;
      }

      const protocol = (fields[2] || '').toLowerCase().replace(/\d+$/, '');
      if (!VALID_PROTOCOLS.includes(protocol)) {
        invalidLines.push({ line, reason: `协议类型非法 (${fields[2]})，仅支持 udp`, index });
        return;
      }

      const typIdx = fields.indexOf('typ');
      if (typIdx === -1 || typIdx + 1 >= fields.length) {
        invalidLines.push({ line, reason: '缺少 typ 关键字或类型值', index });
        return;
      }

      const candidateType = (fields[typIdx + 1] || '').toLowerCase();
      if (!VALID_CANDIDATE_TYPES.includes(candidateType)) {
        invalidLines.push({ line, reason: `候选类型非法 (${fields[typIdx + 1]})`, index });
        return;
      }
    }
  });

  if (!hasMLine) {
    invalidLines.push({ line: '', reason: 'SDP 缺少 m= 行', index: -1 });
  }

  return { valid: invalidLines.length === 0, invalidLines };
}

module.exports = { validateSdp };
