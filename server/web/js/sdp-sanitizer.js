(function (global) {
  'use strict';

  function fixCandidateLineFormat(line) {
    var rest = line.substring('a=candidate:'.length).trim();
    while (/^candidate[:\s]*/i.test(rest)) {
      rest = rest.replace(/^candidate[:\s]*/i, '').trim();
    }
    rest = rest.replace(/tcptype\s*([^"]+)/gi, 'tcptype $1');
    rest = rest.replace(/^(\d+)\.(\d+)\s+/i, '$1 $2 ');

    var candidateRe = /^(\S+)\s+(\d+)\s+(\S+)\s+(\d+)\s+(\S+)\s+(\d+)\s+typ\s+(\S+)(.*)$/i;
    var match = rest.match(candidateRe);
    if (!match) {
      return { fixed: null, dropped: true };
    }

    var foundation = match[1];
    var componentId = match[2];
    var transport = match[3];
    var priority = match[4];
    var addr = match[5];
    var port = match[6];
    var typ = match[7].toLowerCase();
    var extras = (match[8] || '').trim();

    while (/^candidate[:\s]*/i.test(foundation)) {
      foundation = foundation.replace(/^candidate[:\s]*/i, '').trim();
    }
    foundation = foundation.replace(/^tcp$/i, '1');
    if (!foundation || !/^\d+$/.test(foundation)) {
      foundation = '1';
    }

    if (parseInt(priority, 10) < 1000) {
      var typePref = typ === 'host' ? 126 : (typ === 'srflx' ? 100 : 110);
      priority = String((typePref << 24) | (componentId === '1' ? 0 : 1));
    }

    var transportMatch = transport.match(/^(tcp|udp)(\d+)$/i);
    if (transportMatch) {
      transport = transportMatch[1].toLowerCase();
    } else {
      transport = transport.replace(/\d+$/i, '').toLowerCase();
    }

    var fixedParts = ['a=candidate:' + foundation, componentId, transport, priority, addr, port, 'typ', typ];
    if (extras) {
      fixedParts.push(extras);
    }
    return { fixed: fixedParts.join(' '), dropped: false, transport: transport };
  }

  function sanitizeSdp(sdp, options) {
    if (typeof sdp !== 'string' || sdp.length === 0) {
      throw new TypeError('sanitizeSdp: sdp 必须为非空字符串');
    }

    var opts = options || {};
    var filterTcpCandidates = opts.filterTcpCandidates !== false;
    var fixFormat = opts.fixFormat !== false;

    var normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
    normalized = normalized.replace(/(\S)(?=a=candidate:)/g, '$1\n');
    var lines = normalized.split('\n');

    var report = {
      tcpFilteredCount: 0,
      formatFixedCount: 0,
      droppedLineCount: 0,
      originalCandidateCount: 0,
      sanitizedCandidateCount: 0
    };

    var results = lines.map(function (line) {
      if (line.indexOf('a=candidate:') !== 0) {
        return line;
      }
      report.originalCandidateCount++;

      var fields = line.substring('a=candidate:'.length).trim().split(/\s+/);
      if (fields.length < 6) {
        report.droppedLineCount++;
        return '';
      }

      var protocol = (fields[2] || '').toLowerCase().replace(/\d+$/, '');

      if (filterTcpCandidates && protocol === 'tcp') {
        report.tcpFilteredCount++;
        return '';
      }

      if (fixFormat) {
        var result = fixCandidateLineFormat(line);
        if (result.dropped) {
          report.droppedLineCount++;
          return '';
        }
        if (filterTcpCandidates && result.transport === 'tcp') {
          report.tcpFilteredCount++;
          return '';
        }
        report.formatFixedCount++;
        return result.fixed;
      }

      return line;
    });

    var filtered = results.filter(function (line) { return line && line.length > 0; });
    report.sanitizedCandidateCount = filtered.filter(function (l) { return l.indexOf('a=candidate:') === 0; }).length;

    return { sanitized: filtered.join('\r\n'), report: report };
  }

  global.SdpSanitizer = { sanitizeSdp: sanitizeSdp, fixCandidateLineFormat: fixCandidateLineFormat };
})(typeof window !== 'undefined' ? window : this);
