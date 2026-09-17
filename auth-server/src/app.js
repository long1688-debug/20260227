const express = require('express');
const cors = require('cors');
const jwt = require('jsonwebtoken');
const bcrypt = require('bcryptjs');
const crypto = require('crypto');
const { v4: uuidv4 } = require('uuid');
const fs = require('fs');
const path = require('path');

const app = express();
const PORT = 3001;
const JWT_SECRET = process.env.JWT_SECRET || 'unified-auth-secret-key-2026-' + crypto.randomBytes(32).toString('hex');
const DB_PATH = path.join(__dirname, '..', 'data', 'auth-db.json');
const SECURITY_CONFIG = {
  maxLoginAttempts: 5,
  lockoutDuration: 15 * 60 * 1000,
  tokenExpiry: '24h',
  enableRateLimit: true,
  enableIPWhitelist: false,
  enableRequestSigning: true,
  enableFingerprint: true
};

app.use(cors({
  origin: process.env.ALLOWED_ORIGINS?.split(',') || ['http://localhost:5174', 'http://localhost:5173'],
  credentials: true
}));
app.use(express.json({ limit: '10mb' }));

const dataDir = path.join(__dirname, '..', 'data');
if (!fs.existsSync(dataDir)) {
  fs.mkdirSync(dataDir, { recursive: true });
}

function loadDB() {
  if (!fs.existsSync(DB_PATH)) {
    const initialDB = {
      modules: [],
      users: [],
      tokens: [],
      permissions: [],
      loginAttempts: [],
      ipBlacklist: [],
      requestLogs: []
    };
    fs.writeFileSync(DB_PATH, JSON.stringify(initialDB, null, 2));
    return initialDB;
  }
  return JSON.parse(fs.readFileSync(DB_PATH, 'utf8'));
}

function saveDB(db) {
  fs.writeFileSync(DB_PATH, JSON.stringify(db, null, 2));
}

// ==================== 安全防护中间件 ====================

// 请求签名验证
function verifyRequestSignature(req, res, next) {
  if (!SECURITY_CONFIG.enableRequestSigning) return next();

  const signature = req.headers['x-request-signature'];
  const timestamp = req.headers['x-request-timestamp'];

  if (!signature || !timestamp) {
    return res.status(401).json({ message: '缺少请求签名' });
  }

  const now = Date.now();
  if (Math.abs(now - parseInt(timestamp)) > 5 * 60 * 1000) {
    return res.status(401).json({ message: '请求已过期' });
  }

  const expectedSignature = crypto.createHmac('sha256', JWT_SECRET)
    .update(`${req.method}${req.originalUrl}${timestamp}${JSON.stringify(req.body)}`)
    .digest('hex');

  if (signature !== expectedSignature) {
    return res.status(401).json({ message: '请求签名无效' });
  }

  next();
}

// IP 限流
const rateLimitMap = new Map();
function rateLimit(req, res, next) {
  if (!SECURITY_CONFIG.enableRateLimit) return next();

  const ip = req.ip || req.connection.remoteAddress;
  const now = Date.now();
  const windowMs = 15 * 60 * 1000;
  const maxRequests = 100;

  if (!rateLimitMap.has(ip)) {
    rateLimitMap.set(ip, []);
  }

  const requests = rateLimitMap.get(ip).filter(time => now - time < windowMs);

  if (requests.length >= maxRequests) {
    return res.status(429).json({ message: '请求过于频繁，请稍后再试' });
  }

  requests.push(now);
  rateLimitMap.set(ip, requests);
  next();
}

// IP 黑名单检查
function checkIPBlacklist(req, res, next) {
  const ip = req.ip || req.connection.remoteAddress;
  const db = loadDB();

  if (db.ipBlacklist.includes(ip)) {
    return res.status(403).json({ message: 'IP已被封禁' });
  }

  next();
}

// 登录尝试限制
function checkLoginAttempts(req, res, next) {
  const { username } = req.body;
  if (!username) return next();

  const db = loadDB();
  const now = Date.now();
  const recentAttempts = db.loginAttempts.filter(attempt =>
    attempt.username === username &&
    now - attempt.timestamp < SECURITY_CONFIG.lockoutDuration
  );

  if (recentAttempts.length >= SECURITY_CONFIG.maxLoginAttempts) {
    const lockoutEnd = recentAttempts[0].timestamp + SECURITY_CONFIG.lockoutDuration;
    const remainingTime = Math.ceil((lockoutEnd - now) / 1000 / 60);
    return res.status(429).json({
      message: `登录尝试次数过多，请${remainingTime}分钟后再试`,
      remainingMinutes: remainingTime
    });
  }

  next();
}

