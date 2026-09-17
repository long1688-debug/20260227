const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');

// 获取频道列表
router.get('/channels', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 20 } = req.query;
    const total = db.live_channels.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);
    res.json({ code: 200, data: { list: db.live_channels.slice(start, end), total, page: parseInt(page), pageSize: parseInt(pageSize) } });
  } catch (error) { res.status(500).json({ message: '获取频道列表失败', error: error.message }); }
});

// 创建频道
router.post('/channels', (req, res) => {
  try {
    const db = loadDB();
    const channel = { id: uuidv4(), ...req.body, viewer_count: 0, created_at: new Date().toISOString() };
    db.live_channels.push(channel);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: channel });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});

// 更新频道
router.put('/channels/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.live_channels.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '频道不存在' });
    db.live_channels[index] = { ...db.live_channels[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.live_channels[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 删除频道
router.delete('/channels/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.live_channels.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '频道不存在' });
    db.live_channels.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 获取频道分类列表
router.get('/categories', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.live_categories || [] });
  } catch (error) { res.status(500).json({ message: '获取分类失败', error: error.message }); }
});

// 创建频道分类
router.post('/categories', (req, res) => {
  try {
    const db = loadDB();
    if (!db.live_categories) db.live_categories = [];
    const category = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.live_categories.push(category);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: category });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});

// 更新频道分类
router.put('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.live_categories) db.live_categories = [];
    const index = db.live_categories.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '分类不存在' });
    db.live_categories[index] = { ...db.live_categories[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.live_categories[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 删除频道分类
router.delete('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.live_categories) db.live_categories = [];
    const index = db.live_categories.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '分类不存在' });
    db.live_categories.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 直播监控
router.get('/monitor', (req, res) => {
  try {
    const db = loadDB();
    const channels = db.live_channels || [];
    const onlineChannels = channels.filter(c => c.status === 'online');
    res.json({
      code: 200,
      data: {
        list: channels.map(c => ({ ...c, stream_status: c.status === 'online' ? 'active' : 'inactive', bitrate: c.status === 'online' ? 4000 : 0, resolution: '1920x1080', duration: '02:30:00' })),
        stats: {
          onlineChannels: onlineChannels.length,
          totalViewers: onlineChannels.reduce((sum, c) => sum + (c.viewer_count || 0), 0),
          todayLive: Math.floor(Math.random() * 10) + 5,
          errorChannels: channels.filter(c => c.status === 'error').length
        }
      }
    });
  } catch (error) { res.status(500).json({ message: '获取监控数据失败', error: error.message }); }
});

module.exports = router;
