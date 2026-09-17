const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');

// 获取课件列表
router.get('/', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 20 } = req.query;
    const total = db.courseware.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);

    res.json({
      code: 200,
      data: {
        list: db.courseware.slice(start, end),
        total,
        page: parseInt(page),
        pageSize: parseInt(pageSize)
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取课件列表失败', error: error.message });
  }
});

// 创建课件
router.post('/', (req, res) => {
  try {
    const db = loadDB();
    const courseware = {
      id: uuidv4(),
      ...req.body,
      creator_id: req.user.id,
      created_at: new Date().toISOString()
    };
    db.courseware.push(courseware);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: courseware });
  } catch (error) {
    res.status(500).json({ message: '创建失败', error: error.message });
  }
});

// 更新课件
router.put('/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.courseware.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '课件不存在' });
    db.courseware[index] = { ...db.courseware[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.courseware[index] });
  } catch (error) {
    res.status(500).json({ message: '更新失败', error: error.message });
  }
});

// 删除课件
router.delete('/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.courseware.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '课件不存在' });
    db.courseware.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) {
    res.status(500).json({ message: '删除失败', error: error.message });
  }
});

// 审核课件
router.post('/:id/audit', (req, res) => {
  try {
    const { status } = req.body;
    const db = loadDB();
    const index = db.courseware.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '课件不存在' });
    db.courseware[index].status = status;
    db.courseware[index].audited_at = new Date().toISOString();
    saveDB(db);
    res.json({ code: 200, message: '审核成功' });
  } catch (error) {
    res.status(500).json({ message: '审核失败', error: error.message });
  }
});

// 获取课件分类列表
router.get('/categories', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.courseware_categories || [] });
  } catch (error) {
    res.status(500).json({ message: '获取分类失败', error: error.message });
  }
});

// 创建课件分类
router.post('/categories', (req, res) => {
  try {
    const db = loadDB();
    if (!db.courseware_categories) db.courseware_categories = [];
    const category = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.courseware_categories.push(category);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: category });
  } catch (error) {
    res.status(500).json({ message: '创建失败', error: error.message });
  }
});

// 更新课件分类
router.put('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.courseware_categories) db.courseware_categories = [];
    const index = db.courseware_categories.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '分类不存在' });
    db.courseware_categories[index] = { ...db.courseware_categories[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.courseware_categories[index] });
  } catch (error) {
    res.status(500).json({ message: '更新失败', error: error.message });
  }
});

// 删除课件分类
router.delete('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.courseware_categories) db.courseware_categories = [];
    const index = db.courseware_categories.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '分类不存在' });
    db.courseware_categories.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) {
    res.status(500).json({ message: '删除失败', error: error.message });
  }
});

module.exports = router;
