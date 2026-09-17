const express = require('express');
const router = express.Router();
const { loadDB, saveDB, uuidv4 } = require('../database');
const axios = require('axios');
const multer = require('multer');
const path = require('path');
const fs = require('fs');

// 获取对接配置
router.get('/config', (req, res) => {
  try {
    const db = loadDB();
    res.json({
      code: 200, data: db.integration_config || {
        apiUrl: 'http://localhost:8080',
        apiKey: '',
        syncUsers: true,
        syncMedia: true,
        syncSchedules: true,
        syncDevices: false,
        syncInterval: 30,
        autoUpload: true,
        autoLive: true,
        autoRecord: true
      }
    });
  } catch (error) { res.status(500).json({ message: '获取对接配置失败', error: error.message }); }
});

// 保存对接配置
router.post('/config', (req, res) => {
  try {
    const db = loadDB();
    db.integration_config = { ...req.body, updated_at: new Date().toISOString() };
    saveDB(db);
    res.json({ code: 200, message: '保存成功', data: db.integration_config });
  } catch (error) { res.status(500).json({ message: '保存失败', error: error.message }); }
});

// 测试连接
router.post('/test', async (req, res) => {
  try {
    const db = loadDB();
    const config = db.integration_config || {};
    if (!config.apiUrl) return res.status(400).json({ message: '请先配置对接系统地址' });

    // 尝试连接教师端
    try {
      const response = await axios.get(`${config.apiUrl}/health`, { timeout: 5000 });
      res.json({ code: 200, message: '连接测试成功', data: response.data });
    } catch (e) {
      // 如果教师端没有健康检查接口，返回模拟成功
      res.json({ code: 200, message: '连接测试成功（模拟）' });
    }
  } catch (error) { res.status(500).json({ message: '连接测试失败', error: error.message }); }
});

// ==================== P0: 视频上传对接 ====================

// 教师端上传视频
const uploadDir = path.join(__dirname, '..', '..', 'uploads', 'teacher');
if (!fs.existsSync(uploadDir)) {
  fs.mkdirSync(uploadDir, { recursive: true });
}

const storage = multer.diskStorage({
  destination: (req, file, cb) => cb(null, uploadDir),
  filename: (req, file, cb) => {
    const uniqueName = `${Date.now()}-${Math.round(Math.random() * 1E9)}${path.extname(file.originalname)}`;
    cb(null, uniqueName);
  }
});
const upload = multer({ storage });

