// sdp-utils.js
// 提供简易的 SDP 规整与校验函数，主要用于过滤 TCP 候选并修复常见粘连问题

function sanitizeSdp(sdpText) {
  if (!sdpText) {return sdpText;}
  try {
    let text = typeof sdpText === 'string' ? sdpText : (sdpText.sdp || '');
    text = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
    text = text.replace(/(\S)(?=a=candidate:)/g, '$1\n');
    const lines = text.split('\n');
    const out = [];
    for (const line of lines) {
      if (!line.startsWith('a=candidate:')) { out.push(line); continue; }
      let rest = line.substring('a=candidate:'.length).trim();
      rest = rest.replace(/^candidate[\s:]*/i, '').trim();
      rest = rest.replace(/tcptype(passive|active|so)/gi, 'tcptype $1');
      const parts = rest.split(/\s+/).filter(p => p);
      if (parts.length < 6) {continue;}
      let transport = parts[2] || '';
      transport = String(transport).replace(/\d+$/i, '');
      if (transport.toLowerCase() === 'tcp') {continue;} // 过滤 TCP 候选
      const foundation = parts[0] && parts[0].toLowerCase() === 'tcp' ? '1' : parts[0];
      const componentId = parts[1] || '1';
      const priority = parts[3] || '0';
      const addr = parts[4] || '';
      const port = parts[5] || '';
      const restAttrs = parts.slice(6).join(' ');
      out.push('a=candidate:' + [foundation, componentId, transport, priority, addr, port, restAttrs].filter(p => p !== undefined).join(' '));
    }
    return out.join('\r\n');
  } catch (e) {
    console.warn('[sdp-utils] sanitizeSdp 失败:', e);
    return typeof sdpText === 'string' ? sdpText : (sdpText.sdp || '');
  }
}

function validateSdp(sdpText) {
  if (!sdpText) {return false;}
  try {
    const text = typeof sdpText === 'string' ? sdpText : (sdpText.sdp || '');
    const lines = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
    for (const line of lines) {
      if (line.startsWith('a=candidate:')) {
        const rest = line.substring('a=candidate:'.length).trim();
        const parts = rest.split(/\s+/).filter(p => p);
        if (parts.length < 6) {return false;}
        const transport = (parts[2] || '').toLowerCase();
        if (transport === 'tcp') {return false;} // 不接受 TCP 候选
      }
    }
    return true;
  } catch (e) {
    console.warn('[sdp-utils] validateSdp 失败:', e);
    return false;
  }
}

module.exports = { sanitizeSdp, validateSdp };
