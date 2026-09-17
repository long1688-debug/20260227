const express = require('express');
const router = express.Router();
const multer = require('multer');
const path = require('path');
const fs = require('fs');
const { loadDB, saveDB, uuidv4 } = require('../database');

const uploadDir = path.join(__dirname, '..', '..', 'uploads');
if (!fs.existsSync(uploadDir)) {
  fs.mkdirSync(uploadDir, { recursive: true });
}

const storage = multer.diskStorage({
  destination: (req, file, cb) => {
    cb(null, uploadDir);
  },
  filename: (req, file, cb) => {
    const uniqueName = `${Date.now()}-${Math.round(Math.random() * 1E9)}${path.extname(file.originalname)}`;
    cb(null, uniqueName);
  }
});

const upload = multer({ storage });

// 获取媒体资源列表
router.get('/resources', (req, res) => {
  try {
    const db = loadDB();
    let resources = db.media_resources;

    const { keyword, status, page = 1, pageSize = 20 } = req.query;

    if (keyword) {
      resources = resources.filter(r =>
        r.title && r.title.toLowerCase().includes(keyword.toLowerCase())
      );
    }

    if (status) {
      resources = resources.filter(r => r.status === status);
    }

    const total = resources.length;
    const start = (page - 1) * pageSize;
    const end = start + parseInt(pageSize);
    const list = resources.slice(start, end);

    res.json({
      code: 200,
      data: {
        list,
        total,
        page: parseInt(page),
        pageSize: parseInt(pageSize)
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取媒体资源失败', error: error.message });
  }
});

// 上传媒体资源
router.post('/resources/upload', upload.single('file'), (req, res) => {
  try {
    if (!req.file) {
      return res.status(400).json({ message: '请选择文件' });
    }

    const { title, description } = req.body;
    const db = loadDB();

    const resource = {
      id: uuidv4(),
      title: title || req.file.originalname,
      description: description || '',
      file_path: req.file.path,
      file_name: req.file.originalname,
      file_type: path.extname(req.file.originalname).substring(1),
      file_size: req.file.size,
      status: 'pending',
      creator_id: req.user.id,
      creator_name: req.user.username,
      created_at: new Date().toISOString()
    };

    db.media_resources.push(resource);
    saveDB(db);

    res.json({
      code: 200,
      message: '上传成功',
      data: resource
    });
  } catch (error) {
    res.status(500).json({ message: '上传失败', error: error.message });
  }
});

// 获取单个媒体资源
router.get('/resources/:id', (req, res) => {
  try {
    const db = loadDB();
    const resource = db.media_resources.find(r => r.id === req.params.id);

    if (!resource) {
      return res.status(404).json({ message: '资源不存在' });
    }

    res.json({
      code: 200,
      data: resource
    });
  } catch (error) {
    res.status(500).json({ message: '获取资源失败', error: error.message });
  }
});

// 更新媒体资源
router.put('/resources/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.media_resources.findIndex(r => r.id === req.params.id);

    if (index === -1) {
      return res.status(404).json({ message: '资源不存在' });
    }

    db.media_resources[index] = {
      ...db.media_resources[index],
      ...req.body,
      updated_at: new Date().toISOString()
    };

    saveDB(db);

    res.json({
      code: 200,
      message: '更新成功',
      data: db.media_resources[index]
    });
  } catch (error) {
    res.status(500).json({ message: '更新失败', error: error.message });
  }
});

// 删除媒体资源
router.delete('/resources/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.media_resources.findIndex(r => r.id === req.params.id);

    if (index === -1) {
      return res.status(404).json({ message: '资源不存在' });
    }

    const resource = db.media_resources[index];

    if (fs.existsSync(resource.file_path)) {
      fs.unlinkSync(resource.file_path);
    }

    db.media_resources.splice(index, 1);
    saveDB(db);

    res.json({
      code: 200,
      message: '删除成功'
    });
  } catch (error) {
    res.status(500).json({ message: '删除失败', error: error.message });
  }
});