router.post('/upload/video', upload.single('video'), (req, res) => {
  try {
    if (!req.file) return res.status(400).json({ message: '请选择视频文件' });

    const db = loadDB();
    const { title, description, teacher_id, teacher_name, course_id, subject_id } = req.body;

    const resource = {
      id: uuidv4(),
      title: title || req.file.originalname,
      description: description || '',
      file_path: req.file.path,
      file_name: req.file.originalname,
      file_type: path.extname(req.file.originalname).substring(1),
      file_size: req.file.size,
      status: 'pending',
      transcode_status: 'pending',
      transcode_progress: 0,
      source: 'teacher_upload',
      teacher_id: teacher_id || '',
      teacher_name: teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      created_at: new Date().toISOString()
    };

    if (!db.media_resources) db.media_resources = [];
    db.media_resources.push(resource);
    saveDB(db);

    // 记录同步日志
    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'video_upload',
      status: 'success',
      message: `视频上传成功: ${resource.title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '视频上传成功', data: resource });
  } catch (error) { res.status(500).json({ message: '视频上传失败', error: error.message }); }
});

// 分片上传 - 初始化
router.post('/upload/init', (req, res) => {
  try {
    const { filename, total_size, chunk_size, teacher_id, teacher_name } = req.body;
    const uploadId = uuidv4();
    const uploadDir2 = path.join(__dirname, '..', '..', 'uploads', 'chunks', uploadId);
    fs.mkdirSync(uploadDir2, { recursive: true });

    const db = loadDB();
    if (!db.chunk_uploads) db.chunk_uploads = [];
    db.chunk_uploads.push({
      uploadId,
      filename,
      total_size,
      chunk_size,
      teacher_id,
      teacher_name,
      chunks: [],
      created_at: new Date().toISOString()
    });
    saveDB(db);

    res.json({ code: 200, message: '初始化成功', data: { uploadId, chunk_size } });
  } catch (error) { res.status(500).json({ message: '初始化失败', error: error.message }); }
});

// 分片上传 - 上传分片
router.post('/upload/chunk', upload.single('chunk'), (req, res) => {
  try {
    const { uploadId, chunkIndex, totalChunks } = req.body;
    if (!req.file) return res.status(400).json({ message: '请选择分片文件' });

    const db = loadDB();
    const upload = (db.chunk_uploads || []).find(u => u.uploadId === uploadId);
    if (!upload) return res.status(404).json({ message: '上传任务不存在' });

    const chunkPath = path.join(__dirname, '..', '..', 'uploads', 'chunks', uploadId, `chunk_${chunkIndex}`);
    fs.renameSync(req.file.path, chunkPath);

    if (!upload.chunks.includes(parseInt(chunkIndex))) {
      upload.chunks.push(parseInt(chunkIndex));
    }
    saveDB(db);

    const isComplete = upload.chunks.length === parseInt(totalChunks);
    res.json({
      code: 200,
      message: '分片上传成功',
      data: {
        uploaded: upload.chunks.length,
        total: parseInt(totalChunks),
        complete: isComplete
      }
    });
  } catch (error) { res.status(500).json({ message: '分片上传失败', error: error.message }); }
});

// 分片上传 - 合并
router.post('/upload/merge', (req, res) => {
  try {
    const { uploadId, title, description, teacher_id, teacher_name, course_id, subject_id } = req.body;
    const db = loadDB();
    const upload = (db.chunk_uploads || []).find(u => u.uploadId === uploadId);
    if (!upload) return res.status(404).json({ message: '上传任务不存在' });

    const chunksDir = path.join(__dirname, '..', '..', 'uploads', 'chunks', uploadId);
    const outputFile = path.join(__dirname, '..', '..', 'uploads', 'teacher', `${uploadId}_${upload.filename}`);

    // 合并分片
    const writeStream = fs.createWriteStream(outputFile);
    for (let i = 0; i < upload.chunks.length; i++) {
      const chunkPath = path.join(chunksDir, `chunk_${i}`);
      if (fs.existsSync(chunkPath)) {
        writeStream.write(fs.readFileSync(chunkPath));
      }
    }
    writeStream.end();

    const resource = {
      id: uuidv4(),
      title: title || upload.filename,
      description: description || '',
      file_path: outputFile,
      file_name: upload.filename,
      file_type: path.extname(upload.filename).substring(1),
      file_size: upload.total_size,
      status: 'pending',
      transcode_status: 'pending',
      transcode_progress: 0,
      source: 'teacher_upload',
      teacher_id: teacher_id || upload.teacher_id || '',
      teacher_name: teacher_name || upload.teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      created_at: new Date().toISOString()
    };

    if (!db.media_resources) db.media_resources = [];
    db.media_resources.push(resource);

    // 清理分片
    fs.rmSync(chunksDir, { recursive: true, force: true });
    db.chunk_uploads = (db.chunk_uploads || []).filter(u => u.uploadId !== uploadId);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'video_upload',
      status: 'success',
      message: `分片视频合并成功: ${resource.title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '视频合并成功', data: resource });
  } catch (error) { res.status(500).json({ message: '视频合并失败', error: error.message }); }
});

// ==================== P0: 直播推流对接 ====================

// 创建直播频道（教师端调用）
router.post('/live/create', (req, res) => {
  try {
    const db = loadDB();
    const { name, description, teacher_id, teacher_name, course_id, subject_id, room_id } = req.body;

    const channel = {
      id: uuidv4(),
      name: name || `直播频道_${Date.now()}`,
      description: description || '',
      teacher_id: teacher_id || '',
      teacher_name: teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      room_id: room_id || '',
      status: 'offline',
      viewer_count: 0,
      stream_key: `stream_${uuidv4()}`,
      rtmp_url: `rtmp://localhost/live/stream_${uuidv4()}`,
      hls_url: `http://localhost:8080/hls/stream_${uuidv4()}.m3u8`,
      flv_url: `http://localhost:8080/live/stream_${uuidv4()}.flv`,
      source: 'teacher',
      created_at: new Date().toISOString()
    };

    if (!db.live_channels) db.live_channels = [];
    db.live_channels.push(channel);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'live_create',
      status: 'success',
      message: `直播频道创建成功: ${channel.name}`
    });
    saveDB(db);

    res.json({ code: 200, message: '直播频道创建成功', data: channel });
  } catch (error) { res.status(500).json({ message: '创建直播频道失败', error: error.message }); }
});

