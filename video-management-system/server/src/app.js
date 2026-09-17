const express = require('express');
const cors = require('cors');
const path = require('path');
const fs = require('fs');
const { initDB } = require('./database');
const { authMiddleware } = require('./middleware/auth');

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
  origin: ['http://localhost:5173', 'http://localhost:5174', 'http://localhost:8080'],
  credentials: true
}));
app.use(express.json());
app.use(express.urlencoded({ extended: true }));

// 静态文件服务
app.use('/uploads', express.static(path.join(__dirname, '../uploads')));
app.use('/public', express.static(path.join(__dirname, '../public')));

// 初始化数据库
initDB();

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
