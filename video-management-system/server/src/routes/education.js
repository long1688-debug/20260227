const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');

// 组织机构
router.get('/organizations', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.education_organizations || [] });
  } catch (error) { res.status(500).json({ message: '获取组织机构失败', error: error.message }); }
});
router.post('/organizations', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_organizations) db.education_organizations = [];
    const org = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.education_organizations.push(org);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: org });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});
router.put('/organizations/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_organizations) db.education_organizations = [];
    const index = db.education_organizations.findIndex(o => o.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '机构不存在' });
    db.education_organizations[index] = { ...db.education_organizations[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.education_organizations[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});
router.delete('/organizations/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_organizations) db.education_organizations = [];
    const index = db.education_organizations.findIndex(o => o.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '机构不存在' });
    db.education_organizations.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 年级
router.get('/grades', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.education_grades || [] });
  } catch (error) { res.status(500).json({ message: '获取年级失败', error: error.message }); }
});
router.post('/grades', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_grades) db.education_grades = [];
    const grade = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.education_grades.push(grade);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: grade });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});
router.put('/grades/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_grades) db.education_grades = [];
    const index = db.education_grades.findIndex(g => g.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '年级不存在' });
    db.education_grades[index] = { ...db.education_grades[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.education_grades[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});
router.delete('/grades/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_grades) db.education_grades = [];
    const index = db.education_grades.findIndex(g => g.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '年级不存在' });
    db.education_grades.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 科目
router.get('/subjects', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.education_subjects || [] });
  } catch (error) { res.status(500).json({ message: '获取科目失败', error: error.message }); }
});
router.post('/subjects', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_subjects) db.education_subjects = [];
    const subject = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.education_subjects.push(subject);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: subject });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});
router.put('/subjects/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_subjects) db.education_subjects = [];
    const index = db.education_subjects.findIndex(s => s.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '科目不存在' });
    db.education_subjects[index] = { ...db.education_subjects[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.education_subjects[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});
router.delete('/subjects/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_subjects) db.education_subjects = [];
    const index = db.education_subjects.findIndex(s => s.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '科目不存在' });
    db.education_subjects.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 教室
router.get('/rooms', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.education_rooms || [] });
  } catch (error) { res.status(500).json({ message: '获取教室失败', error: error.message }); }
});
router.post('/rooms', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_rooms) db.education_rooms = [];
    const room = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.education_rooms.push(room);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: room });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});
router.put('/rooms/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_rooms) db.education_rooms = [];
    const index = db.education_rooms.findIndex(r => r.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '教室不存在' });
    db.education_rooms[index] = { ...db.education_rooms[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.education_rooms[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});
router.delete('/rooms/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_rooms) db.education_rooms = [];
    const index = db.education_rooms.findIndex(r => r.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '教室不存在' });
    db.education_rooms.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 设备
router.get('/devices', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 20 } = req.query;
    const devices = db.education_devices || [];
    const total = devices.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);
    res.json({ code: 200, data: { list: devices.slice(start, end), total, page: parseInt(page), pageSize: parseInt(pageSize) } });
  } catch (error) { res.status(500).json({ message: '获取设备失败', error: error.message }); }
});
router.post('/devices', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_devices) db.education_devices = [];
    const device = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.education_devices.push(device);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: device });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});
router.put('/devices/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_devices) db.education_devices = [];
    const index = db.education_devices.findIndex(d => d.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '设备不存在' });
    db.education_devices[index] = { ...db.education_devices[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.education_devices[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});
router.delete('/devices/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.education_devices) db.education_devices = [];
    const index = db.education_devices.findIndex(d => d.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '设备不存在' });
    db.education_devices.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

module.exports = router;