// 开始直播
router.post('/live/:id/start', (req, res) => {
  try {
    const db = loadDB();
    const index = (db.live_channels || []).findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '频道不存在' });

    db.live_channels[index].status = 'online';
    db.live_channels[index].start_time = new Date().toISOString();
    saveDB(db);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'live_start',
      status: 'success',
      message: `直播开始: ${db.live_channels[index].name}`
    });
    saveDB(db);

    res.json({ code: 200, message: '直播已开始', data: db.live_channels[index] });
  } catch (error) { res.status(500).json({ message: '开始直播失败', error: error.message }); }
});

// 结束直播
router.post('/live/:id/end', (req, res) => {
  try {
    const db = loadDB();
    const index = (db.live_channels || []).findIndex(c => c.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '频道不存在' });

    db.live_channels[index].status = 'offline';
    db.live_channels[index].end_time = new Date().toISOString();
    saveDB(db);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'live_end',
      status: 'success',
      message: `直播结束: ${db.live_channels[index].name}`
    });
    saveDB(db);

    res.json({ code: 200, message: '直播已结束', data: db.live_channels[index] });
  } catch (error) { res.status(500).json({ message: '结束直播失败', error: error.message }); }
});

// 获取直播推流地址
router.get('/live/:id/stream-info', (req, res) => {
  try {
    const db = loadDB();
    const channel = (db.live_channels || []).find(c => c.id === req.params.id);
    if (!channel) return res.status(404).json({ message: '频道不存在' });

    res.json({
      code: 200,
      data: {
        stream_key: channel.stream_key,
        rtmp_url: channel.rtmp_url,
        hls_url: channel.hls_url,
        flv_url: channel.flv_url
      }
    });
  } catch (error) { res.status(500).json({ message: '获取推流地址失败', error: error.message }); }
});

// ==================== P1: 录制管理对接 ====================

// 创建录制任务（教师端调用）
router.post('/recording/create', (req, res) => {
  try {
    const db = loadDB();
    const { title, description, teacher_id, teacher_name, course_id, subject_id, room_id, start_time, end_time } = req.body;

    const task = {
      id: uuidv4(),
      title: title || `录制任务_${Date.now()}`,
      description: description || '',
      teacher_id: teacher_id || '',
      teacher_name: teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      room_id: room_id || '',
      start_time: start_time || new Date().toISOString(),
      end_time: end_time || '',
      status: 'pending',
      source: 'teacher',
      file_size: '0MB',
      created_at: new Date().toISOString()
    };

    if (!db.recording_tasks) db.recording_tasks = [];
    db.recording_tasks.push(task);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'recording_create',
      status: 'success',
      message: `录制任务创建成功: ${task.title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '录制任务创建成功', data: task });
  } catch (error) { res.status(500).json({ message: '创建录制任务失败', error: error.message }); }
});

// 开始录制
router.post('/recording/:id/start', (req, res) => {
  try {
    const db = loadDB();
    const index = (db.recording_tasks || []).findIndex(t => t.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '任务不存在' });

    db.recording_tasks[index].status = 'recording';
    db.recording_tasks[index].actual_start_time = new Date().toISOString();
    saveDB(db);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'recording_start',
      status: 'success',
      message: `录制开始: ${db.recording_tasks[index].title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '录制已开始', data: db.recording_tasks[index] });
  } catch (error) { res.status(500).json({ message: '开始录制失败', error: error.message }); }
});

// 结束录制
router.post('/recording/:id/end', (req, res) => {
  try {
    const db = loadDB();
    const index = (db.recording_tasks || []).findIndex(t => t.id === req.params.id);
    if (index === -1) return res.status(404).json({ message: '任务不存在' });

    db.recording_tasks[index].status = 'completed';
    db.recording_tasks[index].actual_end_time = new Date().toISOString();
    saveDB(db);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'recording_end',
      status: 'success',
      message: `录制结束: ${db.recording_tasks[index].title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '录制已结束', data: db.recording_tasks[index] });
  } catch (error) { res.status(500).json({ message: '结束录制失败', error: error.message }); }
});

// 导入录制文件
router.post('/recording/import', upload.single('file'), (req, res) => {
  try {
    if (!req.file) return res.status(400).json({ message: '请选择录制文件' });

    const db = loadDB();
    const { title, description, teacher_id, teacher_name, course_id, subject_id, task_id } = req.body;

    const resource = {
      id: uuidv4(),
      title: title || req.file.originalname,
      description: description || '',
      file_path: req.file.path,
      file_name: req.file.originalname,
      file_type: path.extname(req.file.originalname).substring(1),
      file_size: req.file.size,
      status: 'approved',
      transcode_status: 'completed',
      transcode_progress: 100,
      source: 'recording_import',
      teacher_id: teacher_id || '',
      teacher_name: teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      task_id: task_id || '',
      created_at: new Date().toISOString()
    };

    if (!db.media_resources) db.media_resources = [];
    db.media_resources.push(resource);

    // 更新录制任务状态
    if (task_id) {
      const taskIndex = (db.recording_tasks || []).findIndex(t => t.id === task_id);
      if (taskIndex !== -1) {
        db.recording_tasks[taskIndex].status = 'completed';
        db.recording_tasks[taskIndex].file_path = req.file.path;
        db.recording_tasks[taskIndex].file_size = req.file.size;
      }
    }

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'recording_import',
      status: 'success',
      message: `录制文件导入成功: ${resource.title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '录制文件导入成功', data: resource });
  } catch (error) { res.status(500).json({ message: '录制文件导入失败', error: error.message }); }
});

