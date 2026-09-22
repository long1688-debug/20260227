const jwt = require('jsonwebtoken');
const axios = require('axios');
const crypto = require('crypto');

// 统一授权管理端（8083）：原独立 auth-server 已合并，账号认证由唯一授权管理端提供
const JWT_SECRET = process.env.JWT_SECRET || 'unified-auth-secret-key-2026';
const AUTH_SERVER_URL = process.env.AUTH_SERVER_URL || 'http://localhost:8083';
const MODULE_SECRET = process.env.MODULE_SECRET || 'unified-auth-secret-key-2026';
const JWT_EXPIRES_IN = '24h';

// 生成请求签名
function generateSignature(method, url, body) {
  const timestamp = Date.now().toString();
  const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;
  const signature = crypto.createHmac('sha256', MODULE_SECRET).update(data).digest('hex');
  return { signature, timestamp };
}

async function authMiddleware(req, res, next) {
  const token = req.headers.authorization?.replace('Bearer ', '');

  if (!token) {
    return res.status(401).json({ success: false, message: '未提供认证令牌' });
  }

  try {
    const decoded = jwt.verify(token, JWT_SECRET);
    req.user = decoded;
    return next();
  } catch (localError) {
    try {
      const { signature, timestamp } = generateSignature('POST', '/api/auth/verify', { token });

      const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/verify`, { token }, {
        headers: {
          'X-Request-Signature': signature,
          'X-Request-Timestamp': timestamp
        }
      });

      if (response.data.code === 200) {
        req.user = response.data.data;
        return next();
      }
    } catch (authServerError) {
      // 统一认证服务器验证也失败
    }

    return res.status(401).json({ success: false, message: '认证令牌无效或已过期' });
  }
}

function generateToken(user) {
  return jwt.sign(
    { id: user.id, username: user.username, role: user.role },
    JWT_SECRET,
    { expiresIn: JWT_EXPIRES_IN }
  );
}

module.exports = { authMiddleware, generateToken, JWT_SECRET, generateSignature };
