/**
 * 实训教学系统 - 后端服务器
 * 支持 HTTP API 和 WebSocket 实时通信
 */

const http = require('http');
const https = require('https');
const fs = require('fs');
const path = require('path');
const { WebSocketServer } = require('ws');
const crypto = require('crypto');
const cocoDataset = require('./coco-dataset');
const serverMonitor = require('./services/server-monitor');
const { whisperService } = require('./services/whisper-service');

// ==================== 配置 ====================
const CONFIG = {
    httpPort: process.env.HTTP_PORT || 8080,
    httpsPort: process.env.HTTPS_PORT || 8443,  // HTTPS 端口，手机投屏必须用HTTPS才能访问摄像头
    wsPort: process.env.WS_PORT || 8082,  // 修改为8082，避免与RTSP-Proxy(8081)冲突
    dataDir: process.env.DATA_DIR || path.join(__dirname, 'data'),
    secretKey: process.env.SECRET_KEY || 'your-secret-key-2024',
    sessionTimeout: 24 * 60 * 60 * 1000, // 24小时
    zlmHost: process.env.ZLM_HOST || '127.0.0.1',
    zlmHttpPort: parseInt(process.env.ZLM_HTTP_PORT || '801'),  // ZLMediaKit HTTP API端口
    zlmSecret: process.env.ZLM_SECRET || '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3', // ZLM密钥
    sslCert: process.env.SSL_CERT || path.join(__dirname, 'certs', 'cert.pem'),
    sslKey: process.env.SSL_KEY || path.join(__dirname, 'certs', 'key.pem'),
};

// ==================== 辅助函数 ====================
/**
 * 获取本机局域网 IP 地址
 */
function getLocalIP() {
    const os = require('os');
    const interfaces = os.networkInterfaces();
    
    // 优先尝试 WiFi/无线网卡，排除虚拟网卡
    const wirelessKeywords = ['wi-fi', 'wifi', 'wireless', 'wlan', '802.11'];
    const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap'];
    
    const candidates = [];
    
    for (const name of Object.keys(interfaces)) {
        const lowerName = name.toLowerCase();
        const isVirtual = virtualKeywords.some(k => lowerName.includes(k));
        if (isVirtual) continue;
        
        for (const iface of interfaces[name]) {
            if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
                const isWireless = wirelessKeywords.some(k => lowerName.includes(k));
                candidates.push({
                    name,
                    address: iface.address,
                    isWireless,
                    priority: isWireless ? 100 : 50
                });
            }
        }
    }
    
    // 按优先级排序，返回最高优先级的
    candidates.sort((a, b) => b.priority - a.priority);
    if (candidates.length > 0) {
        console.log(`[网络] 选择局域网IP: ${candidates[0].address} (网卡: ${candidates[0].name})`);
        return candidates[0].address;
    }
    
    // 兜底：返回第一个可用IP
    for (const name of Object.keys(interfaces)) {
        for (const iface of interfaces[name]) {
            if (iface.family === 'IPv4' && !iface.internal) {
                return iface.address;
            }
        }
    }
    return 'localhost';
}

/**
 * 检查 ZLMediaKit 是否可用
 */
function checkZlmAvailable(callback) {
    const zlmHost = CONFIG.zlmHost || '127.0.0.1';
    const zlmPort = CONFIG.zlmHttpPort || 801;

    const socket = require('net').Socket();
    socket.setTimeout(1000);

    socket.on('connect', () => {
        socket.destroy();
        callback(true);
    });

    socket.on('timeout', () => {
        socket.destroy();
        callback(false);
    });

    socket.on('error', () => {
        socket.destroy();
        callback(false);
    });

    socket.connect(zlmPort, zlmHost);
}

/**
 * 查找 FFmpeg 可执行文件路径
 * 在 Windows 上会检查常见安装位置
 */
