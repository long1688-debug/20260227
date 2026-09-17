const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');

// 获取录制任务列表
router.get('/tasks', (req, res) => {
  try {
    const db = loadDB();
    const { page = 1, pageSize = 20 } = req.query;
    const total = db.recording_tasks.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);
    res.json({ code: 200, data: { list: db.recording_tasks.slice(start, end), total, page: parseInt(page), pageSize: parseInt(pageSize) } });
  } catch (error) { res.status(500).json({ message: '获取录制任务失败', error: error.message }); }
});

// 创建录制任务
router.post('/tasks', (req, res) => {
  try {
    const db = loadDB();
    const task = { id: uuidv4(), ...req.body, status: 'pending', file_size: '0MB', created_at: new Date().toISOString() };
    db.recording_tasks.push(task);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: task });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});

// 更新录制任务
router.put('/tasks/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.recording_tasks.findIndex(t => t.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '任务不存在' });
    db.recording_tasks[index] = { ...db.recording_tasks[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.recording_tasks[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 删除录制任务
router.delete('/tasks/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.recording_tasks.findIndex(t => t.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '任务不存在' });
    db.recording_tasks.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 开始录制
router.post('/tasks/:id/start', (req, res) => {
  try {
    const db = loadDB();
    const index = db.recording_tasks.findIndex(t => t.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '任务不存在' });
    db.recording_tasks[index].status = 'recording';
    db.recording_tasks[index].start_time = new Date().toISOString();
    saveDB(db);
    res.json({ code: 200, message: '开始录制成功' });
  } catch (error) { res.status(500).json({ message: '开始录制失败', error: error.message }); }
});

// 获取录制计划
router.get('/schedule', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.recording_schedules || [] });
  } catch (error) { res.status(500).json({ message: '获取录制计划失败', error: error.message }); }
});

// 创建录制计划
router.post('/schedule', (req, res) => {
  try {
    const db = loadDB();
    if (!db.recording_schedules) db.recording_schedules = [];
    const schedule = { id: uuidv4(), ...req.body, created_at: new Date().toISOString() };
    db.recording_schedules.push(schedule);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: schedule });
  } catch (error) { res.status(500).json({ message: '创建失败', error: error.message }); }
});

// 更新录制计划
router.put('/schedule/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.recording_schedules) db.recording_schedules = [];
    const index = db.recording_schedules.findIndex(s => s.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '计划不存在' });
    db.recording_schedules[index] = { ...db.recording_schedules[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.recording_schedules[index] });
  } catch (error) { res.status(500).json({ message: '更新失败', error: error.message }); }
});

// 删除录制计划
router.delete('/schedule/:id', (req, res) => {
  try {
    const db = loadDB();
    if (!db.recording_schedules) db.recording_schedules = [];
    const index = db.recording_schedules.findIndex(s => s.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '计划不存在' });
    db.recording_schedules.splice(index, 1);
    saveDB(db);
    res.json({ code: 200, message: '删除成功' });
  } catch (error) { res.status(500).json({ message: '删除失败', error: error.message }); }
});

// 录制监控
router.get('/monitor', (req, res) => {
  try {
    const db = loadDB();
    const tasks = db.recording_tasks || [];
    const recording = tasks.filter(t => t.status === 'recording');
    res.json({
      code: 200,
      data: {
        list: tasks.map(t => ({ ...t, duration: '01:30:00', file_size: '2.5GB', disk_usage: '45%' })),
        stats: {
          recording: recording.length,
          todayCompleted: tasks.filter(t => t.status === 'completed').length,
          totalDuration: 120,
          errors: tasks.filter(t => t.status === 'error').length
        }
      }
    });
  } catch (error) { res.status(500).json({ message: '获取录制监控数据失败', error: error.message }); }
});

module.exports = router;
