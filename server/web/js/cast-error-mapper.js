(function (global) {
  'use strict';

  var MESSAGES = {
    PRECHECK_FAILED: '投屏前置条件不满足，请检查网络与服务器状态',
    SIGNALING_ERROR: '投屏失败：无法连接信令服务器，请检查网络',
    SDP_PARSE_ERROR: '投屏失败：连接协商异常，请重试',
    MEDIA_CONNECT_ERROR: '投屏失败：媒体连接超时，请重试',
    CAPTURE_ERROR: '投屏失败：摄像头不可用，请检查是否有其他应用占用',
    DEGRADE_FAILED: '投屏失败：媒体服务异常，请联系管理员',
    RETRY_LIMIT_EXCEEDED: '多次重试失败，请检查手机与教室网络环境后重试，或联系管理员'
  };

  var STAGE_CODES = {
    PRECHECK: 'PRECHECK_FAILED',
    SIGNALING: 'SIGNALING_ERROR',
    SDP_PARSE: 'SDP_PARSE_ERROR',
    MEDIA_CONNECT: 'MEDIA_CONNECT_ERROR',
    CAPTURE: 'CAPTURE_ERROR'
  };

  var VALID_STAGES = ['PRECHECK', 'SIGNALING', 'SDP_PARSE', 'MEDIA_CONNECT', 'CAPTURE'];

  var STAGE_RECOVERY = {
    PRECHECK: { recoverable: false, degradable: false },
    SIGNALING: { recoverable: true, degradable: false },
    SDP_PARSE: { recoverable: true, degradable: true },
    MEDIA_CONNECT: { recoverable: true, degradable: true },
    CAPTURE: { recoverable: true, degradable: false }
  };

  function sanitizeRawSummary(error) {
    if (!error) return 'unknown';
    var name = error.name || 'Error';
    var msg = error.message || String(error);
    msg = msg.replace(/\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b/g, '[IP]');
    msg = msg.replace(/:\d{2,5}\b/g, ':[PORT]');
    if (msg.length > 120) {
      msg = msg.substring(0, 120) + '...';
    }
    return name + ': ' + msg;
  }

  function matchErrorCode(error, stage) {
    var msg = (error && error.message ? error.message : String(error || '')).toLowerCase();
    var name = (error && error.name ? error.name : '').toLowerCase();

    if (msg.indexOf('setremotedescription') !== -1 || msg.indexOf('invalid sdp') !== -1) {
      return 'SDP_PARSE_ERROR';
    }
    if (msg.indexOf('ice') !== -1 || msg.indexOf('ice failed') !== -1) {
      return 'MEDIA_CONNECT_ERROR';
    }
    if (msg.indexOf('websocket') !== -1 || msg.indexOf('fetch') !== -1 || msg.indexOf('network') !== -1) {
      return 'SIGNALING_ERROR';
    }
    if (msg.indexOf('getusermedia') !== -1 || msg.indexOf('permission') !== -1 || name.indexOf('notallowederror') !== -1) {
      return 'CAPTURE_ERROR';
    }
    if (msg.indexOf('getdisplaymedia') !== -1) {
      return 'CAPTURE_ERROR';
    }

    return STAGE_CODES[stage] || 'SIGNALING_ERROR';
  }

  function mapCastError(error, stage, context) {
    var ctx = context || {};
    var normalizedStage = VALID_STAGES.indexOf(stage) !== -1 ? stage : 'SIGNALING';
    var code = matchErrorCode(error, normalizedStage);
    var recovery = STAGE_RECOVERY[normalizedStage] || { recoverable: false, degradable: false };

    if (code === 'RETRY_LIMIT_EXCEEDED') {
      recovery = { recoverable: false, degradable: false };
    }

    return {
      code: code,
      stage: normalizedStage,
      userMessage: MESSAGES[code] || MESSAGES[STAGE_CODES[normalizedStage]] || '投屏失败，请重试',
      rawSummary: sanitizeRawSummary(error),
      recoverable: recovery.recoverable,
      degradable: recovery.degradable
    };
  }

  global.CastErrorMessages = MESSAGES;
  global.ErrorMapper = { mapCastError: mapCastError };
})(typeof window !== 'undefined' ? window : this);