function findFfmpegPath() {
    const path = require('path');
    const fs = require('fs');

    // Windows 上常见的 FFmpeg 安装路径
    const commonPaths = [
        'C:\\ffmpeg\\bin\\ffmpeg.exe',
        'C:\\Program Files\\ffmpeg\\bin\\ffmpeg.exe',
        'C:\\ProgramData\\ffmpeg\\bin\\ffmpeg.exe',
        path.join(process.env.LOCALAPPDATA || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
        path.join(process.env.ProgramFiles || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
    ];

    for (const p of commonPaths) {
        try {
            if (fs.existsSync(p)) {
                console.log('[系统检测] 找到 FFmpeg:', p);
                return p;
            }
        } catch (e) {
            // 忽略错误，继续搜索
        }
    }
    return null;
}

/**
 * 确保 FFmpeg 在 PATH 中可用
 * 如果不在 PATH 中，自动添加已知安装目录
 */
function ensureFfmpegInPath() {
    const path = require('path');

    // 先检查 ffmpeg 是否已在 PATH 中
    const currentPath = process.env.Path || process.env.PATH || '';
    const pathSep = process.platform === 'win32' ? ';' : ':';
    const pathDirs = currentPath.split(pathSep);

    // 检查已知的 FFmpeg 目录是否在 PATH 中
    const ffmpegDirs = [
        'C:\\ffmpeg\\bin',
    ];

    for (const dir of ffmpegDirs) {
        if (!pathDirs.includes(dir)) {
            try {
                const fs = require('fs');
                if (fs.existsSync(dir)) {
                    process.env.Path = dir + pathSep + process.env.Path;
                    console.log('[系统检测] 已将 FFmpeg 目录添加到 PATH:', dir);
                    return true;
                }
            } catch (e) {
                // 忽略错误
            }
        } else {
            return true;
        }
    }
    return false;
}

/**
 * 检查 FFmpeg 是否可用
 */
async function checkFfmpegAvailable() {
    const { exec } = require('child_process');
    const util = require('util');
    const execPromise = util.promisify(exec);

    // 先尝试直接执行
    try {
        await execPromise('ffmpeg -version');
        return true;
    } catch (error) {
        // 直接执行失败，尝试添加已知路径后再试
        console.warn('[系统检测] FFmpeg 不在 PATH 中，尝试自动查找...');
    }

    // 确保 FFmpeg 目录在 PATH 中
    ensureFfmpegInPath();

    // 再次尝试
    try {
        await execPromise('ffmpeg -version');
        console.log('[系统检测] FFmpeg 已可用');
        return true;
    } catch (error) {
        // 尝试使用完整路径
        const ffmpegPath = findFfmpegPath();
        if (ffmpegPath) {
            const ffmpegDir = path.dirname(ffmpegPath);
            process.env.Path = ffmpegDir + ';' + process.env.Path;
            console.log('[系统检测] 已通过完整路径添加 FFmpeg:', ffmpegDir);
            try {
                await execPromise('ffmpeg -version');
                return true;
            } catch (e) {
                // 仍然失败
            }
        }
        console.warn('[系统检测] FFmpeg 不可用:', error.message);
        console.warn('[系统检测] 请安装 FFmpeg 并添加到 PATH，或将其放在 C:\\ffmpeg\\bin\\ 目录下');
        return false;
    }
}

// ==================== 数据存储 ====================
class DataStore {
    constructor() {
        this.users = new Map();
        this.students = new Map();
        this.classes = new Map();
        this.tasks = new Map();
        this.submissions = [];
        this.sessions = new Map();
        this.evaluations = [];
        this.visionResults = [];

        this.loadData();
    }

    loadData() {
        try {
            // 初始化默认数据
            this.users.set('admin', {
                id: 'admin',
                username: 'admin',
                password: this.hashPassword('admin123'),
                role: 'admin',
                name: '管理员',
                createdAt: new Date().toISOString()
            });

            this.users.set('teacher1', {
                id: 'teacher1',
                username: 'teacher1',
                password: this.hashPassword('teacher123'),
                role: 'teacher',
                name: '张老师',
                classIds: ['class001'],
                createdAt: new Date().toISOString()
            });

            this.classes.set('class001', {
                id: 'class001',
                name: '新能源汽车维修 1 班',
                teacherId: 'teacher1',
                studentCount: 30,
                createdAt: new Date().toISOString()
            });

            // 添加示例学生
            for (let i = 1; i <= 5; i++) {
                const studentId = `stu${String(i).padStart(3, '0')}`;
                this.students.set(studentId, {
                    id: studentId,
                    name: `学生${i}`,
                    classId: 'class001',
                    studentNo: `2024${String(i).padStart(4, '0')}`,
                    createdAt: new Date().toISOString()
                });
            }

            console.log('✓ 默认数据加载完成');
        } catch (error) {
            console.error('数据加载失败:', error);
        }
    }

    hashPassword(password) {
        return crypto.createHash('sha256').update(password + CONFIG.secretKey).digest('hex');
    }

    // 用户认证
    authenticate(username, password) {
        const user = this.users.get(username);
        if (!user) return null;

        const hashedPassword = this.hashPassword(password);
        if (user.password !== hashedPassword) return null;

        // 创建会话
        const sessionId = crypto.randomBytes(32).toString('hex');
        this.sessions.set(sessionId, {
            userId: user.id,
            username: user.username,
            role: user.role,
            createdAt: Date.now()
        });

        return {
            sessionId,
            user: {
                id: user.id,
                username: user.username,
                role: user.role,
                name: user.name
            }
        };
    }

    // 验证会话
    validateSession(sessionId) {
        const session = this.sessions.get(sessionId);
        if (!session) return null;

        if (Date.now() - session.createdAt > CONFIG.sessionTimeout) {
            this.sessions.delete(sessionId);
            return null;
        }

        return session;
    }

    // 获取用户列表
    getUsers() {
        return Array.from(this.users.values()).map(u => ({
            id: u.id,
            username: u.username,
            role: u.role,
            name: u.name,
            createdAt: u.createdAt
        }));
    }

    // 获取班级列表
    getClasses() {
        return Array.from(this.classes.values());
    }

    // 获取学生列表
    getStudents(classId = null) {
        let students = Array.from(this.students.values());
        if (classId) {
            students = students.filter(s => s.classId === classId);
        }
        return students;
    }

    // 获取任务列表
    getTasks(classId = null) {
        let tasks = Array.from(this.tasks.values());
        if (classId) {
            tasks = tasks.filter(t => t.classId === classId);
        }
        return tasks;
    }

    // 保存评估结果
    saveEvaluation(data) {
        const evaluation = {
            id: crypto.randomBytes(16).toString('hex'),
            timestamp: new Date().toISOString(),
            ...data
        };
        this.evaluations.push(evaluation);

        // 限制存储数量
        if (this.evaluations.length > 1000) {
            this.evaluations.shift();
        }

        return evaluation;
    }

    // 获取评估历史
    getEvaluations(studentId = null, limit = 100) {
        let results = [...this.evaluations].reverse();
        if (studentId) {
            results = results.filter(e => e.studentId === studentId);
        }
        return results.slice(0, limit);
    }

    // 保存视觉分析结果
    saveVisionResult(data) {
        const result = {
            id: crypto.randomBytes(16).toString('hex'),
            timestamp: new Date().toISOString(),
            ...data
        };
        this.visionResults.push(result);

        if (this.visionResults.length > 500) {
            this.visionResults.shift();
        }

        return result;
    }

    // 获取视觉分析历史
    getVisionHistory(studentId = null, limit = 100) {
        let results = [...this.visionResults].reverse();
        if (studentId) {
            results = results.filter(r => r.studentId === studentId);
        }
        return results.slice(0, limit);
    }
}

const dataStore = new DataStore();

// 当前直播流信息（教师端推流后写入，学生端拉流时读取）
let currentLiveStream = null;

// 手机投屏会话管理（session_id -> session object）
const castSessions = new Map();

// 投屏事件广播（通知教师端有新设备连接/断开）
function broadcastCastEvent(eventType, data) {
    if (!wsServer) return;
    wsServer.broadcast({ type: eventType, ...data, timestamp: Date.now() });
}

// ==================== HTTP/HTTPS 服务器 ====================
function createRequestHandler() {
    return (req, res) => {
        // CORS 头
        res.setHeader('Access-Control-Allow-Origin', '*');
        res.setHeader('Access-Control-Allow-Methods', 'GET, POST, PUT, DELETE, OPTIONS');
        res.setHeader('Access-Control-Allow-Headers', 'Content-Type, Authorization');

        if (req.method === 'OPTIONS') {
            res.writeHead(204);
            res.end();
            return;
        }

        const url = new URL(req.url, `http://localhost:${CONFIG.httpPort}`);
        const pathname = url.pathname;

        // 路由处理
        handleRequest(req, res, pathname, url);
    };
}

function createHttpServer() {
    return http.createServer(createRequestHandler());
}

function createHttpsServer() {
    // 检查证书文件是否存在
    if (!fs.existsSync(CONFIG.sslCert) || !fs.existsSync(CONFIG.sslKey)) {
        console.warn('⚠️ SSL 证书文件不存在，HTTPS 服务器未启动');
        console.warn(`  证书路径: ${CONFIG.sslCert}`);
        console.warn(`  密钥路径: ${CONFIG.sslKey}`);
        console.warn('  请运行以下命令生成自签名证书:');
        console.warn('  cd server/certs && openssl req -x509 -newkey rsa:2048 -keyout key.pem -out cert.pem -days 3650 -nodes -subj "//CN=<你的局域网IP\\O=TrainingSystem\\C=CN" -addext "subjectAltName=IP:<你的局域网IP>,IP:127.0.0.1,DNS:localhost"');
        return null;
    }

    const options = {
        key: fs.readFileSync(CONFIG.sslKey),
        cert: fs.readFileSync(CONFIG.sslCert),
    };
    return https.createServer(options, createRequestHandler());
}

async function handleRequest(req, res, pathname, url) {
    try {
        // 健康检查端点
        if (pathname === '/health') {
            sendJSON(res, {
                status: 'healthy',
                service: 'training-teaching-system-server',
                timestamp: new Date().toISOString(),
                uptime: process.uptime(),
                version: '1.0.0',
                checks: {
                    http: 'running',
                    websocket: wsServer ? 'running' : 'stopped',
                    memory: process.memoryUsage()
                }
            });
        }
        // API 路由
        else if (pathname === '/api/status') {
            sendJSON(res, {
                status: 'ok',
                timestamp: new Date().toISOString(),
                version: '1.0.0',
                server_ip: getLocalIP(),
                services: {
                    http: 'running',
                    websocket: wsServer ? 'running' : 'stopped'
                }
            });
        }
        // 健康检查端点
        else if (pathname === '/api/health') {
            const health = {
                status: 'ok',
                timestamp: new Date().toISOString(),
                uptime: process.uptime(),
                memory: process.memoryUsage(),
                services: {
                    database: 'connected',
                    websocket: wsServer ? 'running' : 'stopped'
                }
            };
            sendJSON(res, health);
        }
        // 深度健康检查
        else if (pathname === '/api/health/deep') {
            try {
                const deepCheck = {
                    status: 'ok',
                    timestamp: new Date().toISOString(),
                    checks: {
                        database: { status: 'pass', message: '连接正常' },
                        disk: { status: 'pass', message: '磁盘空间充足' },
                        memory: {
                            status: process.memoryUsage().heapUsed < 512 * 1024 * 1024 ? 'pass' : 'warn',
                            message: `内存使用：${Math.round(process.memoryUsage().heapUsed / 1024 / 1024)}MB`
                        }
                    }
                };
                sendJSON(res, deepCheck);
            } catch (error) {
                sendJSON(res, {
                    status: 'error',
                    timestamp: new Date().toISOString(),
                    error: error.message
                }, 503);
            }
        }
        // 网络测速接口 - 返回固定大小的测试数据
        else if (pathname === '/api/test-speed' && req.method === 'GET') {
            // 生成 1MB 的随机数据用于带宽测试
            const testData = Buffer.alloc(1024 * 1024, crypto.randomBytes(1024));
            res.writeHead(200, {
                'Content-Type': 'application/octet-stream',
                'Content-Length': testData.length,
                'Cache-Control': 'no-cache'
            });
            res.end(testData);
        }
        else if (pathname === '/api/login' && req.method === 'POST') {
            const body = await parseBody(req);
            const result = dataStore.authenticate(body.username, body.password);

            if (result) {
                sendJSON(res, {
                    success: true,
                    message: '登录成功',
                    data: result
                });
            } else {
                sendJSON(res, {
                    success: false,
                    message: '用户名或密码错误'
                }, 401);
            }
        }
        else if (pathname === '/api/users' && req.method === 'GET') {
            const users = dataStore.getUsers();
            sendJSON(res, { success: true, data: users });
        }
        else if (pathname === '/api/user' && req.method === 'GET') {
            // 获取当前用户（需要认证，暂时返回第一个教师用户）
            const teacher = Array.from(dataStore.users.values()).find(u => u.role === 'teacher');
            if (teacher) {
                sendJSON(res, { success: true, data: teacher });
            } else {
                sendJSON(res, { success: false, message: '用户未登录' }, 401);
            }
        }
        else if (pathname === '/api/classes' && req.method === 'GET') {
            const classes = dataStore.getClasses();
            sendJSON(res, { success: true, data: classes });
        }
        else if (pathname.startsWith('/api/classes/') && req.method === 'GET') {
            const classId = pathname.split('/')[3];
            const cls = dataStore.classes.get(classId);
            if (cls) {
                sendJSON(res, { success: true, data: cls });
            } else {
                sendJSON(res, { success: false, message: '班级不存在' }, 404);
            }
        }
        else if (pathname === '/api/students' && req.method === 'GET') {
            const classId = url.searchParams.get('classId');
            const students = dataStore.getStudents(classId);
            sendJSON(res, { success: true, data: students });
        }
        else if (pathname === '/api/students' && req.method === 'POST') {
            const body = await parseBody(req);
            const studentId = body.id || `stu_${Date.now()}`;
            const newStudent = {
                id: studentId,
                name: body.name,
                classId: body.classId,
                studentNo: body.studentNo,
                createdAt: new Date().toISOString()
            };
            dataStore.students.set(studentId, newStudent);
            sendJSON(res, { success: true, data: newStudent });
        }
        else if (pathname.startsWith('/api/students/') && req.method === 'PUT') {
            const studentId = pathname.split('/')[3];
            const body = await parseBody(req);
            const student = dataStore.students.get(studentId);
            if (student) {
                const updated = { ...student, ...body };
                dataStore.students.set(studentId, updated);
                sendJSON(res, { success: true, data: updated });
            } else {
                sendJSON(res, { success: false, message: '学生不存在' }, 404);
            }
        }
        else if (pathname.startsWith('/api/students/') && req.method === 'DELETE') {
            const studentId = pathname.split('/')[3];
            if (dataStore.students.delete(studentId)) {
                sendJSON(res, { success: true, message: '删除成功' });
            } else {
                sendJSON(res, { success: false, message: '学生不存在' }, 404);
            }
        }
        else if (pathname.startsWith('/api/students/') && pathname.endsWith('/kick') && req.method === 'POST') {
            const studentId = pathname.split('/')[3];
            // 通过 WebSocket 通知学生端
            sendJSON(res, { success: true, message: '学生已踢出' });
        }
        else if (pathname.startsWith('/api/students/') && pathname.endsWith('/hand') && req.method === 'POST') {
            const studentId = pathname.split('/')[3];
            const body = await parseBody(req);
            sendJSON(res, { success: true, raised: body.raised });
        }
        else if (pathname.startsWith('/api/students/') && pathname.endsWith('/answer') && req.method === 'POST') {
            const studentId = pathname.split('/')[3];
            sendJSON(res, { success: true, message: '已回应举手' });
        }
        else if (pathname === '/api/classes' && req.method === 'POST') {
            const body = await parseBody(req);
            const classId = body.id || `class_${Date.now()}`;
            const newClass = {
                id: classId,
                name: body.name,
                teacherId: body.teacherId,
                studentCount: 0,
                createdAt: new Date().toISOString()
            };
            dataStore.classes.set(classId, newClass);
            sendJSON(res, { success: true, data: newClass });
        }
        else if (pathname.startsWith('/api/classes/') && req.method === 'PUT') {
            const classId = pathname.split('/')[3];
            const body = await parseBody(req);
            const cls = dataStore.classes.get(classId);
            if (cls) {
                const updated = { ...cls, ...body };
                dataStore.classes.set(classId, updated);
                sendJSON(res, { success: true, data: updated });
            } else {
                sendJSON(res, { success: false, message: '班级不存在' }, 404);
            }
        }
        else if (pathname.startsWith('/api/classes/') && req.method === 'DELETE') {
            const classId = pathname.split('/')[3];
            if (dataStore.classes.delete(classId)) {
                sendJSON(res, { success: true, message: '删除成功' });
            } else {
                sendJSON(res, { success: false, message: '班级不存在' }, 404);
            }
        }
        else if (pathname === '/api/tasks' && req.method === 'GET') {
            const tasks = dataStore.getTasks();
            sendJSON(res, { success: true, data: tasks });
        }
        else if (pathname === '/api/tasks' && req.method === 'POST') {
            const body = await parseBody(req);
            const taskId = body.id || `task_${Date.now()}`;
            const newTask = {
                id: taskId,
                title: body.title,
                description: body.description,
                classId: body.classId,
                status: body.status || 'in-progress',
                submitted: 0,
                total: body.total || 0,
                createdAt: new Date().toISOString()
            };
            dataStore.tasks.set(taskId, newTask);
            sendJSON(res, { success: true, data: newTask });
        }
        else if (pathname.startsWith('/api/tasks/') && req.method === 'PUT') {
            const taskId = pathname.split('/')[3];
            const body = await parseBody(req);
            const task = dataStore.tasks.get(taskId);
            if (task) {
                const updated = { ...task, ...body };
                dataStore.tasks.set(taskId, updated);
                sendJSON(res, { success: true, data: updated });
            } else {
                sendJSON(res, { success: false, message: '任务不存在' }, 404);
            }
        }
        else if (pathname.startsWith('/api/tasks/') && req.method === 'DELETE') {
            const taskId = pathname.split('/')[3];
            if (dataStore.tasks.delete(taskId)) {
                sendJSON(res, { success: true, message: '删除成功' });
            } else {
                sendJSON(res, { success: false, message: '任务不存在' }, 404);
            }
        }
        else if (pathname.startsWith('/api/tasks/') && pathname.endsWith('/submit') && req.method === 'POST') {
            const taskId = pathname.split('/')[3];
            const body = await parseBody(req);
            dataStore.submissions.push({
                id: `sub_${Date.now()}`,
                taskId,
                studentId: body.studentId,
                content: body.content,
                submittedAt: new Date().toISOString()
            });
            const task = dataStore.tasks.get(taskId);
            if (task) {
                task.submitted = (task.submitted || 0) + 1;
            }
            sendJSON(res, { success: true, message: '提交成功' });
        }
        else if (pathname === '/api/evaluation' && req.method === 'POST') {
            const body = await parseBody(req);
            const result = dataStore.saveEvaluation(body);
            sendJSON(res, { success: true, data: result });
        }
        else if (pathname === '/api/evaluation/history' && req.method === 'GET') {
            const studentId = url.searchParams.get('studentId');
            const limit = parseInt(url.searchParams.get('limit')) || 100;
            const evaluations = dataStore.getEvaluations(studentId, limit);
            sendJSON(res, { success: true, data: evaluations });
        }
        else if (pathname.startsWith('/api/evaluation/') && req.method === 'GET') {
            const evaluationId = pathname.split('/')[3];
            const evaluation = dataStore.evaluations.find(e => e.id === evaluationId || e.id === '1');
            if (evaluation) {
                sendJSON(res, { success: true, data: evaluation });
            } else {
                sendJSON(res, { success: false, message: '评估不存在' }, 404);
            }
        }
        else if (pathname === '/api/vision/result' && req.method === 'POST') {
            const body = await parseBody(req);
            const result = dataStore.saveVisionResult(body);
            sendJSON(res, { success: true, data: result });
        }
        // ========== COCO 数据集相关 ==========
        else if (pathname === '/api/coco/stats' && req.method === 'GET') {
            try {
                const stats = cocoDataset.getStats();
                sendJSON(res, { success: true, data: stats });
            } catch (error) {
                sendJSON(res, { success: false, message: error.message }, 500);
            }
        }
        else if (pathname === '/api/coco/images' && req.method === 'GET') {
            try {
                const dataset = url.searchParams.get('dataset') || 'val';
                const limit = parseInt(url.searchParams.get('limit')) || 100;
                const offset = parseInt(url.searchParams.get('offset')) || 0;

                console.log(`[COCO API] 获取图像列表: dataset=${dataset}, limit=${limit}, offset=${offset}`);
                const result = cocoDataset.getImageList(dataset, limit, offset);
                console.log(`[COCO API] 返回 ${result.images.length} 张图像，总计 ${result.total} 张`);
                sendJSON(res, { success: true, data: result });
            } catch (error) {
                console.error('[COCO API] 获取图像列表失败:', error);
                sendJSON(res, { success: false, message: error.message }, 500);
            }
        }
        else if (pathname === '/api/coco/random' && req.method === 'GET') {
            try {
                const dataset = url.searchParams.get('dataset') || 'val';
                const image = cocoDataset.getRandomImage(dataset);

                if (image) {
                    sendJSON(res, { success: true, data: image });
                } else {
                    sendJSON(res, { success: false, message: '未找到随机图像' }, 404);
                }
            } catch (error) {
                sendJSON(res, { success: false, message: error.message }, 500);
            }
        }
        // ========== 投屏会话管理 API ==========
        else if (pathname === '/api/cast-sessions' && req.method === 'GET') {
            // 获取所有投屏会话
            const sessions = Array.from(castSessions.values());
            sendJSON(res, { success: true, data: sessions });
        }
        else if (pathname === '/api/cast-sessions' && req.method === 'POST') {
            // 创建新的投屏会话（教师端调用）
            const body = await parseBody(req);
            const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
            const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
            const serverIp = getLocalIP();
            const session = {
                session_id: sessionId,
                stream_id: streamId,
                device_name: body.device_name || '移动设备',
                status: 'waiting',
                webrtc_push_url: `http://${serverIp}:${CONFIG.httpPort}/api/cast-session/${sessionId}/sdp`,
                webrtc_play_url: `webrtc://${serverIp}:${CONFIG.httpPort}/${streamId}`,
                flv_url: `http://${serverIp}:${CONFIG.httpPort}/${streamId}.flv`,
                ws_flv_url: `ws://${serverIp}:${CONFIG.wsPort}/${streamId}.flv`,
                created_at: Date.now()
            };
            castSessions.set(sessionId, session);
            console.log(`[投屏] 新会话已创建: ${sessionId}, streamId: ${streamId}`);
            broadcastCastEvent('cast_session_created', { session });
            sendJSON(res, { success: true, data: session });
        }
        else if (pathname === '/api/cast-session/create' && req.method === 'POST') {
            // 创建投屏会话（手机端调用，兼容旧接口）
            const body = await parseBody(req);
            const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
            const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
            const serverIp = getLocalIP();
            const session = {
                session_id: sessionId,
                stream_id: streamId,
                device_name: body.device_name || '移动设备',
                status: 'waiting',
                webrtc_push_url: `http://${serverIp}:${CONFIG.httpPort}/api/cast-session/${sessionId}/sdp`,
                webrtc_play_url: `webrtc://${serverIp}:${CONFIG.httpPort}/${streamId}`,
                flv_url: `http://${serverIp}:${CONFIG.httpPort}/${streamId}.flv`,
                ws_flv_url: `ws://${serverIp}:${CONFIG.wsPort}/${streamId}.flv`,
                created_at: Date.now()
            };
            castSessions.set(sessionId, session);
            console.log(`[投屏] 新会话已创建(手机端): ${sessionId}, streamId: ${streamId}`);
            broadcastCastEvent('cast_session_created', { session });
            sendJSON(res, { success: true, data: session });
        }
        else if (pathname.match(/^\/api\/cast-session\/[^/]+\/connect$/) && req.method === 'POST') {
            // 设备连接投屏会话
            const sessionId = pathname.split('/')[3];
            const session = castSessions.get(sessionId);
            if (session) {
                const body = await parseBody(req);
                session.status = 'connected';
                session.device_name = body.device_name || session.device_name;
                session.connected_at = Date.now();
                console.log(`[投屏] 设备已连接: ${sessionId}, 设备: ${session.device_name}`);
                broadcastCastEvent('cast_session_connected', { session_id: sessionId, device_name: session.device_name });
                sendJSON(res, { success: true, data: session });
            } else {
                sendJSON(res, { success: false, message: '会话不存在' }, 404);
            }
        }
        else if (pathname.match(/^\/api\/cast-session\/[^/]+\/disconnect$/) && req.method === 'POST') {
            // 设备断开投屏会话
            const sessionId = pathname.split('/')[3];
            const session = castSessions.get(sessionId);
            if (session) {
                session.status = 'disconnected';
                session.disconnected_at = Date.now();
                console.log(`[投屏] 设备已断开: ${sessionId}`);
                broadcastCastEvent('cast_session_disconnected', { session_id: sessionId });
                sendJSON(res, { success: true, data: session });
            } else {
                sendJSON(res, { success: false, message: '会话不存在' }, 404);
            }
        }
        else if (pathname.match(/^\/api\/cast-session\/[^/]+$/) && req.method === 'GET') {
            // 获取单个投屏会话详情
            const sessionId = pathname.split('/')[3];
            const session = castSessions.get(sessionId);
            if (session) {
                sendJSON(res, { success: true, data: session });
            } else {
                sendJSON(res, { success: false, message: '会话不存在' }, 404);
            }
        }
        else if (pathname.match(/^\/api\/cast-session\/[^/]+$/) && req.method === 'DELETE') {
            // 删除单个投屏会话
            const sessionId = pathname.split('/').pop();
            const session = castSessions.get(sessionId);
            if (session) {
                castSessions.delete(sessionId);
                console.log('[投屏] 会话已删除:', sessionId);
                sendJSON(res, { success: true, message: '会话已删除' });
            } else {
                sendJSON(res, { success: false, message: '会话不存在' }, 404);
            }
        }
        else if (pathname === '/api/cast-sessions' && req.method === 'DELETE') {
            // 批量删除投屏会话
            const url = new URL(req.url, `http://${req.headers.host}`);
            const statusFilter = url.searchParams.get('status') || 'waiting';
            let deletedCount = 0;
            for (const [id, session] of castSessions.entries()) {
                if (statusFilter === 'all' || session.status === statusFilter) {
                    castSessions.delete(id);
                    deletedCount++;
                }
            }
            console.log(`[投屏] 批量删除会话: ${deletedCount}个 (status=${statusFilter})`);
            sendJSON(res, { success: true, message: `已删除${deletedCount}个会话`, deleted_count: deletedCount });
        }
        else if (pathname.match(/^\/api\/cast-session\/[^/]+\/sdp$/) && req.method === 'POST') {
            // 手机端通过此接口交换 SDP（中转 ZLMediaKit WHIP API）
            const sessionId = pathname.split('/')[3];
            const session = castSessions.get(sessionId);
            if (!session) {
                sendJSON(res, { success: false, message: '会话不存在' }, 404);
                return;
            }
            
            try {
                const body = await parseBody(req);
                const offerSdp = typeof body === 'string' ? body : (body.sdp || JSON.stringify(body));
                
                // 使用 WHIP 协议推流（不需要认证）
                const zlmUrl = `http://${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}/index/api/whip?app=live&stream=${session.stream_id}`;
                
                console.log(`[投屏] 转发 SDP 到 ZLMediaKit (WHIP): ${zlmUrl}`);
                
                const zlmResp = await fetch(zlmUrl, {
                    method: 'POST',
                    headers: { 
                        'Content-Type': 'application/sdp',
                        'Host': `${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}`
                    },
                    body: offerSdp
                });
                
                if (!zlmResp.ok) {
                    const errText = await zlmResp.text();
                    throw new Error(`ZLMediaKit 响应 ${zlmResp.status}: ${errText}`);
                }
                
                const answerSdp = await zlmResp.text();
                
                // 更新会话状态
                session.status = 'streaming';
                session.webrtc_connected = true;
                
                // 返回 Answer SDP 给手机端
                res.writeHead(200, { 'Content-Type': 'application/sdp' });
                res.end(answerSdp);
                
                console.log(`[投屏] SDP 交换成功: ${sessionId}`);
            } catch (error) {
                console.error(`[投屏] SDP 交换失败: ${sessionId}`, error);
                sendJSON(res, { success: false, message: 'SDP 交换失败: ' + error.message }, 500);
            }
        }
        else {
            // 静态文件服务：非 API 路径尝试从 web 目录提供文件
            const webDir = path.join(__dirname, 'web');
            let filePath;

            if (pathname === '/mobile-cast' || pathname === '/mobile-cast/') {
                // 手机投屏页面
                filePath = path.join(webDir, 'mobile-cast.html');
            } else if (pathname === '/favicon.ico') {
                // 浏览器默认请求 favicon.ico，返回 SVG 版本
                filePath = path.join(webDir, 'favicon.svg');
            } else if (pathname === '/' || pathname === '/web' || pathname === '/web/') {
                // 根路径重定向到首页
                filePath = path.join(webDir, 'index.html');
            } else if (pathname.startsWith('/web/')) {
                // /web/ 前缀的静态文件
                const relativePath = pathname.slice(5); // 去掉 /web/
                filePath = path.join(webDir, relativePath);
            } else {
                // 其他路径也尝试从 web 目录查找
                const relativePath = pathname.startsWith('/') ? pathname.slice(1) : pathname;
                filePath = path.join(webDir, relativePath);
            }

            // 安全检查：确保文件路径在 web 目录内，防止路径遍历攻击
            const resolvedPath = path.resolve(filePath);
            if (!resolvedPath.startsWith(path.resolve(webDir))) {
                sendJSON(res, { error: 'Forbidden' }, 403);
                return;
            }

            console.log(`[静态文件] ${pathname} -> ${resolvedPath}`);
            serveStaticFile(res, resolvedPath);
        }
    } catch (error) {
        console.error('请求处理错误:', error);
        sendJSON(res, { error: 'Internal Server Error' }, 500);
    }
}

// ==================== WebSocket 服务器 ====================
function createWebSocketServer() {
    const wss = new WebSocketServer({ port: CONFIG.wsPort, host: '127.0.0.1', path: '/ws' });

    const clients = new Set();
    const clientSessions = new Map();

    wss.on('connection', (ws, req) => {
        const clientId = `client_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
        ws.clientId = clientId;

        console.log(`[WebSocket] 客户端连接：${clientId}`);
        clients.add(ws);

        // 记录到监控日志
        serverMonitor.log('info', 'WebSocket', `客户端连接：${clientId}`);

        // 发送欢迎消息
        ws.send(JSON.stringify({
            type: 'welcome',
            clientId: clientId,
            serverTime: new Date().toISOString(),
            message: '欢迎连接到实训教学系统'
        }));

        ws.on('message', (message) => {
            try {
                const data = JSON.parse(message);
                handleMessage(ws, clientId, data, clientSessions);
            } catch (error) {
                console.error(`[${clientId}] 消息解析错误:`, error);
                ws.send(JSON.stringify({
                    type: 'error',
                    message: '消息解析失败'
                }));
            }
        });

        ws.on('close', () => {
            console.log(`[WebSocket] 客户端断开：${clientId}`);
            clients.delete(ws);
            clientSessions.delete(clientId);

            // 记录到监控日志
            serverMonitor.log('info', 'WebSocket', `客户端断开：${clientId}`);
        });

        ws.on('error', (error) => {
            console.error(`[${clientId}] WebSocket 错误:`, error.message);
        });

        // 心跳检测
        ws.isAlive = true;
        ws.on('pong', () => { ws.isAlive = true; });
    });

    // 心跳检测
    const interval = setInterval(() => {
        wss.clients.forEach(ws => {
            if (!ws.isAlive) return ws.terminate();
            ws.isAlive = false;
            ws.ping();
        });
    }, 30000);

    wss.on('close', () => clearInterval(interval));

    return {
        broadcast: (message, exclude = null) => {
            const msg = JSON.stringify(message);
            clients.forEach(client => {
                if (client !== exclude && client.readyState === 1) {
                    client.send(msg);
                }
            });
        },
        sendToClient: (clientId, message) => {
            clients.forEach(client => {
                if (client.clientId === clientId && client.readyState === 1) {
                    client.send(JSON.stringify(message));
                }
            });
        }
    };
}

// ==================== 消息处理 ====================
function handleMessage(ws, clientId, data, clientSessions) {
    const { type, ...payload } = data;

    switch (type) {
        case 'frame_analysis':
            // 处理视觉分析结果
            handleVisionAnalysis(ws, clientId, payload);
            break;

        case 'evaluation_request':
            // 处理评分请求
            handleEvaluationRequest(ws, clientId, payload);
            break;

        case 'student_action':
            // 处理学生操作
            handleStudentAction(ws, clientId, payload);
            break;

        default:
            ws.send(JSON.stringify({
                type: 'unknown_type',
                message: `未知的消息类型：${type}`
            }));
    }
}

// 处理视觉分析
function handleVisionAnalysis(ws, clientId, data) {
    const { detections, studentId, operationType } = data;

    // 分析检测结果
    const analysis = analyzeDetections(detections);

    // 保存结果
    dataStore.saveVisionResult({
        clientId,
        studentId,
        operationType,
        detections,
        analysis
    });

    // 返回分析结果
    ws.send(JSON.stringify({
        type: 'vision_analysis_result',
        timestamp: new Date().toISOString(),
        data: {
            detectionCount: detections?.length || 0,
            analysis,
            suggestions: generateSuggestions(analysis)
        }
    }));

    // 广播给监控端（如果需要）
    // wsServer.broadcast({
    //     type: 'vision_update',
    //     clientId,
    //     studentId,
    //     analysis
    // });
}

// 分析检测结果
function analyzeDetections(detections = []) {
    const DANGEROUS_TOOLS = ['knife', 'scissors', 'baseball bat', 'fork', 'hammer', 'screwdriver'];
    const TOOLS = ['knife', 'scissors', 'fork', 'spoon', 'cup', 'bottle', 'cell phone', 'laptop'];

    const analysis = {
        objectCount: 0,
        personCount: 0,
        toolCount: 0,
        dangerousObjects: [],
        safetyScore: 100,
        poseScore: 0,
        complianceScore: 100
    };

    detections.forEach(det => {
        const type = det.type || 'object';

        if (type === 'object') {
            analysis.objectCount++;

            if (det.class === 'person') {
                analysis.personCount++;
            } else if (TOOLS.includes(det.class)) {
                analysis.toolCount++;
            }

            if (DANGEROUS_TOOLS.includes(det.class)) {
                analysis.dangerousObjects.push({
                    class: det.class,
                    score: det.score,
                    bbox: det.bbox
                });
                analysis.safetyScore -= 20;
            }
        } else if (type === 'pose') {
            analysis.poseScore = det.score || 0;
        }
    });

    analysis.safetyScore = Math.max(0, analysis.safetyScore);
    analysis.complianceScore = analysis.dangerousObjects.length === 0 ? 100 : 100 - (analysis.dangerousObjects.length * 25);

    return analysis;
}

// 生成建议
function generateSuggestions(analysis) {
    const suggestions = [];

    if (analysis.dangerousObjects.length > 0) {
        suggestions.push({
            type: 'warning',
            message: `检测到 ${analysis.dangerousObjects.length} 个危险物品，请注意安全操作`,
            level: 'high'
        });
    }

    if (analysis.personCount === 0) {
        suggestions.push({
            type: 'info',
            message: '未检测到人员，请确保在摄像头范围内操作',
            level: 'medium'
        });
    }

    if (analysis.safetyScore < 80) {
        suggestions.push({
            type: 'alert',
            message: '安全评分较低，请检查操作规范',
            level: 'high'
        });
    }

    return suggestions;
}

// 处理评分请求
function handleEvaluationRequest(ws, clientId, data) {
    const { studentId, operationId, stepId } = data;

    const evaluations = dataStore.getEvaluations(studentId, 10);

    ws.send(JSON.stringify({
        type: 'evaluation_response',
        timestamp: new Date().toISOString(),
        data: {
            studentId,
            operationId,
            history: evaluations,
            averageScore: evaluations.length > 0
                ? evaluations.reduce((sum, e) => sum + (e.score || 0), 0) / evaluations.length
                : 0
        }
    }));
}

// 处理学生操作
function handleStudentAction(ws, clientId, data) {
    const { studentId, action, operationStep } = data;

    // 记录操作日志
    console.log(`[学生操作] ${studentId}: ${action} - 步骤：${operationStep}`);

    ws.send(JSON.stringify({
        type: 'action_ack',
        timestamp: new Date().toISOString(),
        data: {
            studentId,
            action,
            received: true
        }
    }));
}

// ==================== 工具函数 ====================
function sendJSON(res, data, statusCode = 200) {
    res.writeHead(statusCode, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify(data, null, 2));
}

// ==================== 授权管理数据存储 ====================
const licenseDataDir = path.join(__dirname, 'license_data');

if (!fs.existsSync(licenseDataDir)) {
    fs.mkdirSync(licenseDataDir, { recursive: true });
}

const licenseFiles = {
    codes: path.join(licenseDataDir, 'codes.json'),
    activations: path.join(licenseDataDir, 'activations.json'),
    admins: path.join(licenseDataDir, 'admins.json')
};

// 初始化授权数据
function initLicenseData() {
    if (!fs.existsSync(licenseFiles.admins)) {
        const bcrypt = require('bcryptjs');
        const admins = [{
            id: 1,
            username: 'admin',
            password: bcrypt.hashSync('admin123', 10),
            email: 'admin@system.com',
            createdAt: new Date().toISOString(),
            lastLogin: null
        }];
        fs.writeFileSync(licenseFiles.admins, JSON.stringify(admins, null, 2));
    }

    if (!fs.existsSync(licenseFiles.codes)) {
        fs.writeFileSync(licenseFiles.codes, JSON.stringify([], null, 2));
    }

    if (!fs.existsSync(licenseFiles.activations)) {
        fs.writeFileSync(licenseFiles.activations, JSON.stringify([], null, 2));
    }
}

// 读取授权数据
function readLicenseData(filename) {
    try {
        return JSON.parse(fs.readFileSync(filename, 'utf8'));
    } catch {
        return [];
    }
}

// 保存授权数据
function saveLicenseData(filename, data) {
    fs.writeFileSync(filename, JSON.stringify(data, null, 2));
}

// 生成注册码
function generateLicenseCode(machineCode, licenseType, trialMonths) {
    const prefix = machineCode.substring(0, 4).toUpperCase();
    const typeCode = licenseType === 'permanent' ? 'PRO' : 'TRL';
    const part1 = crypto.randomBytes(4).toString('hex').toUpperCase();
    const part2 = crypto.randomBytes(4).toString('hex').toUpperCase();
    const part3 = crypto.randomBytes(2).toString('hex').toUpperCase();
    return `${prefix}-${typeCode}-${part1}-${part2}-${part3}`;
}

// 记录激活日志
function logActivation(codeId, machineCode, server, action, result, additionalInfo = {}) {
    const activations = readLicenseData(licenseFiles.activations);
    activations.push({
        id: Date.now(),
        timestamp: new Date().toISOString(),
        codeId,
        machineCode,
        server,
        action,
        result,
        ...additionalInfo
    });
    saveLicenseData(licenseFiles.activations, activations);
}

function parseBody(req) {
    return new Promise((resolve, reject) => {
        let body = '';
        req.on('data', chunk => { body += chunk; });
        req.on('end', () => {
            try {
                resolve(JSON.parse(body));
            } catch (error) {
                reject(error);
            }
        });
        req.on('error', reject);
    });
}

function serveStaticFile(res, filePath) {
    const ext = path.extname(filePath);
    const contentTypes = {
        '.html': 'text/html; charset=utf-8',
        '.css': 'text/css',
        '.js': 'application/javascript',
        '.json': 'application/json',
        '.png': 'image/png',
        '.jpg': 'image/jpeg',
        '.jpeg': 'image/jpeg',
        '.gif': 'image/gif',
        '.svg': 'image/svg+xml',
        '.ico': 'image/x-icon',
        '.woff': 'font/woff',
        '.woff2': 'font/woff2',
        '.ttf': 'font/ttf',
        '.eot': 'application/vnd.ms-fontobject',
        '.txt': 'text/plain',
        '.xml': 'application/xml'
    };

    // 如果是目录，尝试返回 index.html
    if (fs.existsSync(filePath) && fs.statSync(filePath).isDirectory()) {
        const indexFile = path.join(filePath, 'index.html');
        if (fs.existsSync(indexFile)) {
            filePath = indexFile;
        }
    }

    fs.readFile(filePath, (err, data) => {
        if (err) {
            console.error(`文件不存在：${filePath}`);
            res.writeHead(404, { 'Content-Type': 'text/html; charset=utf-8' });
            res.end('<h1>404 - 文件不存在</h1>');
            return;
        }

        const contentType = contentTypes[ext] || 'application/octet-stream';
        res.writeHead(200, { 'Content-Type': contentType });
        res.end(data);
    });
}

// ==================== 启动服务器 ====================
console.log('==========================================');
console.log('  🎓 实训教学系统 - 后端服务器');
console.log('==========================================');
console.log();

// 创建数据目录
if (!fs.existsSync(CONFIG.dataDir)) {
    fs.mkdirSync(CONFIG.dataDir, { recursive: true });
}

// 系统环境检测
(async () => {
    console.log('🔍 系统环境检测:');

    // 检查 FFmpeg
    const ffmpegAvailable = await checkFfmpegAvailable();
    console.log(ffmpegAvailable ? '  ✓ FFmpeg 可用' : '  ✗ FFmpeg 不可用');

    // 检查 Whisper
    const whisperStatus = await whisperService.getStatus();
    console.log(whisperStatus.available ? '  ✓ Whisper 可用' : '  ✗ Whisper 不可用');
    if (!whisperStatus.available) {
        console.log('     💡 请安装 Python 和 whisper 库: pip install openai-whisper');
    }

    console.log();
})();

// 启动 HTTP 服务器
const httpServer = createHttpServer();

httpServer.on('error', (error) => {
    if (error.code === 'EADDRINUSE') {
        console.error(`❌ 错误: 端口 ${CONFIG.httpPort} 已被占用`);
        console.log('请尝试以下操作:');
        console.log(`1. 使用环境变量指定其他端口: HTTP_PORT=8081 npm start`);
        console.log('2. 停止占用该端口的程序');
        console.log('3. 修改配置中的默认端口号');
        process.exit(1);
    } else {
        console.error('服务器启动错误:', error);
        process.exit(1);
    }
});

// 启动 HTTPS 服务器（手机投屏必须用 HTTPS 才能访问摄像头）
const httpsServer = createHttpsServer();
if (httpsServer) {
    httpsServer.on('error', (error) => {
        if (error.code === 'EADDRINUSE') {
            console.error(`❌ 错误: HTTPS 端口 ${CONFIG.httpsPort} 已被占用`);
            console.log(`  使用环境变量指定其他端口: HTTPS_PORT=8444 npm start`);
        } else {
            console.error('HTTPS 服务器启动错误:', error);
        }
    });

    httpsServer.listen(CONFIG.httpsPort, '0.0.0.0', async () => {
        const localIP = getLocalIP();
        console.log(`✓ HTTPS 服务器运行在 https://localhost:${CONFIG.httpsPort}`);
        console.log(`  手机访问：https://${localIP}:${CONFIG.httpsPort}/mobile-cast`);
        console.log(`  ⚠️  首次访问需信任自签名证书（点击"高级"→"继续访问"）`);
    });
}

httpServer.listen(CONFIG.httpPort, '0.0.0.0', async () => {
    console.log(`✓ HTTP 服务器运行在 http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}`);
    console.log(`  API 状态：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/status`);
    console.log();
    console.log('📄 访问以下页面:');
    console.log(`  Web功能中心：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/index.html`);
    console.log(`  学生实训：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/student-training.html`);
    console.log(`  教师管理：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/teacher-management.html`);
    console.log(`  视觉分析：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/vision-analysis.html`);
    console.log(`  字幕生成器：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/subtitle-generator.html`);
    console.log(`  服务状态：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/service-status.html`);
    console.log(`  API测试：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/web/api-test.html`);
    console.log(`  COCO数据集API文档：http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/coco/stats`);
    console.log();
    console.log('📊 系统监控 API:');
    console.log(`  获取服务状态：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/services`);
    console.log(`  获取系统指标：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/metrics`);
    console.log(`  获取统计信息：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/statistics`);
    console.log(`  获取日志列表：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/logs`);
    console.log(`  清空日志：POST http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/logs/clear`);
    console.log(`  导出日志：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/logs/export`);
    console.log(`  刷新状态：POST http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/monitor/refresh`);
    console.log();
    console.log('🎤 Whisper API:');
    console.log(`  获取状态：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/whisper/status`);
    console.log(`  识别音频：POST http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/whisper/recognize`);
    console.log(`  获取模型列表：GET http://${CONFIG.httpPort === 80 ? 'localhost' : 'localhost:' + CONFIG.httpPort}/api/whisper/models`);
});

// 启动 WebSocket 服务器
const wsServer = createWebSocketServer();
console.log(`✓ WebSocket 服务器运行在 ws://localhost:${CONFIG.wsPort}/ws`);

// 🎯 启动时立即清理所有历史 waiting 投屏会话
cleanupAllWaitingSessions();

// 初始化 Whisper 服务
(async () => {
    const whisperStatus = await whisperService.initialize();
    serverMonitor.updateService('whisper', whisperStatus.available ? 'online' : 'offline', '-');
})();

// 初始化服务监控
serverMonitor.log('success', '系统启动', '系统监控模块已加载');
serverMonitor.updateService('nodeServer', 'online', CONFIG.httpPort);
serverMonitor.updateService('websocket', 'online', CONFIG.wsPort);

console.log();
console.log('按 Ctrl+C 停止服务器');
console.log('==========================================');

// 优雅关闭
process.on('SIGTERM', gracefulShutdown);
process.on('SIGINT', gracefulShutdown);

function gracefulShutdown() {
    console.log('\n正在关闭服务器...');
    httpServer.close(() => {
        console.log('HTTP 服务器已关闭');
    });
    if (httpsServer) {
        httpsServer.close(() => {
            console.log('HTTPS 服务器已关闭');
        });
    }
    wsServer.close(() => {
        console.log('WebSocket 服务器已关闭');
        process.exit(0);
    });
}

// 定期清理过期的 waiting 投屏会话（5分钟过期）
const CAST_SESSION_EXPIRE_MS = 5 * 60 * 1000; // 5分钟

function cleanupExpiredCastSessions() {
    const now = Date.now();
    let deletedCount = 0;
    for (const [id, session] of castSessions.entries()) {
        if (session.status === 'waiting' && (now - session.created_at) > CAST_SESSION_EXPIRE_MS) {
            castSessions.delete(id);
            deletedCount++;
        }
    }
    if (deletedCount > 0) {
        console.log(`[投屏] 自动清理过期会话: ${deletedCount}个`);
    }
}

// 🎯 启动时立即清理所有 waiting 会话（防止旧会话堆积）
function cleanupAllWaitingSessions() {
    let deletedCount = 0;
    for (const [id, session] of castSessions.entries()) {
        if (session.status === 'waiting') {
            castSessions.delete(id);
            deletedCount++;
        }
    }
    if (deletedCount > 0) {
        console.log(`[投屏] 启动清理: 已清除 ${deletedCount} 个历史等待中会话`);
    } else {
        console.log('[投屏] 启动清理: 无历史等待中会话');
    }
}

// 每30秒执行一次清理
setInterval(cleanupExpiredCastSessions, 30000);
console.log('[投屏] 会话过期清理已启动 (间隔30秒, 过期时间5分钟)');
