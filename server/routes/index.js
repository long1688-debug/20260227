const { CONFIG } = require('../lib/state');
const { sendJSON } = require('../lib/utils');

const healthRoutes = require('./health');
const studentsRoutes = require('./students');
const castRoutes = require('./cast');
const visionRoutes = require('./vision');
const examRoutes = require('./exam');
const trainingRoutes = require('./training');
const miscRoutes = require('./misc');
const staticRoutes = require('./static');

const routeHandlers = [
  healthRoutes,
  studentsRoutes,
  castRoutes,
  visionRoutes,
  examRoutes,
  trainingRoutes,
  miscRoutes,
];

module.exports = async function handleRequest(req, res, pathname, url) {
  try {
    const isHttpsRequest = req.socket && req.socket.encrypted;
    const requestProtocol = isHttpsRequest ? 'https' : 'http';
    const requestPort = isHttpsRequest ? CONFIG.httpsPort : CONFIG.httpPort;
    const extra = { isHttpsRequest, requestProtocol, requestPort };

    if (!isHttpsRequest && (pathname === '/mobile-cast' || pathname === '/mobile-cast/')) {
      const hostHeader = req.headers.host || `${CONFIG.httpPort}`;
      const hostWithoutPort = hostHeader.split(':')[0];
      const httpsUrl = `https://${hostWithoutPort}:${CONFIG.httpsPort}/mobile-cast${url.search}`;
      res.writeHead(302, { 'Location': httpsUrl });
      res.end();
      return;
    }

    for (const handler of routeHandlers) {
      const handled = await handler(req, res, pathname, url, extra);
      if (handled) return;
    }

    if (pathname.startsWith('/api/')) {
      sendJSON(res, { success: false, message: `API 端点未实现: ${pathname}` }, 404);
      return;
    }

    await staticRoutes(req, res, pathname, url, extra);
  } catch (error) {
    console.error('请求处理错误:', error);
    sendJSON(res, { error: 'Internal Server Error' }, 500);
  }
};