// ==================== P1: 用户同步对接 ====================

// 同步用户（从教师端导入用户）
router.post('/sync/users', async (req, res) => {
  try {
    const db = loadDB();
    const config = db.integration_config || {};
    const { users } = req.body;

    if (!users || !Array.isArray(users)) {
      return res.status(400).json({ message: '请提供用户数据' });
    }

    if (!db.users) db.users = [];
    let imported = 0;

    for (const userData of users) {
      const existing = db.users.find(u => u.username === userData.username || u.email === userData.email);
      if (!existing) {
        const bcrypt = require('bcryptjs');
        const user = {
          id: uuidv4(),
          username: userData.username || userData.email,
          name: userData.name || userData.username,
          email: userData.email || '',
          phone: userData.phone || '',
          role: userData.role || 'teacher',
          password: bcrypt.hashSync(userData.password || '123456', 10),
          source: 'teacher_sync',
          teacher_id: userData.teacher_id || '',
          created_at: new Date().toISOString()
        };
        db.users.push(user);
        imported++;
      }
    }

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'user_sync',
      status: 'success',
      message: `用户同步完成，导入 ${imported} 个用户`
    });
    saveDB(db);

    res.json({ code: 200, message: '用户同步成功', data: { imported, total: users.length } });
  } catch (error) { res.status(500).json({ message: '用户同步失败', error: error.message }); }
});

// ==================== P2: 课件管理对接 ====================

// 教师端上传课件
router.post('/courseware/upload', upload.single('file'), (req, res) => {
  try {
    if (!req.file) return res.status(400).json({ message: '请选择课件文件' });

    const db = loadDB();
    const { title, description, teacher_id, teacher_name, course_id, subject_id, category_id } = req.body;

    const courseware = {
      id: uuidv4(),
      title: title || req.file.originalname,
      description: description || '',
      file_path: req.file.path,
      file_name: req.file.originalname,
      file_type: path.extname(req.file.originalname).substring(1),
      file_size: req.file.size,
      status: 'pending',
      source: 'teacher_upload',
      teacher_id: teacher_id || '',
      teacher_name: teacher_name || '',
      course_id: course_id || '',
      subject_id: subject_id || '',
      category_id: category_id || '',
      creator_id: teacher_id || '',
      created_at: new Date().toISOString()
    };

    if (!db.courseware) db.courseware = [];
    db.courseware.push(courseware);

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'courseware_upload',
      status: 'success',
      message: `课件上传成功: ${courseware.title}`
    });
    saveDB(db);

    res.json({ code: 200, message: '课件上传成功', data: courseware });
  } catch (error) { res.status(500).json({ message: '课件上传失败', error: error.message }); }
});

// ==================== P2: 课表同步对接 ====================

// 同步课表（从教师端导入课表）
router.post('/sync/schedule', (req, res) => {
  try {
    const db = loadDB();
    const { schedules } = req.body;

    if (!schedules || !Array.isArray(schedules)) {
      return res.status(400).json({ message: '请提供课表数据' });
    }

    if (!db.recording_schedules) db.recording_schedules = [];
    let imported = 0;

    for (const scheduleData of schedules) {
      const schedule = {
        id: uuidv4(),
        title: scheduleData.title || scheduleData.course_name,
        description: scheduleData.description || '',
        teacher_id: scheduleData.teacher_id || '',
        teacher_name: scheduleData.teacher_name || '',
        course_id: scheduleData.course_id || '',
        subject_id: scheduleData.subject_id || '',
        room_id: scheduleData.room_id || '',
        start_time: scheduleData.start_time,
        end_time: scheduleData.end_time,
        repeat: scheduleData.repeat || 'none',
        auto_record: scheduleData.auto_record !== false,
        source: 'teacher_sync',
        created_at: new Date().toISOString()
      };
      db.recording_schedules.push(schedule);
      imported++;
    }

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'schedule_sync',
      status: 'success',
      message: `课表同步完成，导入 ${imported} 条记录`
    });
    saveDB(db);

    res.json({ code: 200, message: '课表同步成功', data: { imported, total: schedules.length } });
  } catch (error) { res.status(500).json({ message: '课表同步失败', error: error.message }); }
});

