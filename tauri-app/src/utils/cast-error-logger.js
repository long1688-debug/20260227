function sanitizeSummary(summary) {
  if (!summary) {return 'unknown';}
  let s = String(summary);
  s = s.replace(/\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b/g, '[IP]');
  s = s.replace(/:\d{2,5}\b/g, ':[PORT]');
  if (s.length > 200) {s = s.substring(0, 200) + '...';}
  return s;
}

export function logCastError(error, sessionId) {
  const entry = {
    code: error.code || 'UNKNOWN',
    stage: error.stage || 'UNKNOWN',
    sessionId: sessionId || '',
    timestamp: Date.now(),
    rawSummary: sanitizeSummary(error.rawSummary)
  };

  let jsonStr;
  try {
    jsonStr = JSON.stringify(entry);
  } catch (e) {
    jsonStr = '{"code":"UNKNOWN","stage":"UNKNOWN","sessionId":"","timestamp":' + Date.now() + ',"rawSummary":"serialize failed"}';
  }

  if (jsonStr.length > 500) {jsonStr = jsonStr.substring(0, 497) + '...';}

  console.error('[投屏错误] ' + jsonStr);
}
