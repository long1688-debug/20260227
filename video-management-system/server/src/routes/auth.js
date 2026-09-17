const express = require('express');
const router = express.Router();
const bcrypt = require('bcryptjs');
const jwt = require('jsonwebtoken');
const axios = require('axios');
const crypto = require('crypto');
const { loadDB, saveDB, uuidv4 } = require('../database');

const AUTH_SERVER_URL = process.env.AUTH_SERVER_URL || 'http://localhost:3001';
const MODULE_NAME = 'video-management';
const MODULE_SECRET = process.env.MODULE_SECRET || 'video-management-secret-2026';
const JWT_SECRET = process.env.JWT_SECRET || 'video-management-secret-key-2026';

// 生成请求签名
function generateSignature(method, url, body) {
  const timestamp = Date.now().toString();
  const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;
  const signature = crypto.createHmac('sha256', MODULE_SECRET).update(data).digest('hex');
  return { signature, timestamp };
}

// 用户登录 - 转发到统一认证服务器（带签名保护）
router.post('/login', async (req, res) => {
  try {
    const { username, password } = req.body;
    if (!username || !password) {
      return res.status(400).json({ message: '用户名和密码不能为空' });
    }

    const { signature, timestamp } = generateSignature('POST', '/api/auth/login', { username, password, module_name: MODULE_NAME });

    const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/login`, {
      username, password, module_name: MODULE_NAME
    }, {
      headers: {
        'X-Request-Signature': signature,
        'X-Request-Timestamp': timestamp
      }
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

    res.json(response.data);
  } catch (error) {
    if (error.response) {
      res.status(error.response.status).json({ message: error.response.data?.message || '登录失败' });
    } else {
      res.status(500).json({ message: '统一认证服务器连接失败', error: error.message });
    }
  }
});

// 验证 Token - 转发到统一认证服务器
router.post('/verify', async (req, res) => {
  try {
    const { token } = req.body;
    if (!token) return res.status(400).json({ message: 'Token不能为空' });

    const { signature, timestamp } = generateSignature('POST', '/api/auth/verify', { token });

    const response = await axios.post(`${AUTH_SERVER_URL}/api/auth/verify`, { token }, {
      headers: {
        'X-Request-Signature': signature,
        'X-Request-Timestamp': timestamp
      }
    });
    res.json(response.data);
  } catch (error) {
    if (error.response) {
      res.status(error.response.status).json({ message: error.response.data?.message || '验证失败' });
    } else {
      res.status(500).json({ message: '统一认证服务器连接失败', error: error.message });
    }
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
