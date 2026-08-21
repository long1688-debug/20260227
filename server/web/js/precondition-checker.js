(function (global) {
  'use strict';

  function fetchWithTimeout(url, timeoutMs) {
    return new Promise(function (resolve) {
      var settled = false;
      var timer = setTimeout(function () {
        if (settled) return;
        settled = true;
        resolve({ ok: false, error: 'timeout' });
      }, timeoutMs);

      try {
        fetch(url, { method: 'GET', mode: 'no-cors', cache: 'no-cache' }).then(function (resp) {
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          resolve({ ok: true, status: resp.status });
        }).catch(function (err) {
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          resolve({ ok: false, error: err && err.message ? err.message : 'fetch failed' });
        });
      } catch (e) {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        resolve({ ok: false, error: e.message || 'fetch exception' });
      }
    });
  }

  async function checkPreconditions(options) {
    var opts = options || {};
    var timeoutMs = opts.timeoutMs || 2000;
    var failures = [];

    if (opts.signalingServerUrl) {
      var sigResult = await fetchWithTimeout(opts.signalingServerUrl, timeoutMs);
      if (!sigResult.ok) {
        failures.push({ code: 'SIGNALING_UNREACHABLE', message: '投屏失败：无法连接信令服务器，请检查网络' });
      }
    }

    if (opts.mediaServerUrl) {
      var mediaResult = await fetchWithTimeout(opts.mediaServerUrl, timeoutMs);
      if (!mediaResult.ok) {
        failures.push({ code: 'MEDIA_SERVER_OFFLINE', message: '投屏失败：流媒体服务器未就绪，请稍后重试' });
      }
    }

    return { passed: failures.length === 0, failures: failures };
  }

  global.PreconditionChecker = { checkPreconditions: checkPreconditions };
})(typeof window !== 'undefined' ? window : this);