// 请求指纹验证
function generateRequestFingerprint(req) {
  const userAgent = req.headers['user-agent'] || '';
  const acceptLanguage = req.headers['accept-language'] || '';
  const acceptEncoding = req.headers['accept-encoding'] || '';

  return crypto.createHash('sha256')
    .update(`${userAgent}${acceptLanguage}${acceptEncoding}${req.ip}`)
    .digest('hex');
}

// 安全日志记录
function logSecurityEvent(event, details) {
  const db = loadDB();
  if (!db.securityLogs) db.securityLogs = [];

  db.securityLogs.unshift({
    id: uuidv4(),
    event,
    details,
    timestamp: new Date().toISOString(),
    ip: details.ip || 'unknown'
  });

  if (db.securityLogs.length > 10000) {
    db.securityLogs = db.securityLogs.slice(0, 10000);
  }

  saveDB(db);
}

// ==================== 应用中间件 ====================

app.use(checkIPBlacklist);
app.use(rateLimit);
app.use(verifyRequestSignature);

// ==================== 模块注册 ====================

app.post('/api/modules/register', (req, res) => {
  try {
    const { name, type, description, admin_user, admin_password } = req.body;

    if (!name || !type) {
      return res.status(400).json({ message: '模块名称和类型不能为空' });
    }

    const db = loadDB();

    if (db.modules.find(m => m.name === name)) {
      return res.status(400).json({ message: '模块已存在' });
    }

    const module = {
      id: uuidv4(),
      name,
      type,
      description: description || '',
      api_key: `key_${uuidv4()}`,
      api_secret: `secret_${uuidv4()}`,
      status: 'active',
      created_at: new Date().toISOString()
    };

    db.modules.push(module);

    if (admin_user && admin_password) {
      db.users.push({
        id: uuidv4(),
        module_id: module.id,
        username: admin_user,
        password: bcrypt.hashSync(admin_password, 10),
        role: 'admin',
        status: 'active',
        created_at: new Date().toISOString()
      });
    }

    saveDB(db);

    logSecurityEvent('module_register', {
      moduleName: name,
      moduleType: type,
      ip: req.ip
    });

    res.json({
      code: 200,
      message: '模块注册成功',
      data: {
        module_id: module.id,
        api_key: module.api_key,
        api_secret: module.api_secret
      }
    });
  } catch (error) {
    res.status(500).json({ message: '模块注册失败', error: error.message });
  }
});

app.get('/api/modules', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.modules });
  } catch (error) {
    res.status(500).json({ message: '获取模块列表失败', error: error.message });
  }
});

// ==================== 用户认证 ====================

app.post('/api/auth/login', checkLoginAttempts, async (req, res) => {
  try {
    const { username, password, module_name } = req.body;

    if (!username || !password) {
      return res.status(400).json({ message: '用户名和密码不能为空' });
    }

    const db = loadDB();
    const module = db.modules.find(m => m.name === module_name);

    if (!module) {
      return res.status(400).json({ message: '模块不存在' });
    }

    const user = db.users.find(u => u.username === username && u.module_id === module.id);

    if (!user) {
      db.loginAttempts.push({
        id: uuidv4(),
        username,
        timestamp: Date.now(),
        ip: req.ip,
        success: false
      });
      saveDB(db);

      logSecurityEvent('login_failed', { username, ip: req.ip, reason: 'user_not_found' });

      return res.status(401).json({ message: '用户名或密码错误' });
    }

    const isPasswordValid = bcrypt.compareSync(password, user.password);

    if (!isPasswordValid) {
      db.loginAttempts.push({
        id: uuidv4(),
        username,
        timestamp: Date.now(),
        ip: req.ip,
        success: false
      });
      saveDB(db);

      logSecurityEvent('login_failed', { username, ip: req.ip, reason: 'invalid_password' });

      return res.status(401).json({ message: '用户名或密码错误' });
    }

    const fingerprint = SECURITY_CONFIG.enableFingerprint ? generateRequestFingerprint(req) : null;

    const token = jwt.sign({
      user_id: user.id,
      username: user.username,
      module_id: module.id,
      module_name: module.name,
      module_type: module.type,
      role: user.role,
      fingerprint,
      jti: uuidv4()
    }, JWT_SECRET, {
      expiresIn: SECURITY_CONFIG.tokenExpiry,
      issuer: 'unified-auth-server',
      audience: module_name
    });

    db.tokens.push({
      id: uuidv4(),
      user_id: user.id,
      token,
      jti: jwt.decode(token).jti,
      fingerprint,
      ip: req.ip,
      user_agent: req.headers['user-agent'],
      expires_at: new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString(),
      created_at: new Date().toISOString()
    });

    db.loginAttempts.push({
      id: uuidv4(),
      username,
      timestamp: Date.now(),
      ip: req.ip,
      success: true
    });

    saveDB(db);

    logSecurityEvent('login_success', { username, ip: req.ip, module: module_name });

    res.json({
      code: 200,
      message: '登录成功',
      data: {
        token,
        user: {
          id: user.id,
          username: user.username,
          role: user.role,
          module_name: module.name,
          module_type: module.type
        }
      }
    });
  } catch (error) {
    res.status(500).json({ message: '登录失败', error: error.message });
  }
});