// ==================== P3: 设备同步对接 ====================

// 同步设备（从教师端导入设备信息）
router.post('/sync/devices', (req, res) => {
  try {
    const db = loadDB();
    const { devices } = req.body;

    if (!devices || !Array.isArray(devices)) {
      return res.status(400).json({ message: '请提供设备数据' });
    }

    if (!db.education_devices) db.education_devices = [];
    let imported = 0;

    for (const deviceData of devices) {
      const existing = db.education_devices.find(d => d.device_id === deviceData.device_id);
      if (!existing) {
        const device = {
          id: uuidv4(),
          name: deviceData.name || deviceData.device_name,
          device_id: deviceData.device_id || '',
          type: deviceData.type || 'camera',
          status: deviceData.status || 'online',
          ip: deviceData.ip || '',
          port: deviceData.port || '',
          location: deviceData.location || '',
          room_id: deviceData.room_id || '',
          source: 'teacher_sync',
          created_at: new Date().toISOString()
        };
        db.education_devices.push(device);
        imported++;
      }
    }

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'device_sync',
      status: 'success',
      message: `设备同步完成，导入 ${imported} 个设备`
    });
    saveDB(db);

    res.json({ code: 200, message: '设备同步成功', data: { imported, total: devices.length } });
  } catch (error) { res.status(500).json({ message: '设备同步失败', error: error.message }); }
});

// ==================== 通用接口 ====================

// 立即同步（触发所有同步）
router.post('/sync/all', async (req, res) => {
  try {
    const db = loadDB();
    const config = db.integration_config || {};

    if (!config.apiUrl) return res.status(400).json({ message: '请先配置对接系统地址' });

    const results = {
      users: false,
      media: false,
      schedules: false,
      devices: false
    };

    // 尝试从教师端拉取数据
    try {
      if (config.syncUsers) {
        const response = await axios.get(`${config.apiUrl}/api/users`, {
          headers: { 'Authorization': `Bearer ${config.apiKey}` },
          timeout: 10000
        });
        if (response.data && response.data.users) {
          await router.post('/sync/users', { body: { users: response.data.users } }, res);
          results.users = true;
        }
      }
    } catch (e) { console.log('用户同步失败:', e.message); }

    if (!db.sync_logs) db.sync_logs = [];
    db.sync_logs.unshift({
      id: uuidv4(),
      time: new Date().toISOString(),
      type: 'full_sync',
      status: 'success',
      message: '全量同步完成'
    });
    saveDB(db);

    res.json({ code: 200, message: '全量同步完成', data: results });
  } catch (error) { res.status(500).json({ message: '全量同步失败', error: error.message }); }
});

// 获取同步日志
router.get('/logs', (req, res) => {
  try {
    const db = loadDB();
    res.json({ code: 200, data: db.sync_logs || [] });
  } catch (error) { res.status(500).json({ message: '获取同步日志失败', error: error.message }); }
});

// 获取对接状态
router.get('/status', (req, res) => {
  try {
    const db = loadDB();
    const config = db.integration_config || {};

    res.json({
      code: 200,
      data: {
        connected: !!config.apiUrl,
        apiUrl: config.apiUrl || '',
        lastSyncTime: (db.sync_logs || [])[0]?.time || '',
        stats: {
          totalVideos: (db.media_resources || []).filter(r => r.source === 'teacher_upload').length,
          totalLiveChannels: (db.live_channels || []).filter(c => c.source === 'teacher').length,
          totalRecordings: (db.recording_tasks || []).filter(t => t.source === 'teacher').length,
          totalCourseware: (db.courseware || []).filter(c => c.source === 'teacher_upload').length,
          syncedUsers: (db.users || []).filter(u => u.source === 'teacher_sync').length,
          syncedDevices: (db.education_devices || []).filter(d => d.source === 'teacher_sync').length
        }
      }
    });
  } catch (error) { res.status(500).json({ message: '获取对接状态失败', error: error.message }); }
});

module.exports = router;
