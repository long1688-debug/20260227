const express = require('express');
const router = express.Router();
const bcrypt = require('bcryptjs');
const jwt = require('jsonwebtoken');
const axios = require('axios');
const crypto = require('crypto');
const { loadDB, saveDB, uuidv4 } = require('../database');

// 统一授权管理端（8083）：原独立 auth-server 已合并，账号认证由唯一授权管理端提供
const AUTH_SERVER_URL = process.env.AUTH_SERVER_URL || 'http://localhost:8083';
const MODULE_NAME = 'video-management';
// 请求签名密钥：默认值与统一授权管理端 JWT_SECRET 对齐（auth-app.js）
const MODULE_SECRET = process.env.MODULE_SECRET || 'unified-auth-secret-key-2026';
// 本地 JWT 密钥：与统一授权端签发密钥保持一致，可本地直接验证统一授权签发的 token
const JWT_SECRET = process.env.JWT_SECRET || 'unified-auth-secret-key-2026';

// 生成请求签名
function generateSignature(method, url, body) {
  const timestamp = Date.now().toString();
  const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;
  const signature = crypto.createHmac('sha256', MODULE_SECRET).update(data).digest('hex');
  return { signature, timestamp };
}

// 用户登录 - 优先转发到统一认证服务器，失败时回退到本地认证
router.post('/login', async (req, res) => {
  try {
    const { username, password } = req.body;
    if (!username || !password) {
      return res.status(400).json({ message: '用户名和密码不能为空' });
    }

    // 尝试转发到统一认证服务器
    try {
      const { signature, timestamp } = generateSignature('POST', '/api/auth/login', { username, password, module_name: MODULE_NAME });

      const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/login`, {
        username, password, module_name: MODULE_NAME
      }, {
        headers: {
          'X-Request-Signature': signature,
          'X-Request-Timestamp': timestamp
        },
        timeout: 5000
      });

      const db = loadDB();
      const localUser = db.users.find(u => u.username === username);
      if (!localUser) {
        const newUser = {
          id: response.data.data.user.id,
          username: response.data.data.user.username,
          real_name: response.data.data.user.username,
          role: response.data.data.user.role,
          status: 'active',
          source: 'unified_auth',
          created_at: new Date().toISOString()
        };
        db.users.push(newUser);
        saveDB(db);
      }

      return res.json(response.data);
    } catch (authError) {
      // 统一认证服务器不可用，回退到本地认证
      console.log('[auth] 统一认证服务器不可用，使用本地认证回退');
      
      const db = loadDB();
      const localUser = db.users.find(u => u.username === username);
      
      if (!localUser) {
        return res.status(401).json({ message: '用户名或密码错误' });
      }
      
      if (localUser.status === 'disabled') {
        return res.status(403).json({ message: '账号已被禁用' });
      }
      
      const passwordMatch = bcrypt.compareSync(password, localUser.password);
      if (!passwordMatch) {
        return res.status(401).json({ message: '用户名或密码错误' });
      }
      
      // 生成本地 JWT token
      const token = jwt.sign(
        {
          id: localUser.id,
          username: localUser.username,
          role: localUser.role,
          source: 'local'
        },
        JWT_SECRET,
        { expiresIn: '24h' }
      );
      
      return res.json({
        code: 200,
        message: '登录成功',
        data: {
          token,
          user: {
            id: localUser.id,
            username: localUser.username,
            real_name: localUser.real_name,
            role: localUser.role
          }
        }
      });
    }
  } catch (error) {
    console.error('[auth] 登录异常:', error);
    res.status(500).json({ message: '登录失败', error: error.message });
  }
});

// 验证 Token - 优先转发到统一认证服务器，失败时本地验证
router.post('/verify', async (req, res) => {
  try {
    const { token } = req.body;
    if (!token) return res.status(400).json({ message: 'Token不能为空' });

    // 尝试转发到统一认证服务器
    try {
      const { signature, timestamp } = generateSignature('POST', '/api/auth/verify', { token });

      const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/verify`, { token }, {
        headers: {
          'X-Request-Signature': signature,
          'X-Request-Timestamp': timestamp
        },
        timeout: 5000
      });
      return res.json(response.data);
    } catch (authError) {
      // 回退到本地验证
      console.log('[auth] 统一认证服务器不可用，使用本地验证回退');
      try {
        const decoded = jwt.verify(token, JWT_SECRET);
        const db = loadDB();
        const user = db.users.find(u => u.id === decoded.id);
        if (!user || user.status === 'disabled') {
          return res.status(401).json({ message: 'Token无效或用户已禁用' });
        }
        return res.json({
          code: 200,
          data: {
            user: {
              id: user.id,
              username: user.username,
              real_name: user.real_name,
              role: user.role
            }
          }
        });
      } catch (jwtError) {
        return res.status(401).json({ message: 'Token无效' });
      }
    }
  } catch (error) {
    console.error('[auth] 验证异常:', error);
    res.status(500).json({ message: '验证失败', error: error.message });
  }
});

// 刷新 Token - 转发到统一认证服务器
router.post('/refresh', async (req, res) => {
  try {
    const { token } = req.body;
    if (!token) return res.status(400).json({ message: 'Token不能为空' });

    const { signature, timestamp } = generateSignature('POST', '/api/auth/refresh', { token });

    const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/refresh`, { token }, {
      headers: {
        'X-Request-Signature': signature,
        'X-Request-Timestamp': timestamp
      }
    });
    res.json(response.data);
  } catch (error) {
    if (error.response) {
      res.status(error.response.status).json({ message: error.response.data?.message || '刷新失败' });
    } else {
      res.status(500).json({ message: '统一认证服务器连接失败', error: error.message });
    }
  }
});

// 获取当前用户信息
router.get('/me', (req, res) => {
  try {
    const db = loadDB();
    const user = db.users.find(u => u.id === req.user.id || u.username === req.user.username);
    if (!user) {
      return res.status(404).json({ message: '用户不存在' });
    }
    res.json({
      code: 200,
      data: {
        id: user.id,
        username: user.username,
        real_name: user.real_name,
        role: user.role,
        status: user.status,
        module_name: MODULE_NAME,
        module_type: req.user.module_type || 'video_management'
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取用户信息失败', error: error.message });
  }
});

// 修改密码
router.post('/change-password', (req, res) => {
  try {
    const { oldPassword, newPassword } = req.body;
    if (!oldPassword || !newPassword) {
      return res.status(400).json({ message: '旧密码和新密码不能为空' });
    }
    const db = loadDB();
    const userIndex = db.users.findIndex(u => u.id === req.user.id);
    if (userIndex === -1) {
      return res.status(404).json({ message: '用户不存在' });
    }
    const user = db.users[userIndex];
    const isPasswordValid = bcrypt.compareSync(oldPassword, user.password);
    if (!isPasswordValid) {
      return res.status(401).json({ message: '旧密码错误' });
    }
    db.users[userIndex].password = bcrypt.hashSync(newPassword, 10);
    db.users[userIndex].updated_at = new Date().toISOString();
    saveDB(db);
    res.json({ code: 200, message: '密码修改成功' });
  } catch (error) {
    res.status(500).json({ message: '修改密码失败', error: error.message });
  }
});

module.exports = router;