// 验证 Token
app.post('/api/auth/verify', (req, res) => {
  try {
    const { token } = req.body;

    if (!token) {
      return res.status(400).json({ message: 'Token不能为空' });
    }

    const decoded = jwt.verify(token, JWT_SECRET);

    const db = loadDB();
    const tokenRecord = db.tokens.find(t => t.jti === decoded.jti);

    if (!tokenRecord) {
      logSecurityEvent('token_invalid', { jti: decoded.jti, ip: req.ip });
      return res.status(401).json({ message: 'Token无效' });
    }

    if (new Date(tokenRecord.expires_at) < new Date()) {
      return res.status(401).json({ message: 'Token已过期' });
    }

    if (SECURITY_CONFIG.enableFingerprint && tokenRecord.fingerprint) {
      const currentFingerprint = generateRequestFingerprint(req);
      if (tokenRecord.fingerprint !== currentFingerprint) {
        logSecurityEvent('fingerprint_mismatch', { jti: decoded.jti, ip: req.ip });
        return res.status(401).json({ message: 'Token验证失败' });
      }
    }

    res.json({
      code: 200,
      data: {
        valid: true,
        user_id: decoded.user_id,
        username: decoded.username,
        module_id: decoded.module_id,
        module_name: decoded.module_name,
        module_type: decoded.module_type,
        role: decoded.role
      }
    });
  } catch (error) {
    res.status(401).json({ message: 'Token验证失败', error: error.message });
  }
});

// 刷新 Token
app.post('/api/auth/refresh', (req, res) => {
  try {
    const { token } = req.body;

    if (!token) {
      return res.status(400).json({ message: 'Token不能为空' });
    }

    const decoded = jwt.verify(token, JWT_SECRET);

    const db = loadDB();
    const tokenRecord = db.tokens.find(t => t.jti === decoded.jti);

    if (!tokenRecord) {
      return res.status(401).json({ message: 'Token无效' });
    }

    const newToken = jwt.sign({
      user_id: decoded.user_id,
      username: decoded.username,
      module_id: decoded.module_id,
      module_name: decoded.module_name,
      module_type: decoded.module_type,
      role: decoded.role,
      fingerprint: tokenRecord.fingerprint,
      jti: uuidv4()
    }, JWT_SECRET, {
      expiresIn: SECURITY_CONFIG.tokenExpiry,
      issuer: 'unified-auth-server',
      audience: decoded.module_name
    });

    const tokenIndex = db.tokens.findIndex(t => t.jti === decoded.jti);
    if (tokenIndex !== -1) {
      db.tokens[tokenIndex].token = newToken;
      db.tokens[tokenIndex].jti = jwt.decode(newToken).jti;
      db.tokens[tokenIndex].expires_at = new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString();
      saveDB(db);
    }

    logSecurityEvent('token_refresh', { username: decoded.username, ip: req.ip });

    res.json({
      code: 200,
      message: 'Token刷新成功',
      data: { token: newToken }
    });
  } catch (error) {
    res.status(401).json({ message: 'Token刷新失败', error: error.message });
  }
});

// ==================== 权限管理 ====================

app.get('/api/modules/:id/permissions', (req, res) => {
  try {
    const db = loadDB();
    const permissions = db.permissions.filter(p => p.module_id === req.params.id);
    res.json({ code: 200, data: permissions });
  } catch (error) {
    res.status(500).json({ message: '获取权限失败', error: error.message });
  }
});

app.post('/api/modules/:id/permissions', (req, res) => {
  try {
    const { permissions } = req.body;
    const db = loadDB();

    db.permissions = db.permissions.filter(p => p.module_id !== req.params.id);

    permissions.forEach(perm => {
      db.permissions.push({
        id: uuidv4(),
        module_id: req.params.id,
        resource: perm.resource,
        action: perm.action,
        created_at: new Date().toISOString()
      });
    });

    saveDB(db);
    res.json({ code: 200, message: '权限设置成功' });
  } catch (error) {
    res.status(500).json({ message: '设置权限失败', error: error.message });
  }
});

