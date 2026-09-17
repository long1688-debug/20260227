const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');
const jwt = require('jsonwebtoken');
const bcrypt = require('bcryptjs');

// 获取用户列表
router.get('/users', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 20 } = req.query;
    const total = db.users.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);
    const users = db.users.slice(start, end).map(({ password, ...user }) => user);
    res.json({ code: 200, data: { list: users, total, page: parseInt(page), pageSize: parseInt(pageSize) } });
  } catch (error) { res.status(500).json({ message: '获取用户列表失败', error: error.message }); }
});

// 创建用户
router.post('/users', (req, res) => {
  try {
    const db = loadDB();
    const hashedPassword = bcrypt.hashSync(req.body.password, 10);
    const user = { id: uuidv4(), ...req.body, password: hashedPassword, created_at: new Date().toISOString() };
    db.users.push(user);
    saveDB(db);
    const { password, ...userWithoutPassword } = user;
    res.json({ code: 200, message: '创建成功', data: userWithoutPassword });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});

// 更新用户
router.put('/users/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.users.findIndex(u => u.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '用户不存在' });
    if (req.body.password) req.body.password = bcrypt.hashSync(req.body.password, 10);
    db.users[index] = { ...db.users[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    const { password, ...userWithoutPassword } = db.users[index];
    res.json({ code: 200, message: '更新成功', data: userWithoutPassword });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 删除用户
router.delete('/users/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.users.findIndex(u => u.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '用户不存在' });
    db.users.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 获取系统参数
router.get('/params', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.system_params || [] });
  } catch (error) { res.status(500).json({ message: '获取系统参数失败', error: error.message }); }
});

// 更新系统参数
router.put('/params', (req, res) => {
  try {
    const db = loadDB();
    if (!db.system_params) db.system_params = [];
    const params = req.body;
    Object.keys(params).forEach(key => {
      const index = db.system_params.findIndex(p => p.key === key);
      if (index === -1) db.system_params.push({ key, value: params[key], updated_at: new Date().toISOString() });
      else db.system_params[index].value = params[key];
    });
    saveDB(db);
    res.json({ code: 200, message: '更新成功' });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 获取产品信息
router.get('/product-info', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.product_info || { name: '视频管理系统', version: '1.0.0', copyright: '© 2026' } });
  } catch (error) { res.status(500).json({ message: '获取产品信息失败', error: error.message }); }
});

// 更新产品信息
router.put('/product-info', (req, res) => {
  try {
    const db = loadDB();
    db.product_info = { ...db.product_info, ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.product_info });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

module.exports = router;
