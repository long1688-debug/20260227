const express = require('express');
const cors = require('cors');
const path = require('path');
const fs = require('fs');
const { initDB } = require('./database');
const { authMiddleware } = require('./middleware/auth');
const { getTrialStatus, licenseLimitMiddleware, activateLicense } = require('./middleware/licenseLimit');

// 导入路由
const authRoutes = require('./routes/auth');
const mediaRoutes = require('./routes/media');
const coursewareRoutes = require('./routes/courseware');
const liveRoutes = require('./routes/live');
const recordingRoutes = require('./routes/recording');
const educationRoutes = require('./routes/education');
const systemRoutes = require('./routes/system');
const integrationRoutes = require('./routes/integration');

const app = express();
const PORT = process.env.PORT || 3000;

// 中间件
app.use(cors({
  origin: ['http://localhost:5173', 'http://localhost:5174', 'http://localhost:8080', 'http://localhost:1420', 'tauri://localhost'],
  credentials: true
}));
app.use(express.json());
app.use(express.urlencoded({ extended: true }));

// 静态文件服务
app.use('/uploads', express.static(path.join(__dirname, '../uploads')));
app.use('/public', express.static(path.join(__dirname, '../public')));

// 初始化数据库
initDB();

// 授权状态接口（放行）：前端倒计时与遮罩使用
app.get('/api/license/status', (req, res) => {
  res.json({ success: true, data: getTrialStatus() });
});

// 激活接口（放行）：校验授权服务器签发的码并写入本机激活状态
app.post('/api/license/activate', async (req, res) => {
  try {
    const { code, user_name } = req.body || {};
    if (!code || !String(code).trim()) {
      return res.status(400).json({ success: false, code: 'CODE_REQUIRED', message: '请填写授权码' });
    }
    const result = await activateLicense({
      code: String(code).trim(),
      user_name: user_name ? String(user_name).trim() : ''
    });
    res.json(result);
  } catch (e) {
    console.error('激活失败:', e.message);
    res.status(500).json({ success: false, code: 'ACTIVATE_FAILED', message: '激活失败，请稍后重试' });
  }
});

// 30 分钟使用限制：到期后所有业务接口 403 阻断（登录/授权状态接口放行）
app.use('/api', (req, res, next) => {
  const p = req.path;
  const isWhitelisted = p.startsWith('/auth') || p.startsWith('/license');
  if (isWhitelisted) return next();
  return licenseLimitMiddleware(req, res, next);
});

// 路由
app.use('/api/auth', authRoutes);
app.use('/api/media', authMiddleware, mediaRoutes);
app.use('/api/courseware', authMiddleware, coursewareRoutes);
app.use('/api/live', authMiddleware, liveRoutes);
app.use('/api/recording', authMiddleware, recordingRoutes);
app.use('/api/education', authMiddleware, educationRoutes);
app.use('/api/system', authMiddleware, systemRoutes);
app.use('/api/integration', authMiddleware, integrationRoutes);

// 健康检查
app.get('/health', (req, res) => {
  res.json({ status: 'ok', timestamp: new Date().toISOString() });
});

// 错误处理
app.use((err, req, res, next) => {
  console.error('Error:', err);
  res.status(err.status || 500).json({
    success: false,
    message: err.message || '服务器内部错误'
  });
});

app.listen(PORT, () => {
  console.log(`✓ 视频管理系统服务器已启动: http://localhost:${PORT}`);
  console.log(`✓ API文档: http://localhost:${PORT}/api/docs`);
});

module.exports = app;
