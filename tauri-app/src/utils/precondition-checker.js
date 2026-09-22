function fetchWithTimeout(url, timeoutMs) {
  return new Promise((resolve) => {
    let settled = false;
    const timer = setTimeout(() => {
      if (settled) {return;}
      settled = true;
      resolve({ ok: false, error: 'timeout' });
    }, timeoutMs);

    try {
      fetch(url, { method: 'GET', mode: 'no-cors', cache: 'no-cache' })
        .then((resp) => {
          if (settled) {return;}
          settled = true;
          clearTimeout(timer);
          resolve({ ok: true, status: resp.status });
        })
        .catch((err) => {
          if (settled) {return;}
          settled = true;
          clearTimeout(timer);
          resolve({ ok: false, error: err && err.message ? err.message : 'fetch failed' });
        });
    } catch (e) {
      if (settled) {return;}
      settled = true;
      clearTimeout(timer);
      resolve({ ok: false, error: e.message || 'fetch exception' });
    }
  });
}

export async function checkPreconditions(options = {}) {
  const timeoutMs = options.timeoutMs || 2000;
  const failures = [];

  if (options.signalingServerUrl) {
    const sigResult = await fetchWithTimeout(options.signalingServerUrl, timeoutMs);
    if (!sigResult.ok) {
      failures.push({ code: 'SIGNALING_UNREACHABLE', message: '投屏失败：无法连接信令服务器，请检查网络' });
    }
  }

  if (options.mediaServerUrl) {
    const mediaResult = await fetchWithTimeout(options.mediaServerUrl, timeoutMs);
    if (!mediaResult.ok) {
      failures.push({ code: 'MEDIA_SERVER_OFFLINE', message: '投屏失败：流媒体服务器未就绪，请稍后重试' });
    }
  }

  return { passed: failures.length === 0, failures };
}
