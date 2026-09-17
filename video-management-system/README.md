# 全媒体视频管理系统

独立的视频管理系统，通过API与现有教学系统打通。

## 系统架构

```
video-management-system/
├── server/                    # 后端服务 (Node.js + Express + SQLite)
│   ├── src/
│   │   ├── routes/           # API路由
│   │   ├── middleware/       # 中间件
│   │   ├── database.js       # 数据库初始化
│   │   └── app.js            # 应用入口
│   └── package.json
└── client/                    # 前端界面 (Vue 3 + Element Plus)
    ├── src/
    │   ├── views/            # 页面组件
    │   ├── api/              # API调用
    │   ├── stores/           # 状态管理
    │   └── router/           # 路由配置
    └── package.json
```

## 功能模块

### 1. 基础资源库
- 媒体资源管理（上传、编辑、删除、审核）
- 资源分类管理
- 转码监控
- 上传监控

### 2. 网络教学
- 课件管理
- 课件分类
- 课件审核与推荐

### 3. 直播管理
- 直播频道管理
- 频道分类
- 直播监控

### 4. 录播管理
- 录制任务管理
- 课表管理（创建、上课、下课）
- 录播监控

### 5. 教务管理
- 科目管理
- 年级管理
- 设备管理
- 教室管理
- 机构管理

### 6. 系统管理
- 用户管理
- 参数管理
- 产品信息

### 7. 系统对接
- 与现有教学系统API打通
- 用户同步
- 媒体资源同步
- 课表同步
- 设备同步
- 录制文件导入

## 快速开始

### 环境要求
- Node.js >= 16
- npm >= 8

### 安装依赖

```bash
# 安装后端依赖
cd server
npm install

# 安装前端依赖
cd ../client
npm install
```

### 启动服务

```bash
# 启动后端服务 (端口 3000)
cd server
npm run dev

# 启动前端开发服务器 (端口 5174)
cd client
npm run dev
```

### 访问系统
- 前端界面: http://localhost:5174
- 后端API: http://localhost:3000
- 健康检查: http://localhost:3000/health

### 默认账号
- 用户名: admin
- 密码: admin123

## API文档

### 认证API
- `POST /api/auth/login` - 用户登录
- `POST /api/auth/change-password` - 修改密码
- `GET /api/auth/me` - 获取当前用户信息

### 媒体资源API
- `GET /api/media/resources` - 获取媒体资源列表
- `POST /api/media/resources/upload` - 上传媒体文件
- `GET /api/media/resources/:id` - 获取单个媒体资源
- `PUT /api/media/resources/:id` - 更新媒体资源
- `DELETE /api/media/resources/:id` - 删除媒体资源
- `POST /api/media/resources/:id/audit` - 审核媒体资源

### 课件管理API
- `GET /api/courseware` - 获取课件列表
- `POST /api/courseware` - 创建课件
- `PUT /api/courseware/:id` - 更新课件
- `DELETE /api/courseware/:id` - 删除课件
- `POST /api/courseware/:id/audit` - 审核课件

### 直播管理API
- `GET /api/live/channels` - 获取直播频道列表
- `POST /api/live/channels` - 创建直播频道
- `PUT /api/live/channels/:id` - 更新直播频道
- `DELETE /api/live/channels/:id` - 删除直播频道

### 录播管理API
- `GET /api/recording/tasks` - 获取录制任务列表
- `POST /api/recording/tasks` - 创建录制任务
- `GET /api/recording/schedule` - 获取课表列表
- `POST /api/recording/schedule` - 创建课程
- `POST /api/recording/schedule/:id/start` - 上课
- `POST /api/recording/schedule/:id/end` - 下课

### 教务管理API
- `GET /api/education/subjects` - 获取科目列表
- `POST /api/education/subjects` - 创建科目
- `GET /api/education/grades` - 获取年级列表
- `GET /api/education/devices` - 获取设备列表
- `GET /api/education/rooms` - 获取教室列表
- `GET /api/education/organizations` - 获取机构列表

### 系统管理API
- `GET /api/system/users` - 获取用户列表
- `POST /api/system/users` - 创建用户
- `GET /api/system/params` - 获取系统参数
- `GET /api/system/product-info` - 获取产品信息

### 系统对接API
- `GET /api/integration/health-check` - 健康检查
- `POST /api/integration/sync/users` - 同步用户
- `POST /api/integration/sync/media` - 同步媒体资源
- `POST /api/integration/sync/schedule` - 同步课表
- `POST /api/integration/sync/devices` - 同步设备
- `POST /api/integration/import-recording` - 导入录制文件

## 与现有教学系统集成

### 配置教学系统API地址

在 `server/src/routes/integration.js` 中修改：

```javascript
const TEACHING_SYSTEM_API = process.env.TEACHING_SYSTEM_API || 'http://localhost:8080';
```

或通过环境变量设置：

```bash
export TEACHING_SYSTEM_API=http://your-teaching-system-api:8080
```

### 数据同步流程

1. **用户同步**: 从教学系统同步用户数据到视频管理系统
2. **媒体同步**: 将教学系统的录制文件导入到媒体资源库
3. **课表同步**: 同步教学系统的课表数据
4. **设备同步**: 同步教学系统的设备信息

## 数据库

使用 SQLite 数据库，数据文件位于 `server/data/video-management.db`

### 主要数据表
- `users` - 用户表
- `media_resources` - 媒体资源表
- `media_categories` - 媒体分类表
- `courseware` - 课件表
- `courseware_categories` - 课件分类表
- `live_channels` - 直播频道表
- `live_categories` - 直播分类表
- `recording_tasks` - 录制任务表
- `course_schedule` - 课表
- `subjects` - 科目表
- `grades` - 年级表
- `devices` - 设备表
- `rooms` - 教室表
- `organizations` - 机构表
- `system_params` - 系统参数表
- `transcode_tasks` - 转码任务表
- `upload_tasks` - 上传任务表

## 技术栈

### 后端
- Node.js
- Express.js
- SQLite (better-sqlite3)
- JWT (jsonwebtoken)
- Multer (文件上传)
- bcryptjs (密码加密)

### 前端
- Vue 3
- Vue Router
- Pinia (状态管理)
- Element Plus (UI组件库)
- Axios (HTTP客户端)
- Vite (构建工具)

## 开发计划

- [x] 基础项目结构
- [x] 用户认证系统
- [x] 媒体资源管理
- [x] 系统对接API
- [ ] 课件管理完整功能
- [ ] 直播管理完整功能
- [ ] 录播管理完整功能
- [ ] 教务管理完整功能
- [ ] 转码功能实现
- [ ] 水印功能
- [ ] AI智能分析集成
- [ ] 数据统计报表

## License

ISC
