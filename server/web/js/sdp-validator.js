(function (global) {
  'use strict';

  var VALID_PROTOCOLS = ['udp'];
  var VALID_CANDIDATE_TYPES = ['host', 'srflx', 'prflx', 'relay'];

  function validateSdp(sdp) {
    if (typeof sdp !== 'string' || sdp.length === 0) {
      return { valid: false, invalidLines: [{ line: '', reason: 'SDP 为空', index: -1 }] };
    }

    var normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
    var lines = normalized.split('\n');
    var invalidLines = [];
    var hasMLine = false;

    lines.forEach(function (line, index) {
      if (line.indexOf('m=') === 0) {
        hasMLine = true;
      }

      if (line.indexOf('a=candidate:') === 0) {
        var rest = line.substring('a=candidate:'.length).trim();
        var fields = rest.split(/\s+/);

        if (fields.length < 6) {
          invalidLines.push({ line: line, reason: '候选行字段数不足 (' + fields.length + ' < 6)', index: index });
          return;
        }

        var protocol = (fields[2] || '').toLowerCase().replace(/\d+$/, '');
        if (VALID_PROTOCOLS.indexOf(protocol) === -1) {
          invalidLines.push({ line: line, reason: '协议类型非法 (' + fields[2] + ')，仅支持 udp', index: index });
          return;
        }

        var typIdx = fields.indexOf('typ');
        if (typIdx === -1 || typIdx + 1 >= fields.length) {
          invalidLines.push({ line: line, reason: '缺少 typ 关键字或类型值', index: index });
          return;
        }

        var candidateType = (fields[typIdx + 1] || '').toLowerCase();
        if (VALID_CANDIDATE_TYPES.indexOf(candidateType) === -1) {
          invalidLines.push({ line: line, reason: '候选类型非法 (' + fields[typIdx + 1] + ')', index: index });
          return;
        }
      }
    });

    if (!hasMLine) {
      invalidLines.push({ line: '', reason: 'SDP 缺少 m= 行', index: -1 });
    }

    return { valid: invalidLines.length === 0, invalidLines: invalidLines };
  }

  global.SdpValidator = { validateSdp: validateSdp };
})(typeof window !== 'undefined' ? window : this);
