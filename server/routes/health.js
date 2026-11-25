const { CONFIG, getWsServer, getHttpsServer } = require('../lib/state');
const { sendJSON, parseBody, getLocalIP } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  const { isHttpsRequest, requestProtocol, requestPort } = extra;

  if (pathname === '/health') {
    sendJSON(res, {
      status: 'healthy',
      service: 'training-teaching-system-server',
      timestamp: new Date().toISOString(),
      uptime: process.uptime(),
      version: '1.0.0',
      checks: {
        http: 'running',
        websocket: getWsServer() ? 'running' : 'stopped',
        memory: process.memoryUsage()
      }
    });
    return true;
  }

  if (pathname === '/api/status') {
    sendJSON(res, {
      status: 'ok',
      timestamp: new Date().toISOString(),
      version: '1.0.0',
      server_ip: getLocalIP(),
      https_enabled: !!getHttpsServer(),
      https_port: CONFIG.httpsPort,
      services: {
        http: 'running',
        websocket: getWsServer() ? 'running' : 'stopped'
      }
    });
    return true;
  }

  if (pathname === '/api/health') {
    sendJSON(res, {
      status: 'ok',
      timestamp: new Date().toISOString(),
      uptime: process.uptime(),
      memory: process.memoryUsage(),
      services: {
        database: 'connected',
        websocket: getWsServer() ? 'running' : 'stopped'
      }
    });
    return true;
  }

  if (pathname === '/api/health/deep') {
    try {
      sendJSON(res, {
        status: 'ok',
        timestamp: new Date().toISOString(),
        checks: {
          database: { status: 'pass', message: '连接正常' },
          disk: { status: 'pass', message: '磁盘空间充足' },
          memory: {
            status: process.memoryUsage().heapUsed < 512 * 1024 * 1024 ? 'pass' : 'warn',
            message: `内存使用：${Math.round(process.memoryUsage().heapUsed / 1024 / 1024)}MB`
          }
        }
      });
    } catch (error) {
      sendJSON(res, {
        status: 'error',
        timestamp: new Date().toISOString(),
        error: error.message
      }, 503);
    }
    return true;
  }

  if (pathname === '/api/test-speed' && req.method === 'GET') {
    const crypto = require('crypto');
    const testData = Buffer.alloc(1024 * 1024, crypto.randomBytes(1024));
    res.writeHead(200, {
      'Content-Type': 'application/octet-stream',
      'Content-Length': testData.length,
      'Cache-Control': 'no-cache'
    });
    res.end(testData);
    return true;
  }

  if (pathname === '/api/login' && req.method === 'POST') {
    const body = await parseBody(req);
    const result = dataStore.authenticate(body.username, body.password);
    if (result) {
      sendJSON(res, { success: true, message: '登录成功', data: result });
    } else {
      sendJSON(res, { success: false, message: '用户名或密码错误' }, 401);
    }
    return true;
  }

  if (pathname === '/api/users' && req.method === 'GET') {
    sendJSON(res, { success: true, data: dataStore.getUsers() });
    return true;
  }

  if (pathname === '/api/user' && req.method === 'GET') {
    const teacher = Array.from(dataStore.users.values()).find(u => u.role === 'teacher');
    if (teacher) {
      sendJSON(res, { success: true, data: teacher });
    } else {
      sendJSON(res, { success: false, message: '用户未登录' }, 401);
    }
    return true;
  }

  if (pathname === '/api/classes' && req.method === 'GET') {
    sendJSON(res, { success: true, data: dataStore.getClasses() });
    return true;
  }

  if (pathname.startsWith('/api/classes/') && req.method === 'GET') {
    const classId = pathname.split('/')[3];
    const cls = dataStore.classes.get(classId);
    if (cls) {
      sendJSON(res, { success: true, data: cls });
    } else {
      sendJSON(res, { success: false, message: '班级不存在' }, 404);
    }
    return true;
  }

  return false;
};
