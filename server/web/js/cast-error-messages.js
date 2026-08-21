(function (global) {
  'use strict';

  var ERROR_MESSAGES = {
    PRECHECK_FAILED: {
      'zh-CN': '投屏前置条件不满足，请检查网络与服务器状态',
      detail: { NETWORK_NOT_SAME: '请确保手机与教室连接同一 WiFi 网络', SERVER_UNREACHABLE: '投屏失败：无法连接信令服务器，请检查网络', MEDIA_SERVER_OFFLINE: '投屏失败：流媒体服务器未就绪，请稍后重试' }
    },
    SIGNALING_ERROR: {
      'zh-CN': '投屏失败：无法连接信令服务器，请检查网络',
      detail: { TIMEOUT: '投屏失败：信令交互超时，请重试', UNREACHABLE: '投屏失败：无法连接信令服务器，请检查网络' }
    },
    SDP_PARSE_ERROR: {
      'zh-CN': '投屏失败：连接协商异常，请重试',
      detail: { INVALID_CANDIDATE: '投屏失败：连接协商异常，请重试', EMPTY_SDP: '投屏失败：媒体流未就绪，请确认手机端已开始推流后重试' }
    },
    MEDIA_CONNECT_ERROR: {
      'zh-CN': '投屏失败：媒体连接超时，请重试',
      detail: { ICE_FAILED: '投屏失败：媒体连接超时，请重试', TIMEOUT: '投屏失败：媒体连接超时，请重试' }
    },
    CAPTURE_ERROR: {
      'zh-CN': '投屏失败：摄像头不可用，请检查是否有其他应用占用',
      detail: { NOT_ALLOWED: '投屏失败：摄像头不可用，请检查是否有其他应用占用', NOT_FOUND: '投屏失败：未找到摄像头设备', OVERCONSTRAINED: '投屏失败：摄像头不满足约束条件' }
    },
    DEGRADE_FAILED: {
      'zh-CN': '投屏失败：媒体服务异常，请联系管理员',
      detail: { FLV_FAILED: '投屏失败：媒体服务异常，请联系管理员' }
    },
    RETRY_LIMIT_EXCEEDED: {
      'zh-CN': '多次重试失败，请检查手机与教室网络环境后重试，或联系管理员',
      detail: { DEFAULT: '多次重试失败，请检查手机与教室网络环境后重试，或联系管理员' }
    }
  };

  function getMessage(code, locale) {
    var loc = locale || 'zh-CN';
    var entry = ERROR_MESSAGES[code];
    if (!entry) return '投屏失败，请重试';
    return entry[loc] || entry['zh-CN'];
  }

  function getDetail(code, subCode, locale) {
    var loc = locale || 'zh-CN';
    var entry = ERROR_MESSAGES[code];
    if (!entry || !entry.detail) return getMessage(code, locale);
    return entry.detail[subCode] || getMessage(code, locale);
  }

  global.CastErrorMessages = {
    MESSAGES: ERROR_MESSAGES,
    getMessage: getMessage,
    getDetail: getDetail
  };
})(typeof window !== 'undefined' ? window : this);