// ==================== 安全管理 ====================

// 获取安全日志
app.get('/api/security/logs', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 50 } = req.query;
    const logs = db.securityLogs || [];

    res.json({
      code: 200,
      data: {
        list: logs.slice((page - 1) * pageSize, page * pageSize),
        total: logs.length
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取安全日志失败', error: error.message });
  }
});

// 封禁IP
app.post('/api/security/blacklist', (req, res) => {
  try {
    const { ip, reason } = req.body;
    if (!ip) return res.status(400).json({ message: 'IP不能为空' });

    const db = loadDB();
    if (!db.ipBlacklist) db.ipBlacklist = [];

    if (!db.ipBlacklist.includes(ip)) {
      db.ipBlacklist.push(ip);
      saveDB(db);

      logSecurityEvent('ip_blacklisted', { ip, reason });
    }

    res.json({ code: 200, message: 'IP已封禁' });
  } catch (error) {
    res.status(500).json({ message: '封禁IP失败', error: error.message });
  }
});

// 解除IP封禁
app.delete('/api/security/blacklist/:ip', (req, res) => {
  try {
    const db = loadDB();
    db.ipBlacklist = (db.ipBlacklist || []).filter(ip => ip !== req.params.ip);
    saveDB(db);

    logSecurityEvent('ip_whitelisted', { ip: req.params.ip });

    res.json({ code: 200, message: 'IP已解除封禁' });
  } catch (error) {
    res.status(500).json({ message: '解除封禁失败', error: error.message });
  }
});

// 强制用户下线
app.post('/api/security/logout', (req, res) => {
  try {
    const { user_id } = req.body;
    if (!user_id) return res.status(400).json({ message: '用户ID不能为空' });

    const db = loadDB();
    db.tokens = db.tokens.filter(t => t.user_id !== user_id);
    saveDB(db);

    logSecurityEvent('force_logout', { user_id });

    res.json({ code: 200, message: '用户已强制下线' });
  } catch (error) {
    res.status(500).json({ message: '强制下线失败', error: error.message });
  }
});

// ==================== 中间件 ====================

function authenticateToken(req, res, next) {
  const authHeader = req.headers['authorization'];
  const token = authHeader && authHeader.split(' ')[1];

  if (!token) {
    return res.status(401).json({ message: '未提供认证Token' });
  }

  try {
    const decoded = jwt.verify(token, JWT_SECRET);

    const db = loadDB();
    const tokenRecord = db.tokens.find(t => t.jti === decoded.jti);

    if (!tokenRecord) {
      return res.status(401).json({ message: 'Token无效' });
    }

    if (new Date(tokenRecord.expires_at) < new Date()) {
      return res.status(401).json({ message: 'Token已过期' });
    }

    req.user = decoded;
    next();
  } catch (error) {
    res.status(403).json({ message: 'Token无效或已过期' });
  }
}

function requirePermission(resource, action) {
  return (req, res, next) => {
    const db = loadDB();
    const permission = db.permissions.find(
      p => p.module_id === req.user.module_id &&
        p.resource === resource &&
        p.action === action
    );

    if (!permission) {
      return res.status(403).json({ message: '没有权限执行此操作' });
    }

    next();
  };
}

// ==================== 健康检查 ====================

app.get('/health', (req, res) => {
  res.json({
    status: 'ok',
    service: 'unified-auth-server',
    timestamp: new Date().toISOString(),
    security: {
      rateLimit: SECURITY_CONFIG.enableRateLimit,
      requestSigning: SECURITY_CONFIG.enableRequestSigning,
      fingerprint: SECURITY_CONFIG.enableFingerprint
    }
  });
});

// 启动服务器
app.listen(PORT, () => {
  console.log(`✓ 统一认证服务器已启动: http://localhost:${PORT}`);
  console.log(`✓ 安全防护已启用:`);
  console.log(`  - 请求签名验证: ${SECURITY_CONFIG.enableRequestSigning}`);
  console.log(`  - IP限流: ${SECURITY_CONFIG.enableRateLimit}`);
  console.log(`  - 登录尝试限制: ${SECURITY_CONFIG.maxLoginAttempts}次/${SECURITY_CONFIG.lockoutDuration / 60000}分钟`);
  console.log(`  - 请求指纹验证: ${SECURITY_CONFIG.enableFingerprint}`);
});

module.exports = { app, authenticateToken, requirePermission, JWT_SECRET };