// 审核媒体资源
router.post('/resources/:id/audit', (req, res) => {
  try {
    const { status } = req.body;
    const db = loadDB();
    const index = db.media_resources.findIndex(r => r.id === req.params.id);

    if (index === -1) {
      return res.status(404).json({ message: '资源不存在' });
    }

    db.media_resources[index].status = status;
    db.media_resources[index].auditor_id = req.user.id;
    db.media_resources[index].audited_at = new Date().toISOString();

    saveDB(db);

    res.json({
      code: 200,
      message: '审核成功',
      data: db.media_resources[index]
    });
  } catch (error) {
    res.status(500).json({ message: '审核失败', error: error.message });
  }
});

// 获取分类列表
router.get('/categories', (req, res) => {
  try {
    const db = loadDB();
    res.json({
      code: 200,
      data: db.media_categories
    });
  } catch (error) {
    res.status(500).json({ message: '获取分类失败', error: error.message });
  }
});

// 创建分类
router.post('/categories', (req, res) => {
  try {
    const db = loadDB();
    const category = {
      id: uuidv4(),
      ...req.body,
      created_at: new Date().toISOString()
    };
    db.media_categories.push(category);
    saveDB(db);
    res.json({ code: 200, message: '创建成功', data: category });
  } catch (error) {
    res.status(500).json({ message: '创建失败', error: error.message });
  }
});

// 更新分类
router.put('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.media_categories.findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '分类不存在' });
    db.media_categories[index] = { ...db.media_categories[index], ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '更新成功', data: db.media_categories[index] });
  } catch (error) {
    res.status(500).json({ message: '更新失败', error: error.message });
  }
});

// 删除分类
router.delete('/categories/:id', (req, res) => {
  try {
    const db = loadDB();
    const index = db.media_categories.findIndex(c => c.id === req.params.id);

    if (index === -1) {
      return res.status(404).json({ message: '分类不存在' });
    }

    db.media_categories.splice(index, 1);
    saveDB(db);

    res.json({
      code: 200,
      message: '删除成功'
    });
  } catch (error) {
    res.status(500).json({ message: '删除失败', error: error.message });
  }
});

// 转码监控
router.get('/transcode-monitor', (req, res) => {
  try {
    const db = loadDB();
    const resources = db.media_resources || [];
    const transcoding = resources.filter(r => r.transcode_status === 'transcoding' || r.status === 'transcoding');
    res.json({
      code: 200,
      data: {
        list: resources.map(r => ({
          id: r.id,
          title: r.title,
          status: r.transcode_status || 'pending',
          progress: r.transcode_progress || 0,
          file_type: r.file_type,
          created_at: r.created_at
        })),
        stats: {
          total: resources.length,
          transcoding: transcoding.length,
          completed: resources.filter(r => r.transcode_status === 'completed').length,
          failed: resources.filter(r => r.transcode_status === 'failed').length
        }
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取转码监控数据失败', error: error.message });
  }
});

// 上传监控
router.get('/upload-monitor', (req, res) => {
  try {
    const db = loadDB();
    const resources = db.media_resources || [];
    res.json({
      code: 200,
      data: {
        list: resources.map(r => ({
          id: r.id,
          title: r.title,
          status: r.upload_status || 'completed',
          progress: r.upload_progress || 100,
          file_size: r.file_size,
          creator_name: r.creator_name,
          created_at: r.created_at
        })),
        stats: {
          total: resources.length,
          uploading: resources.filter(r => r.upload_status === 'uploading').length,
          completed: resources.filter(r => r.upload_status === 'completed' || !r.upload_status).length,
          failed: resources.filter(r => r.upload_status === 'failed').length
        }
      }
    });
  } catch (error) {
    res.status(500).json({ message: '获取上传监控数据失败', error: error.message });
  }
});

module.exports = router;
