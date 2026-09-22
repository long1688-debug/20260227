import { ERROR_MESSAGES, getMessage } from './cast-error-messages';

const STAGE_CODES = {
  PRECHECK: 'PRECHECK_FAILED',
  SIGNALING: 'SIGNALING_ERROR',
  SDP_PARSE: 'SDP_PARSE_ERROR',
  MEDIA_CONNECT: 'MEDIA_CONNECT_ERROR',
  CAPTURE: 'CAPTURE_ERROR'
};

const VALID_STAGES = ['PRECHECK', 'SIGNALING', 'SDP_PARSE', 'MEDIA_CONNECT', 'CAPTURE'];

const STAGE_RECOVERY = {
  PRECHECK: { recoverable: false, degradable: false },
  SIGNALING: { recoverable: true, degradable: false },
  SDP_PARSE: { recoverable: true, degradable: true },
  MEDIA_CONNECT: { recoverable: true, degradable: true },
  CAPTURE: { recoverable: true, degradable: false }
};

function sanitizeRawSummary(error) {
  if (!error) {return 'unknown';}
  const name = error.name || 'Error';
  let msg = error.message || String(error);
  msg = msg.replace(/\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b/g, '[IP]');
  msg = msg.replace(/:\d{2,5}\b/g, ':[PORT]');
  if (msg.length > 120) {msg = msg.substring(0, 120) + '...';}
  return name + ': ' + msg;
}

function matchErrorCode(error, stage) {
  const msg = (error && error.message ? error.message : String(error || '')).toLowerCase();
  const name = (error && error.name ? error.name : '').toLowerCase();

  if (msg.includes('setremotedescription') || msg.includes('invalid sdp')) {return 'SDP_PARSE_ERROR';}
  if (msg.includes('ice') || msg.includes('ice failed')) {return 'MEDIA_CONNECT_ERROR';}
  if (msg.includes('websocket') || msg.includes('fetch') || msg.includes('network')) {return 'SIGNALING_ERROR';}
  if (msg.includes('getusermedia') || msg.includes('permission') || name.includes('notallowederror')) {return 'CAPTURE_ERROR';}
  if (msg.includes('getdisplaymedia')) {return 'CAPTURE_ERROR';}
  return STAGE_CODES[stage] || 'SIGNALING_ERROR';
}

export function mapCastError(error, stage, context = {}) {
  const normalizedStage = VALID_STAGES.includes(stage) ? stage : 'SIGNALING';
  const code = matchErrorCode(error, normalizedStage);
  let recovery = STAGE_RECOVERY[normalizedStage] || { recoverable: false, degradable: false };

  if (code === 'RETRY_LIMIT_EXCEEDED') {
    recovery = { recoverable: false, degradable: false };
  }

  return {
    code,
    stage: normalizedStage,
    userMessage: getMessage(code) || getMessage(STAGE_CODES[normalizedStage]) || '投屏失败，请重试',
    rawSummary: sanitizeRawSummary(error),
    recoverable: recovery.recoverable,
    degradable: recovery.degradable
  };
}
