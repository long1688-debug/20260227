function fixCandidateLineFormat(line) {
  let rest = line.substring('a=candidate:'.length).trim();
  while (/^candidate[:\s]*/i.test(rest)) {
    rest = rest.replace(/^candidate[:\s]*/i, '').trim();
  }
  rest = rest.replace(/tcptype\s*([^"]+)/gi, 'tcptype $1');
  rest = rest.replace(/^(\d+)\.(\d+)\s+/i, '$1 $2 ');

  const candidateRe = /^(\S+)\s+(\d+)\s+(\S+)\s+(\d+)\s+(\S+)\s+(\d+)\s+typ\s+(\S+)(.*)$/i;
  const match = rest.match(candidateRe);
  if (!match) {
    return { fixed: null, dropped: true };
  }

  let foundation = match[1];
  const componentId = match[2];
  let transport = match[3];
  let priority = match[4];
  const addr = match[5];
  const port = match[6];
  const typ = match[7].toLowerCase();
  const extras = (match[8] || '').trim();

  while (/^candidate[:\s]*/i.test(foundation)) {
    foundation = foundation.replace(/^candidate[:\s]*/i, '').trim();
  }
  foundation = foundation.replace(/^tcp$/i, '1');
  if (!foundation || !/^\d+$/.test(foundation)) {
    foundation = '1';
  }

  if (parseInt(priority, 10) < 1000) {
    const typePref = typ === 'host' ? 126 : (typ === 'srflx' ? 100 : 110);
    priority = String((typePref << 24) | (componentId === '1' ? 0 : 1));
  }

  const transportMatch = transport.match(/^(tcp|udp)(\d+)$/i);
  if (transportMatch) {
    transport = transportMatch[1].toLowerCase();
  } else {
    transport = transport.replace(/\d+$/i, '').toLowerCase();
  }

  const fixedParts = ['a=candidate:' + foundation, componentId, transport, priority, addr, port, 'typ', typ];
  if (extras) {
    fixedParts.push(extras);
  }
  return { fixed: fixedParts.join(' '), dropped: false, transport };
}

export function sanitizeSdp(sdp, options) {
  if (typeof sdp !== 'string' || sdp.length === 0) {
    throw new TypeError('sanitizeSdp: sdp 必须为非空字符串');
  }

  const opts = options || {};
  const filterTcpCandidates = opts.filterTcpCandidates !== false;
  const fixFormat = opts.fixFormat !== false;

  let normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  normalized = normalized.replace(/(\S)(?=a=candidate:)/g, '$1\n');
  const lines = normalized.split('\n');

  const report = {
    tcpFilteredCount: 0,
    formatFixedCount: 0,
    droppedLineCount: 0,
    originalCandidateCount: 0,
    sanitizedCandidateCount: 0
  };

  const results = lines.map(line => {
    if (!line.startsWith('a=candidate:')) {
      return line;
    }
    report.originalCandidateCount++;

    const fields = line.substring('a=candidate:'.length).trim().split(/\s+/);
    if (fields.length < 6) {
      report.droppedLineCount++;
      return '';
    }

    const protocol = (fields[2] || '').toLowerCase().replace(/\d+$/, '');

    if (filterTcpCandidates && protocol === 'tcp') {
      report.tcpFilteredCount++;
      return '';
    }

    if (fixFormat) {
      const result = fixCandidateLineFormat(line);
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

  const filtered = results.filter(line => line && line.length > 0);
  report.sanitizedCandidateCount = filtered.filter(l => l.startsWith('a=candidate:')).length;

  return { sanitized: filtered.join('\r\n'), report };
}
