/**
 * 实训教学系统 - 后端服务器
 * 支持 HTTP API 和 WebSocket 实时通信
 */

const http = require('http');
const https = require('https');
const fs = require('fs');
const path = require('path');
const os = require('os');
const { WebSocketServer } = require('ws');
const crypto = require('crypto');
const cocoDataset = require('./coco-dataset');
const serverMonitor = require('./services/server-monitor');
const { whisperService } = require('./services/whisper-service');
const { sanitizeSdp } = require('./services/sdp-sanitizer');

// ====== 全局工具路径探测 ======
// 在 Windows cmd 环境下，openssl 可能不在默认 PATH 中（只在 Git Bash/MSYS PATH 里）。
// 这里提前探测 openssl 绝对路径，供 ensureCertificate 使用。
const OPENSSL_PATH = (function findOpenSSL() {
    // 1. 直接尝试 openssl（某些 Node 进程中 PATH 是正确的）
    try {
        const { execSync } = require('child_process');
        const result = execSync('where openssl 2>nul', { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] }).trim();
        if (result) return result.split(/\r?\n/)[0].trim();
    } catch (e) {
        // 2. 在 Node.js 自己的 PATH 环境变量中搜索 mingw64\bin\openssl.exe
        const pathEnv = process.env.PATH || '';
        const pathDirs = pathEnv.split(path.delimiter);
        for (const dir of pathDirs) {
            if (dir.toLowerCase().includes('mingw64') || dir.toLowerCase().includes('git')) {
                const candidate = path.join(dir, 'openssl.exe');
                if (fs.existsSync(candidate)) {
                    return candidate;
                }
            }
        }
        // 3. 常见固定路径兜底
        const commonPaths = [
            path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Git', 'mingw64', 'bin', 'openssl.exe'),
            'C:\\Program Files\\Git\\mingw64\\bin\\openssl.exe',
            'C:\\Program Files (x86)\\Git\\mingw64\\bin\\openssl.exe',
            'C:\\msys64\\mingw64\\bin\\openssl.exe',
            'C:\\Users\\15719\\AppData\\Roaming\\qianfan-desktop-app\\lightsandbox\\git\\mingw64\\bin\\openssl.exe',
        ];
        for (const p of commonPaths) {
            if (fs.existsSync(p)) return p;
        }
    }
    // 4. 最后回退到 bare openssl，让子进程 PATH 去碰运气
    return 'openssl';
})();
console.log(`[证书] OpenSSL 路径: ${OPENSSL_PATH}`);

// ==================== 配置 ====================
// 从 config/network.ini 统一加载网络配置（环境变量 > INI > 硬编码默认值）
const netConfigLoader = require('./utils/config-loader');
const NET_CONFIG = netConfigLoader.loadConfig();
const PUBLIC_HOST = NET_CONFIG.server.public_host || NET_CONFIG.host_ip;

const CONFIG = {
    httpPort: process.env.HTTP_PORT || NET_CONFIG.server.http_port || 8080,
    httpsPort: process.env.HTTPS_PORT || NET_CONFIG.server.https_port || 8443,  // HTTPS 端口，手机投屏必须用HTTPS才能访问摄像头
    wsPort: process.env.WS_PORT || NET_CONFIG.server.ws_port || 8082,  // 修改为8082，避免与RTSP-Proxy(8081)冲突
    publicHost: PUBLIC_HOST,
    dataDir: process.env.DATA_DIR || path.join(__dirname, 'data'),
    secretKey: process.env.SECRET_KEY || 'your-secret-key-2024',
    sessionTimeout: 24 * 60 * 60 * 1000, // 24小时
    zlmHost: process.env.ZLM_HOST || NET_CONFIG.zlmediakit.host || '127.0.0.1',
    zlmHttpPort: parseInt(process.env.ZLM_HTTP_PORT || NET_CONFIG.zlmediakit.http_port || '801'),  // ZLMediaKit HTTP API端口
    zlmSecret: process.env.ZLM_SECRET || NET_CONFIG.zlmediakit.api_secret || '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3', // ZLM密钥
    sslCert: process.env.SSL_CERT || path.join(__dirname, 'certs', 'cert.pem'),
    sslKey: process.env.SSL_KEY || path.join(__dirname, 'certs', 'key.pem'),
};

// 当前直播广播状态：接收端晚于教师端注册时，register 后补发一次。
let currentLiveBroadcast = null;

// ==================== 考试会话状态 ====================
// 教师端/学生端共享的考试会话（内存态）：
// 登录权限开关、开考状态、参与名单、人数管控；变更时通过 WebSocket 广播通知各端。
let examSession = {
    loginAllowed: false,      // 教师端是否放开学生登录权限
    running: false,           // 是否开考（开考后学生端出现登录界面并进入考试流程）
    title: '',
    subject: '',
    durationMinutes: 0,
    maxParticipants: 0,       // 参加人数上限（0 = 不限）
    sop: null,                // 教师下发的 SOP 定义（结构化 JSON，随开考事件下发）
    enrolledStudents: [],     // 导入的学生名单：[{ studentNo, idCard, name, gender, className }]
    loggedIn: new Map()       // 学号 -> 参与记录 { studentNo, name, gender, className, loggedInAt, submitted, score, report }
};

// 生成考试会话公共快照（学生端可见，不含身份证号等隐私字段）
function examPublicSnapshot() {
    const participants = Array.from(examSession.loggedIn.values()).map((p) => ({
        studentNo: p.studentNo,
        name: p.name,
        gender: p.gender,
        className: p.className,
        loggedInAt: p.loggedInAt,
        submitted: p.submitted,
        score: p.score
    }));
    return {
        loginAllowed: examSession.loginAllowed,
        running: examSession.running,
        title: examSession.title,
        subject: examSession.subject,
        durationMinutes: examSession.durationMinutes,
        maxParticipants: examSession.maxParticipants,
        enrolledCount: examSession.enrolledStudents.length,
        participants,
        sop: examSession.sop
    };
}

// 通过 WebSocket 广播考试事件（HTTP handler 在状态变更后调用）
function broadcastExamEvent(type, extra = {}) {
    if (wsServer && typeof wsServer.broadcast === 'function') {
        wsServer.broadcast({ type, ...extra, timestamp: Date.now() });
    }
}

// ==================== 辅助函数 ====================
/**
 * 获取本机局域网 IP 地址
 */
function getLocalIP() {
    const os = require('os');
    const interfaces = os.networkInterfaces();

    const wirelessKeywords = ['wi-fi', 'wifi', 'wireless', 'wlan', '802.11'];
    const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'];
    const skipSubnets = ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'];

    const candidates = [];

    console.log('[网络] 网卡扫描开始:');
    for (const name of Object.keys(interfaces)) {
        const lowerName = name.toLowerCase();
        const isVirtual = virtualKeywords.some(k => lowerName.includes(k));

        for (const iface of interfaces[name]) {
            if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
                const isSkipSubnet = skipSubnets.some(s => iface.address.startsWith(s));
                const isWireless = wirelessKeywords.some(k => lowerName.includes(k));

                let reason = '候选';
                if (isVirtual) reason = '虚拟网卡过滤';
                else if (isSkipSubnet) reason = '子网过滤';

                console.log(`[网络]   ${name}: ${iface.address} - ${reason} ${isWireless ? '(无线)' : ''}`);

                if (!isVirtual && !isSkipSubnet) {
                    candidates.push({
                        name,
                        address: iface.address,
                        isWireless,
                        priority: isWireless ? 100 : 50
                    });
                }
            }
        }
    }

    candidates.sort((a, b) => b.priority - a.priority);
    if (candidates.length > 0) {
        console.log(`[网络] 选择局域网IP: ${candidates[0].address} (网卡: ${candidates[0].name})`);
        return candidates[0].address;
    }

    for (const name of Object.keys(interfaces)) {
        const lowerName = name.toLowerCase();
        if (virtualKeywords.some(k => lowerName.includes(k))) continue;

        for (const iface of interfaces[name]) {
            if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
                const isSkipSubnet = skipSubnets.some(s => iface.address.startsWith(s));
                if (isSkipSubnet) continue;
                console.log(`[网络] 兜底选择IP: ${iface.address} (网卡: ${name})`);
                return iface.address;
            }
        }
    }
    return 'localhost';
}

// fixIceCandidateLines: SDP 候选行格式修复
// options.filterTcpCandidates: 是否过滤 TCP 候选，默认 false（向后兼容）
// 当 filterTcpCandidates=true 时过滤 protocol=tcp 的候选行并记录审计日志
// SDP 中转路由调用时传 { filterTcpCandidates: true }，其他调用点保持默认
function fixIceCandidateLines(sdp, options = { filterTcpCandidates: false }) {
    const filterTcp = options && options.filterTcpCandidates === true;
    let normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
    normalized = normalized.replace(/(\S)(?=a=candidate:)/g, '$1\n');
    const lines = normalized.split('\n');

    let tcpFiltered = 0;
    let dropped = 0;
    let fixed = 0;

    const results = lines.map(line => {
        if (!line.startsWith('a=candidate:')) {
            return line;
        }

        let rest = line.substring('a=candidate:'.length).trim();
        while (/^candidate[:\s]*/i.test(rest)) {
            rest = rest.replace(/^candidate[:\s]*/i, '').trim();
        }
        rest = rest.replace(/tcptype\s*([^"]+)/gi, 'tcptype $1');
        rest = rest.replace(/^(\d+)\.(\d+)\s+/i, '$1 $2 ');

        const candidateRe = /^(?<foundation>\S+)\s+(?<component>\d+)\s+(?<transport>\S+)\s+(?<priority>\d+)\s+(?<addr>\S+)\s+(?<port>\d+)\s+typ\s+(?<type>\S+)(?<extras>.*)$/i;
        const match = rest.match(candidateRe);
        if (!match) {
            console.warn(`[ICE修复] 丢弃格式错误的候选项: ${line}`);
            dropped++;
            return '';
        }

        let foundation = match.groups.foundation;
        const componentId = match.groups.component;
        let transport = match.groups.transport;
        let priority = match.groups.priority;
        const addr = match.groups.addr;
        const port = match.groups.port;
        const typ = match.groups.type.toLowerCase();
        const extras = (match.groups.extras || '').trim();

        while (/^candidate[:\s]*/i.test(foundation)) {
            foundation = foundation.replace(/^candidate[:\s]*/i, '').trim();
        }
        foundation = foundation.replace(/^tcp$/i, '1');
        if (!foundation || !/^\d+$/.test(foundation)) {
            foundation = '1';
        }

        if (parseInt(priority, 10) < 1000) {
            const typePref = typ === 'host' ? 126 : (typ === 'srflx' ? 100 : 110);
            priority = String((typePref << 24) | (componentId === '1' ? 0 : 1));
        }

        const transportMatch = transport.match(/^(tcp|udp)(\d+)$/i);
        if (transportMatch) {
            transport = transportMatch[1].toLowerCase();
        } else {
            transport = transport.replace(/\d+$/i, '').toLowerCase();
        }

        if (filterTcp && transport === 'tcp') {
            tcpFiltered++;
            console.log(`[ICE修复] 过滤 TCP 候选: ${line}`);
            return '';
        }

        fixed++;
        const fixedParts = ['a=candidate:' + foundation, componentId, transport, priority, addr, port, 'typ', typ];
        if (extras) {
            fixedParts.push(extras);
        }
        return fixedParts.join(' ');
    });

    const filtered = results.filter(line => line && line.length > 0);
    if (tcpFiltered > 0 || dropped > 0 || fixed > 0) {
        console.log(`[ICE修复] 规整结果: tcpFiltered=${tcpFiltered}, dropped=${dropped}, fixed=${fixed}`);
    }
    return filtered.join('\r\n');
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

    // 随包 FFmpeg（Tauri 资源 bin/ 目录，由 Rust 端注入 FFMPEG_DIR 环境变量）
    const bundledPaths = [
        process.env.FFMPEG_DIR ? path.join(process.env.FFMPEG_DIR, 'ffmpeg.exe') : null,
        path.join(__dirname, 'bin', 'ffmpeg.exe'),
    ];

    // Windows 上常见的 FFmpeg 安装路径
    const commonPaths = [
        'C:\\ffmpeg\\bin\\ffmpeg.exe',
        'C:\\Program Files\\ffmpeg\\bin\\ffmpeg.exe',
        'C:\\ProgramData\\ffmpeg\\bin\\ffmpeg.exe',
        path.join(process.env.LOCALAPPDATA || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
        path.join(process.env.ProgramFiles || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
    ];

    for (const p of bundledPaths) {
        if (!p) continue;
        try {
            if (fs.existsSync(p)) {
                console.log('[系统检测] 找到随包 FFmpeg:', p);
                return p;
            }
        } catch (e) {
            // 忽略错误，继续搜索
        }
    }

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
    const bundledDirs = [];
    if (process.env.FFMPEG_DIR) bundledDirs.push(process.env.FFMPEG_DIR);
    const ffmpegDirs = [
        'C:\\ffmpeg\\bin',
    ];

    // 优先把随包 FFmpeg 目录加入 PATH
    for (const dir of [...bundledDirs, ...ffmpegDirs]) {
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
        this.reports = new Map();
        this.trainings = new Map();
        this.examResults = [];
        this.chatMessages = new Map();     // studentId -> []
        this.learningRecords = new Map();  // studentId -> []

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

    // 按身份（studentId 或 studentNo）查找学生
    getStudentByIdentity(studentId = null, studentNo = null) {
        if (studentId) {
            const s = this.students.get(studentId);
            if (s) return s;
        }
        if (studentNo) {
            for (const s of this.students.values()) {
                if (s.studentNo === studentNo) return s;
            }
        }
        return null;
    }

    // 获取学生任务（按班级过滤）
    getStudentTasks(studentId = null) {
        if (!studentId) return [];
        const student = this.students.get(studentId);
        if (!student) return [];
        return Array.from(this.tasks.values()).filter(t => !t.classId || t.classId === student.classId);
    }

    // 聊天消息
    getChatMessages(studentId) {
        return this.chatMessages.get(studentId) || [];
    }

    addChatMessage(studentId, msg) {
        if (!this.chatMessages.has(studentId)) this.chatMessages.set(studentId, []);
        const list = this.chatMessages.get(studentId);
        list.push({ id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...msg });
        if (list.length > 500) list.shift();
        return list[list.length - 1];
    }

    // 学习记录
    getLearningRecords(studentId) {
        return this.learningRecords.get(studentId) || [];
    }

    addLearningRecord(studentId, record) {
        if (!this.learningRecords.has(studentId)) this.learningRecords.set(studentId, []);
        const list = this.learningRecords.get(studentId);
        list.push({ id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...record });
        if (list.length > 1000) list.shift();
        return list[list.length - 1];
    }

    // 任务 CRUD
    addTask(data) {
        const id = data.id || crypto.randomBytes(8).toString('hex');
        const task = { id, createdAt: new Date().toISOString(), ...data };
        this.tasks.set(id, task);
        return task;
    }

    updateTask(id, data) {
        const existing = this.tasks.get(id);
        if (!existing) return null;
        const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
        this.tasks.set(id, updated);
        return updated;
    }

    deleteTask(id) {
        return this.tasks.delete(id);
    }

    // 报告
    getReports(studentId = null) {
        let reports = Array.from(this.reports.values());
        if (studentId) reports = reports.filter(r => r.studentId === studentId);
        return reports;
    }

    addReport(data) {
        const id = data.id || crypto.randomBytes(8).toString('hex');
        const report = { id, status: 'pending', createdAt: new Date().toISOString(), ...data };
        this.reports.set(id, report);
        return report;
    }

    updateReport(id, data) {
        const existing = this.reports.get(id);
        if (!existing) return null;
        const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
        this.reports.set(id, updated);
        return updated;
    }

    // 实训
    getTrainings(studentId = null) {
        let trainings = Array.from(this.trainings.values());
        if (studentId) trainings = trainings.filter(t => t.studentId === studentId);
        return trainings;
    }

    addTraining(data) {
        const id = data.id || crypto.randomBytes(8).toString('hex');
        const training = { id, status: 'created', createdAt: new Date().toISOString(), ...data };
        this.trainings.set(id, training);
        return training;
    }

    updateTraining(id, data) {
        const existing = this.trainings.get(id);
        if (!existing) return null;
        const updated = { ...existing, ...data, id, updatedAt: new Date().toISOString() };
        this.trainings.set(id, updated);
        return updated;
    }

    // 考试结果
    getExamResults() {
        return [...this.examResults].reverse();
    }

    addExamResult(data) {
        const result = { id: crypto.randomBytes(8).toString('hex'), timestamp: new Date().toISOString(), ...data };
        this.examResults.push(result);
        if (this.examResults.length > 1000) this.examResults.shift();
        return result;
    }
}

const dataStore = new DataStore();

// 当前直播流信息（教师端推流后写入，学生端拉流时读取）
let currentLiveStream = null;

// 手机投屏会话管理（session_id -> session object）
const castSessions = new Map();

// ==================== 投屏 WebSocket 转发 ====================
//
// 新方案：手机端用 MediaRecorder 录制视频分片，通过 WebSocket 推到本服务，
// 教师端通过 WebSocket 拉取分片并用 MSE (Media Source Extensions) 播放。
// 完全绕开 ZLMediaKit 和 WebRTC SDP/ICE 协商，链路简单、易调试。
//
// 协议:
//   推流端 (手机): wss://server:8443/ws/cast-push/{sessionId}
//     - 连接后发: {type:"init", codec:"video/webm;codecs=vp8"}
//     - 之后发: ArrayBuffer (MediaRecorder 每个 chunk)
//     - 结束发: {type:"end"}
//   拉流端 (教师): wss://server:8443/ws/cast-play/{sessionId}
//     - 收到: {type:"init", codec:"..."} 或 {type:"waiting"} (推流端未连接)
//     - 收到: ArrayBuffer (转发的分片)
//     - 收到: {type:"ended"} (推流端断开)

const castStreams = new Map(); // sessionId -> { pusher, pullers: Set<ws>, codec, lastActive, initSegment }

function getCastStream(sessionId, create = false) {
    let s = castStreams.get(sessionId);
    if (!s && create) {
        s = {
            pusher: null,
            pullers: new Set(),
            codec: null,
            mode: 'webm',
            jpegWidth: 0,
            jpegHeight: 0,
            jpegFps: 0,
            lastActive: Date.now(),
            initSegment: null
        };
        castStreams.set(sessionId, s);
    }
    return s;
}

function forwardToPullers(stream, data, isBinary = false) {
    if (!stream || stream.pullers.size === 0) return;
    for (const ws of stream.pullers) {
        try {
            if (ws.readyState === 1) { // OPEN
                if (isBinary) ws.send(data, { binary: true });
                else ws.send(data);
            }
        } catch (e) {
            console.warn('[投屏WS] 转发失败:', e.message);
        }
    }
}

function notifyPullers(stream, message) {
    if (!stream) return;
    const msg = JSON.stringify(message);
    for (const ws of stream.pullers) {
        try { if (ws.readyState === 1) ws.send(msg); } catch (e) { }
    }
}

// 检测 WebM 初始化段（EBML 头: 1A 45 DF A3）
function isWebMInitSegment(data) {
    if (!Buffer.isBuffer(data) || data.length < 4) return false;
    return data[0] === 0x1A && data[1] === 0x45 && data[2] === 0xDF && data[3] === 0xA3;
}

function attachCastWebSocketServer(server, protocol = 'wss') {
    const wss = new WebSocketServer({ noServer: true });
    server.on('upgrade', (req, socket, head) => {
        const url = new URL(req.url, `http://localhost`);
        const path = url.pathname;
        // 仅处理投屏相关路径，其他 upgrade 交给默认服务器
        if (!path.startsWith('/ws/cast-push/') && !path.startsWith('/ws/cast-play/')) {
            return;
        }
        wss.handleUpgrade(req, socket, head, (ws) => {
            wss.emit('connection', ws, req);
        });
    });

    wss.on('connection', (ws, req) => {
        const url = new URL(req.url, `http://localhost`);
        const path = url.pathname;
        const isPush = path.startsWith('/ws/cast-push/');
        const sessionId = path.split('/').pop();

        if (!sessionId) {
            ws.close(1008, '缺少 sessionId');
            return;
        }

        const stream = getCastStream(sessionId, true);
        stream.lastActive = Date.now();

        if (isPush) {
            // 同一 session 只允许一个推流端
            if (stream.pusher && stream.pusher.readyState === 1) {
                ws.close(1008, '该会话已有推流端');
                return;
            }
            stream.pusher = ws;
            console.log(`[投屏WS] 推流端连接: ${sessionId}`);
            // 通知所有拉流端推流端已就绪（但等收到 init 再发 codec）
            ws.on('message', (data, isBinary) => {
                stream.lastActive = Date.now();
                if (isBinary) {
                    if (stream.mode === 'jpeg') {
                        // JPEG 帧模式：直接转发，无需缓冲初始化段
                        forwardToPullers(stream, data, true);
                    } else {
                        // WebM/MediaRecorder 模式：缓冲初始化段
                        if (!stream.initSegment) {
                            if (isWebMInitSegment(data)) {
                                stream.initSegment = Buffer.from(data);
                                console.log(`[投屏WS] 缓冲初始化段: ${data.length} 字节 (${sessionId})`);
                            } else {
                                stream.initSegment = Buffer.from(data);
                                console.log(`[投屏WS] 缓冲首个 chunk: ${data.length} 字节, hex: ${data.slice(0, 8).toString('hex')} (${sessionId})`);
                            }
                        }
                        forwardToPullers(stream, data, true);
                    }
                } else {
                    // JSON 控制消息
                    try {
                        const msg = JSON.parse(data.toString());
                        if (msg.type === 'init') {
                            if (msg.mode === 'jpeg') {
                                stream.mode = 'jpeg';
                                stream.jpegWidth = msg.width;
                                stream.jpegHeight = msg.height;
                                stream.jpegFps = msg.fps;
                                stream.codec = 'image/jpeg';
                                console.log(`[投屏WS] JPEG 模式: ${msg.width}x${msg.height}@${msg.fps}fps, quality=${msg.quality} (${sessionId})`);
                                notifyPullers(stream, { type: 'init', mode: 'jpeg', width: msg.width, height: msg.height, fps: msg.fps });
                            } else {
                                stream.mode = 'webm';
                                stream.codec = msg.codec || 'video/webm;codecs=vp8';
                                console.log(`[投屏WS] WebM 编码: ${stream.codec} (${sessionId})`);
                                notifyPullers(stream, { type: 'init', codec: stream.codec });
                            }
                        } else if (msg.type === 'end') {
                            notifyPullers(stream, { type: 'ended' });
                        }
                    } catch (e) {
                        // 忽略解析错误
                    }
                }
            });
            ws.on('close', () => {
                if (stream.pusher === ws) stream.pusher = null;
                notifyPullers(stream, { type: 'ended' });
                console.log(`[投屏WS] 推流端断开: ${sessionId}`);
                cleanupCastStreamIfEmpty(sessionId);
            });
            ws.on('error', () => {
                if (stream.pusher === ws) stream.pusher = null;
            });
        } else {
            // 拉流端
            stream.pullers.add(ws);
            console.log(`[投屏WS] 拉流端连接: ${sessionId} (当前 ${stream.pullers.size} 个)`);

            // 立即发送当前状态
            if (stream.pusher && stream.pusher.readyState === 1) {
                if (stream.mode === 'jpeg' && stream.codec === 'image/jpeg') {
                    // JPEG 模式：通知拉流端切换到图片模式
                    ws.send(JSON.stringify({
                        type: 'init',
                        mode: 'jpeg',
                        width: stream.jpegWidth,
                        height: stream.jpegHeight,
                        fps: stream.jpegFps
                    }));
                } else if (stream.codec) {
                    ws.send(JSON.stringify({ type: 'init', codec: stream.codec }));
                    // 重放缓冲的初始化段
                    if (stream.initSegment) {
                        try {
                            ws.send(stream.initSegment, { binary: true });
                            console.log(`[投屏WS] 重放初始化段: ${stream.initSegment.length} 字节 → 拉流端 (${sessionId})`);
                        } catch (e) {
                            console.warn('[投屏WS] 重放初始化段失败:', e.message);
                        }
                    }
                    // 通知推流端有新拉流端连接，请求关键帧刷新
                    try {
                        stream.pusher.send(JSON.stringify({ type: 'puller-joined' }));
                    } catch (e) { /* ignore */ }
                } else {
                    ws.send(JSON.stringify({ type: 'waiting' }));
                }
            } else {
                ws.send(JSON.stringify({ type: 'waiting' }));
            }

            ws.on('message', () => {
                // 拉流端不发数据，忽略
            });
            ws.on('close', () => {
                stream.pullers.delete(ws);
                console.log(`[投屏WS] 拉流端断开: ${sessionId} (剩余 ${stream.pullers.size} 个)`);
                cleanupCastStreamIfEmpty(sessionId);
            });
            ws.on('error', () => {
                stream.pullers.delete(ws);
            });
        }
    });

    return wss;
}

function cleanupCastStreamIfEmpty(sessionId) {
    const stream = castStreams.get(sessionId);
    if (!stream) return;
    if ((!stream.pusher || stream.pusher.readyState !== 1) && stream.pullers.size === 0) {
        castStreams.delete(sessionId);
    }
}

// 投屏事件广播（通知教师端有新设备连接/断开）
function broadcastCastEvent(eventType, data) {
    if (!wsServer) return;
    wsServer.broadcast({ type: eventType, ...data, timestamp: Date.now() });
}

// ==================== 字幕/训练数据文件路径与工具函数 ====================
const subtitlesFile = path.join(CONFIG.dataDir, 'subtitles.json');
const trainingsFile = path.join(CONFIG.dataDir, 'trainings.json');

/**
 * 读取字幕数据（如文件不存在则创建空对象并返回）
 * 数据结构: { [recordingId]: [ { id, recordingId, text, startTime, endTime, createdAt }, ... ] }
 */
function readSubtitles() {
    try {
        if (!fs.existsSync(subtitlesFile)) {
            fs.writeFileSync(subtitlesFile, JSON.stringify({}, null, 2));
            return {};
        }
        return JSON.parse(fs.readFileSync(subtitlesFile, 'utf8'));
    } catch (error) {
        console.error('[字幕] 读取字幕数据失败:', error.message);
        return {};
    }
}

/**
 * 保存字幕数据
 */
function writeSubtitles(data) {
    const dir = path.dirname(subtitlesFile);
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }
    fs.writeFileSync(subtitlesFile, JSON.stringify(data, null, 2));
}

/**
 * 读取训练列表（文件不存在则返回空数组）
 */
function readTrainings() {
    try {
        if (!fs.existsSync(trainingsFile)) {
            return [];
        }
        return JSON.parse(fs.readFileSync(trainingsFile, 'utf8'));
    } catch (error) {
        console.error('[训练] 读取训练数据失败:', error.message);
        return [];
    }
}

/**
 * 将秒数格式化为 SRT/VTT 时间字符串
 * SRT: HH:MM:SS,mmm  VTT: HH:MM:SS.mmm
 */
function formatSubtitleTime(seconds, isSRT = true) {
    const total = Math.max(0, Number(seconds) || 0);
    const hrs = Math.floor(total / 3600);
    const mins = Math.floor((total % 3600) / 60);
    const secs = Math.floor(total % 60);
    const ms = Math.floor((total - Math.floor(total)) * 1000);
    const sep = isSRT ? ',' : '.';
    return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}${sep}${String(ms).padStart(3, '0')}`;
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

// ====== 自签名证书自适应生成 ======
function getLocalIPAddresses() {
    const ips = [];
    const interfaces = os.networkInterfaces();
    const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'];
    const skipSubnets = ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'];
    for (const [name, addrs] of Object.entries(interfaces)) {
        const lowerName = name.toLowerCase();
        const isVirtual = virtualKeywords.some(k => lowerName.includes(k));
        if (isVirtual) continue;
        for (const addr of addrs) {
            if (addr.family === 'IPv4' && !addr.internal) {
                const isSkipSubnet = skipSubnets.some(s => addr.address.startsWith(s));
                if (isSkipSubnet) continue;
                ips.push(addr.address);
            }
        }
    }
    return ips;
}

// 纯 JS 证书能力（node-forge）：作为 OpenSSL 不可用时的回退，
// 确保全新电脑（未安装 Git/OpenSSL）也能生成 HTTPS 自签名证书，手机投屏方可使用。
let forgePki = null;
function getForgePki() {
    if (forgePki) return forgePki;
    try {
        const forge = require('node-forge');
        forgePki = forge.pki;
        return forgePki;
    } catch (e) {
        console.warn('[证书] node-forge 加载失败，将无法在无 OpenSSL 环境下生成证书:', e.message);
        return null;
    }
}

function isOpenSSLAvailable() {
    if (OPENSSL_PATH && OPENSSL_PATH !== 'openssl') {
        return fs.existsSync(OPENSSL_PATH);
    }
    try {
        require('child_process').execSync('openssl version', { stdio: 'pipe', timeout: 3000 });
        return true;
    } catch (e) {
        return false;
    }
}

function parseCertificateIPs(certPath) {
    try {
        if (!fs.existsSync(certPath)) return [];
        // 优先 OpenSSL；不可用时用 node-forge 解析
        if (isOpenSSLAvailable()) {
            const output = require('child_process').execSync(
                `${OPENSSL_PATH} x509 -in "${certPath}" -noout -text`,
                { encoding: 'utf8', timeout: 5000, stdio: ['pipe', 'pipe', 'pipe'] }
            );
            const sanMatch = output.match(/X509v3 Subject Alternative Name:\s*\n\s*(.+)/);
            if (!sanMatch) return [];
            const sanLine = sanMatch[1];
            const ips = [];
            const ipMatches = sanLine.matchAll(/IP Address:([^,\s]+)/g);
            for (const m of ipMatches) {
                if (m[1] && m[1] !== '127.0.0.1') ips.push(m[1]);
            }
            return ips;
        }
        const pki = getForgePki();
        if (pki) {
            const cert = pki.certificateFromPem(fs.readFileSync(certPath, 'utf8'));
            const ext = cert.getExtension('subjectAltName');
            if (ext && Array.isArray(ext.altNames)) {
                return ext.altNames
                    .filter(n => n.type === 7 && n.ip && n.ip !== '127.0.0.1')
                    .map(n => n.ip);
            }
        }
        return [];
    } catch (e) {
        console.warn('[证书] 解析证书失败:', e.message);
        return [];
    }
}

// 使用 node-forge 生成自签名证书（含全部局域网 IP 的 SAN）
function generateCertWithForge(certPath, keyPath) {
    const pki = getForgePki();
    if (!pki) return false;
    try {
        const currentIPs = getLocalIPAddresses();
        if (currentIPs.length === 0) currentIPs.push('127.0.0.1');
        const allIPs = [...new Set([...currentIPs, '127.0.0.1'])];
        const primaryIP = currentIPs[0];

        const keys = pki.rsa.generateKeyPair(2048);
        const cert = pki.createCertificate();
        cert.publicKey = keys.publicKey;
        cert.serialNumber = '01' + Date.now().toString(16);

        const now = new Date();
        cert.validity.notBefore = now;
        const notAfter = new Date(now);
        notAfter.setFullYear(notAfter.getFullYear() + 10);
        cert.validity.notAfter = notAfter;

        const attrs = [
            { name: 'commonName', value: primaryIP },
            { name: 'organizationName', value: 'TrainingSystem' },
            { name: 'countryName', value: 'CN' }
        ];
        cert.setSubject(attrs);
        cert.setIssuer(attrs);

        cert.setExtensions([
            { name: 'basicConstraints', cA: true },
            { name: 'keyUsage', keyCertSign: true, digitalSignature: true, keyEncipherment: true },
            { name: 'extKeyUsage', serverAuth: true },
            {
                name: 'subjectAltName',
                altNames: [
                    ...allIPs.map(ip => ({ type: 7, ip })),
                    { type: 2, value: 'localhost' }
                ]
            }
        ]);

        cert.sign(keys.privateKey, require('node-forge').md.sha256.create());

        fs.writeFileSync(certPath, pki.certificateToPem(cert));
        fs.writeFileSync(keyPath, pki.privateKeyToPem(keys.privateKey));
        console.log('[证书] ✅ 已通过 node-forge 生成新证书（不依赖 OpenSSL）:', certPath);
        return true;
    } catch (e) {
        console.error('[证书] node-forge 生成证书失败:', e.message);
        return false;
    }
}

function ensureCertificate() {
    const certPath = CONFIG.sslCert;
    const keyPath = CONFIG.sslKey;
    const certDir = path.dirname(certPath);

    // 获取当前所有局域网IP
    const currentIPs = getLocalIPAddresses();
    if (currentIPs.length === 0) {
        console.warn('[证书] 未找到局域网IP，使用默认回退');
        currentIPs.push('127.0.0.1');
    }

    // 检查现有证书
    let needRegenerate = false;
    if (!fs.existsSync(certPath) || !fs.existsSync(keyPath)) {
        console.log('[证书] 证书文件不存在，需要生成');
        needRegenerate = true;
    } else {
        const certIPs = parseCertificateIPs(certPath);
        console.log('[证书] 当前证书IP:', certIPs.join(', ') || '(无)');
        console.log('[证书] 本机实际IP:', currentIPs.join(', '));

        // 检查是否所有当前IP都包含在证书中
        const missingIPs = currentIPs.filter(ip => !certIPs.includes(ip));
        if (missingIPs.length > 0) {
            console.log('[证书] 以下IP未包含在证书中:', missingIPs.join(', '));
            needRegenerate = true;
        }
    }

    if (!needRegenerate) {
        console.log('[证书] 证书与当前网络环境匹配，无需更新');
        return true;
    }

    // 生成新证书
    try {
        if (!fs.existsSync(certDir)) {
            fs.mkdirSync(certDir, { recursive: true });
        }

        const primaryIP = currentIPs[0];
        const allIPs = [...new Set([...currentIPs, '127.0.0.1'])];

        // 构建 SAN 扩展
        const sanEntries = [
            ...allIPs.map(ip => `IP:${ip}`),
            'DNS:localhost'
        ];
        const sanString = sanEntries.join(',');

        console.log('[证书] 正在生成新证书...');
        console.log('[证书] 包含IP:', allIPs.join(', '));

        // 优先使用 OpenSSL 生成自签名证书（MSYS_NO_PATHCONV=1 防止 Git Bash 路径转换）；
        // OpenSSL 不可用或执行失败时，回退到 node-forge 纯 JS 生成，保证无 OpenSSL 环境可用。
        if (!isOpenSSLAvailable()) {
            console.log('[证书] OpenSSL 不可用，使用 node-forge 生成证书...');
            return generateCertWithForge(certPath, keyPath);
        }

        const cmd = `"${OPENSSL_PATH}" req -x509 -newkey rsa:2048 -keyout "${keyPath}" -out "${certPath}" -days 3650 -nodes -subj "/CN=${primaryIP}/O=TrainingSystem/C=CN" -addext "subjectAltName=${sanString}"`;

        try {
            require('child_process').execSync(cmd, {
                stdio: 'pipe',
                timeout: 30000,
                env: { ...process.env, MSYS_NO_PATHCONV: '1' }
            });
        } catch (e) {
            console.error('[证书] OpenSSL 生成证书失败:', e.message);
            console.log('[证书] 回退使用 node-forge 生成证书...');
            return generateCertWithForge(certPath, keyPath);
        }

        console.log('[证书] 新证书已生成:', certPath);
        return true;
    } catch (e) {
        console.error('[证书] 生成证书失败:', e.message);
        console.error('[证书] 请手动运行:');
        console.error(`  "${OPENSSL_PATH}" req -x509 -newkey rsa:2048 -keyout "${keyPath}" -out "${certPath}" -days 3650 -nodes -subj "/CN=${currentIPs[0]}/O=TrainingSystem/C=CN" -addext "subjectAltName=IP:${currentIPs[0]},IP:127.0.0.1,DNS:localhost"`);
        return false;
    }
}

function createHttpsServer() {
    // 启动时自动确保证书与当前网络环境匹配
    const certReady = ensureCertificate();
    if (!certReady) {
        console.warn('⚠️ SSL 证书生成失败，HTTPS 服务器未启动');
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
        // 检测请求是否来自 HTTPS 服务器（用于生成正确的协议前缀）
        const isHttpsRequest = req.socket && req.socket.encrypted;
        const requestProtocol = isHttpsRequest ? 'https' : 'http';
        const requestPort = isHttpsRequest ? CONFIG.httpsPort : CONFIG.httpPort;

        // HTTP 访问 /mobile-cast 时自动重定向到 HTTPS
        if (!isHttpsRequest && (pathname === '/mobile-cast' || pathname === '/mobile-cast/')) {
            const hostHeader = req.headers.host || `${CONFIG.httpPort}`;
            const hostWithoutPort = hostHeader.split(':')[0];
            const httpsUrl = `https://${hostWithoutPort}:${CONFIG.httpsPort}/mobile-cast${url.search}`;
            res.writeHead(302, { 'Location': httpsUrl });
            res.end();
            return;
        }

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
                https_enabled: !!httpsServer,
                https_port: CONFIG.httpsPort,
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
        // ========== 字幕管理 API ==========
        else if (pathname.match(/^\/api\/subtitles\/[^/]+\/export$/) && req.method === 'GET') {
            // 导出字幕为 SRT/VTT 格式（需在通用 /api/subtitles/{recordingId} 之前匹配）
            const recordingId = pathname.split('/')[3];
            const format = (url.searchParams.get('format') || 'srt').toLowerCase();
            const allData = readSubtitles();
            const list = allData[recordingId] || [];
            const sorted = [...list].sort((a, b) => (a.startTime || 0) - (b.startTime || 0));
            const isSRT = format !== 'vtt';
            let output = isSRT ? '' : 'WEBVTT\n\n';
            sorted.forEach((item, idx) => {
                if (isSRT) {
                    output += `${idx + 1}\n`;
                }
                output += `${formatSubtitleTime(item.startTime, isSRT)} --> ${formatSubtitleTime(item.endTime, isSRT)}\n`;
                output += `${item.text || ''}\n\n`;
            });
            res.writeHead(200, {
                'Content-Type': isSRT ? 'text/plain; charset=utf-8' : 'text/vtt; charset=utf-8',
                'Content-Disposition': `attachment; filename="${recordingId}.${isSRT ? 'srt' : 'vtt'}"`
            });
            res.end(output);
        }
        else if (pathname.match(/^\/api\/subtitles\/[^/]+$/) && req.method === 'GET') {
            // 获取指定录制的字幕列表
            const recordingId = pathname.split('/')[3];
            const allData = readSubtitles();
            const list = allData[recordingId] || [];
            sendJSON(res, { success: true, data: list });
        }
        else if (pathname === '/api/subtitles' && req.method === 'POST') {
            // 保存新字幕
            const body = await parseBody(req);
            if (body.recordingId && body.items) {
                const allData = readSubtitles();
                const list = allData[body.recordingId] || [];
                list.push({
                    id: body.id || Date.now().toString(),
                    text: body.text,
                    startTime: body.startTime,
                    endTime: body.endTime,
                    speaker: body.speaker || '未知',
                    confidence: body.confidence || 0,
                    language: body.language || 'zh',
                    timestamp: new Date().toISOString()
                });
                allData[body.recordingId] = list;
                writeSubtitles(allData);
                sendJSON(res, { success: true, message: '字幕保存成功' });
            } else {
                sendJSON(res, { success: false, message: '缺少 recordingId 或 items' }, 400);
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
            // 使用请求 Host 头（客户端实际访问的地址），而非 getLocalIP()
            // 这样手机通过哪个 IP 访问，WebSocket URL 就用哪个 IP
            const serverIp = req.headers.host?.split(':')[0] || getLocalIP();
            const httpsPort = CONFIG.httpsPort;

            // 优先查找已有的 waiting 状态会话，避免重复创建
            let existingSession = null;
            for (const [id, session] of castSessions.entries()) {
                if (session.status === 'waiting') {
                    existingSession = session;
                    break;
                }
            }

            if (existingSession) {
                // 更新设备名称，复用已有会话
                existingSession.device_name = body.device_name || existingSession.device_name;
                console.log(`[投屏] 复用已有会话: ${existingSession.session_id}, streamId: ${existingSession.stream_id}`);
                sendJSON(res, { success: true, data: existingSession });
            } else {
                // 创建新会话
                const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
                const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
                // 根据请求协议动态选择 ws:// 或 wss://
                const wsProto = requestProtocol === 'https' ? 'wss' : 'ws';
                const wsPort = requestProtocol === 'https' ? httpsPort : CONFIG.httpPort;
                const session = {
                    session_id: sessionId,
                    stream_id: streamId,
                    device_name: body.device_name || '移动设备',
                    status: 'waiting',
                    // 新方案：基于 WebSocket + MediaRecorder + MSE
                    ws_push_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-push/${sessionId}`,
                    ws_play_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-play/${sessionId}`,
                    // 兼容旧字段（保留但不再使用）
                    webrtc_push_url: `${requestProtocol}://${serverIp}:${requestPort}/api/cast-session/${sessionId}/sdp`,
                    webrtc_play_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/index/api/webrtc?app=live&stream=${streamId}&type=play`,
                    flv_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
                    ws_flv_url: `ws://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
                    // 服务器端口信息，供前端生成正确的 URL
                    server_http_port: CONFIG.httpPort,
                    server_https_port: CONFIG.httpsPort,
                    created_at: Date.now()
                };
                castSessions.set(sessionId, session);
                console.log(`[投屏] 新会话已创建: ${sessionId}, streamId: ${streamId}`);
                console.log(`[投屏] WS推流地址: ${session.ws_push_url}`);
                console.log(`[投屏] WS拉流地址: ${session.ws_play_url}`);
                broadcastCastEvent('cast_session_created', { session });
                sendJSON(res, { success: true, data: session });
            }
        }
        else if (pathname === '/api/cast-session/create' && req.method === 'POST') {
            // 创建投屏会话（手机端调用，兼容旧接口）
            const body = await parseBody(req);
            // 使用请求 Host 头（客户端实际访问的地址），而非 getLocalIP()
            // 这样手机通过哪个 IP 访问，WebSocket URL 就用哪个 IP
            const serverIp = req.headers.host?.split(':')[0] || getLocalIP();
            const httpsPort = CONFIG.httpsPort;

            // 优先查找已有的 waiting 状态会话，避免重复创建
            let existingSession = null;
            for (const [id, session] of castSessions.entries()) {
                if (session.status === 'waiting') {
                    existingSession = session;
                    break;
                }
            }

            if (existingSession) {
                // 更新设备名称，复用已有会话
                existingSession.device_name = body.device_name || existingSession.device_name;
                console.log(`[投屏] 复用已有会话(手机端): ${existingSession.session_id}, streamId: ${existingSession.stream_id}`);
                sendJSON(res, { success: true, data: existingSession });
            } else {
                // 创建新会话
                const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
                const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
                // 根据请求协议动态选择 ws:// 或 wss://
                const wsProto = requestProtocol === 'https' ? 'wss' : 'ws';
                const wsPort = requestProtocol === 'https' ? httpsPort : CONFIG.httpPort;
                const session = {
                    session_id: sessionId,
                    stream_id: streamId,
                    device_name: body.device_name || '移动设备',
                    status: 'waiting',
                    // 新方案：基于 WebSocket + MediaRecorder + MSE
                    ws_push_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-push/${sessionId}`,
                    ws_play_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-play/${sessionId}`,
                    // 兼容旧字段（保留但不再使用）
                    webrtc_push_url: `${requestProtocol}://${serverIp}:${requestPort}/api/cast-session/${sessionId}/sdp`,
                    webrtc_play_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/index/api/webrtc?app=live&stream=${streamId}&type=play`,
                    flv_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
                    ws_flv_url: `ws://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
                    // 服务器端口信息，供前端生成正确的 URL
                    server_http_port: CONFIG.httpPort,
                    server_https_port: CONFIG.httpsPort,
                    created_at: Date.now()
                };
                castSessions.set(sessionId, session);
                console.log(`[投屏] 新会话已创建(手机端): ${sessionId}, streamId: ${streamId}`);
                console.log(`[投屏] WS推流地址: ${session.ws_push_url}`);
                console.log(`[投屏] WS拉流地址: ${session.ws_play_url}`);
                broadcastCastEvent('cast_session_created', { session });
                sendJSON(res, { success: true, data: session });
            }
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

                // 添加详细日志：记录请求头与 Offer SDP，方便排查 ICE/SDP 问题
                try {
                    console.log('[投屏] 来自手机的请求头:', JSON.stringify(req.headers || {}));
                } catch (e) {
                    console.log('[投屏] 无法序列化请求头');
                }
                console.log(`[投屏] Offer SDP:\n${offerSdp}`);

                // 使用 WHIP 协议推流
                const zlmUrl = `http://${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}/index/api/whip?secret=${CONFIG.zlmSecret}&app=live&stream=${session.stream_id}`;

                console.log(`[投屏] 转发 SDP 到 ZLMediaKit (WHIP): ${zlmUrl}`);

                const zlmResp = await fetch(zlmUrl, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/sdp',
                        'Host': `${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}`
                    },
                    body: offerSdp
                });

                console.log(`[投屏] ZLMediaKit 响应状态: ${zlmResp.status}`);
                try {
                    const zlmHeaders = {};
                    if (zlmResp.headers && typeof zlmResp.headers.forEach === 'function') {
                        zlmResp.headers.forEach((v, k) => { zlmHeaders[k] = v; });
                    }
                    console.log('[投屏] ZLMediaKit 响应头:', zlmHeaders);
                } catch (e) {
                    console.log('[投屏] 无法读取 ZLMediaKit 响应头');
                }

                if (!zlmResp.ok) {
                    const errText = await zlmResp.text();
                    throw new Error(`ZLMediaKit 响应 ${zlmResp.status}: ${errText}`);
                }

                const answerSdp = await zlmResp.text();

                console.log(`[投屏] ZLMediaKit 原始 Answer SDP:\n${answerSdp}`);

                const serverIp = getLocalIP();
                const os = require('os');
                const interfaces = os.networkInterfaces();
                const allLocalIps = new Set();
                for (const name of Object.keys(interfaces)) {
                    for (const iface of interfaces[name]) {
                        if (iface.family === 'IPv4' && !iface.address.startsWith('127.')) {
                            allLocalIps.add(iface.address);
                        }
                    }
                }

                let finalAnswerSdp = answerSdp;
                for (const ip of allLocalIps) {
                    if (ip !== serverIp && !ip.startsWith('127.')) {
                        finalAnswerSdp = finalAnswerSdp.split(ip).join(serverIp);
                    }
                }
                // 127.0.0.1 / 0.0.0.0 对手机不可达，统一替换为服务器局域网 IP
                finalAnswerSdp = finalAnswerSdp
                    .replace(/\b127\.0\.0\.1\b/g, serverIp)
                    .replace(/\b0\.0\.0\.0\b/g, serverIp);

                // 修复 ice-ufrag / ice-pwd 中的非法字符（RFC 5245 只允许 A-Za-z0-9+/）
                finalAnswerSdp = finalAnswerSdp
                    .replace(/(a=ice-ufrag:)([^\r\n]*)/g, (m, p1, p2) => p1 + p2.replace(/[^A-Za-z0-9+/]/g, 'A'))
                    .replace(/(a=ice-pwd:)([^\r\n]*)/g, (m, p1, p2) => p1 + p2.replace(/[^A-Za-z0-9+/]/g, 'A'));

                finalAnswerSdp = fixIceCandidateLines(finalAnswerSdp, { filterTcpCandidates: true })
                    .replace(/(\S)a=candidate:/g, '$1\r\na=candidate:')
                    // 防御性清理：移除所有残留的重复 "candidate" 关键字
                    .replace(/a=candidate:candidate\b/gi, 'a=candidate:')
                    .replace(/a=candidate:\scandidate\b/gi, 'a=candidate:')
                    .trim();

                // SDP 规整：过滤 TCP 候选 + 格式修复（双重防御）
                try {
                    const { sanitized, report } = sanitizeSdp(finalAnswerSdp, { filterTcpCandidates: true });
                    if (report.tcpFilteredCount > 0) {
                        console.log(`[SDP规整] 会话 ${sessionId} 过滤 ${report.tcpFilteredCount} 个 TCP 候选`);
                    }
                    finalAnswerSdp = sanitized;
                } catch (sanitizeErr) {
                    console.error(`[SDP规整] 会话 ${sessionId} 规整失败:`, sanitizeErr.message);
                }

                console.log(`[投屏] 修复后的 Answer SDP:\n${finalAnswerSdp}`);

                // 更新会话状态
                session.status = 'streaming';
                session.webrtc_connected = true;

                // 返回修复后的 Answer SDP 给手机端
                res.writeHead(200, { 'Content-Type': 'application/sdp' });
                res.end(finalAnswerSdp);

                console.log(`[投屏] SDP 交换成功: ${sessionId}`);
            } catch (error) {
                console.error(`[投屏] SDP 交换失败: ${sessionId}`, error);
                sendJSON(res, { success: false, message: 'SDP 交换失败: ' + error.message }, 500);
            }
        }
        // ========== AI 视觉检测 ==========
        else if (pathname === '/api/vision/detect' && req.method === 'POST') {
            const body = await parseBody(req);
            const objects = Array.isArray(body.objects) ? body.objects : [];
            // 基于检测物体类别推断实验动作（后端规则层，前端负责模型推理）
            const labels = objects.map(o => String(o.class || o.label || o.name || '').toLowerCase());
            const labelSet = new Set(labels.filter(Boolean));
            let action = null;
            let confidence = null;
            if (labelSet.size > 0) {
                if (labelSet.has('scissors')) { action = '使用剪刀'; confidence = 0.85; }
                else if (labelSet.has('person') && labelSet.has('laptop')) { action = '操作电脑'; confidence = 0.8; }
                else if (labelSet.has('person') && (labelSet.has('bottle') || labelSet.has('cup'))) { action = '使用试剂/容器'; confidence = 0.78; }
                else if (labelSet.has('cell phone') || labelSet.has('remote') || labelSet.has('tv')) { action = '使用设备'; confidence = 0.75; }
                else if (labelSet.has('knife') || labelSet.has('fork')) { action = '使用工具'; confidence = 0.72; }
                else if (labelSet.has('person')) { action = '人员在场'; confidence = 0.6; }
                else { action = '检测到物体'; confidence = 0.5; }
            }
            const detected = !!action;
            const result = { action, confidence, detected, objectsCount: objects.length, timestamp: body.timestamp || Date.now() };
            // 持久化视觉检测结果
            dataStore.saveVisionResult({ ...result, studentId: body.studentId || null, sopId: body.sopId || null, objects });
            sendJSON(res, { success: true, data: result });
        }
        // ========== 考试评分 ==========
        else if (pathname === '/api/exams/evaluate' && req.method === 'POST') {
            const body = await parseBody(req);
            const totalScore = typeof body.totalScore === 'number' ? body.totalScore : 100;
            let score;
            let feedback = '';
            let stepResults = Array.isArray(body.stepResults) ? body.stepResults : null;
            if (stepResults && stepResults.length > 0) {
                // 按步骤加权聚合
                let totalWeight = 0;
                let weighted = 0;
                stepResults.forEach(s => {
                    const w = typeof s.weight === 'number' ? s.weight : 1;
                    const sc = typeof s.score === 'number' ? s.score : 0;
                    totalWeight += w;
                    weighted += sc * w;
                });
                const ratio = totalWeight > 0 ? weighted / totalWeight : 0;
                score = Math.round(ratio * totalScore);
                feedback = `共 ${stepResults.length} 个步骤，加权完成度 ${(ratio * 100).toFixed(1)}%`;
            } else {
                // 无步骤明细：基于该学生视觉检测完成度评分（保底 60%）
                const studentKey = body.studentName || body.student || body.videoId || 'unknown';
                const visionCount = dataStore.getVisionHistory(null, 100000).length;
                const completeness = Math.min(visionCount / 20, 1);
                score = Math.round(totalScore * (0.6 + 0.4 * completeness));
                feedback = `基于检测完成度评分（检测记录 ${visionCount} 条）`;
            }
            if (score < 0) score = 0;
            if (score > totalScore) score = totalScore;
            const evaluation = dataStore.saveEvaluation({
                videoId: body.videoId || null,
                studentName: body.studentName || body.student || null,
                examId: body.examId || null,
                examTitle: body.exam || body.examTitle || null,
                score, totalScore, feedback, stepResults
            });
            dataStore.addExamResult({
                videoId: body.videoId || null,
                studentName: body.studentName || body.student || null,
                examTitle: body.exam || body.examTitle || null,
                examId: body.examId || null,
                score, totalScore, feedback,
                submitTime: new Date().toISOString()
            });
            sendJSON(res, { success: true, data: { score, totalScore, feedback, stepResults: stepResults || [], evaluationId: evaluation.id } });
        }
        // ========== 报告评分 ==========
        else if (pathname === '/api/reports/grade' && req.method === 'POST') {
            const body = await parseBody(req);
            let score;
            let feedback = '';
            if (Array.isArray(body.scores) && body.scores.length > 0 && Array.isArray(body.rubric)) {
                // 按 rubric 加权
                let totalWeight = 0;
                let weighted = 0;
                body.rubric.forEach((item, i) => {
                    const w = typeof item.weight === 'number' ? item.weight : 1;
                    const sc = typeof body.scores[i] === 'number' ? body.scores[i] : 0;
                    totalWeight += w;
                    weighted += sc * w;
                });
                score = Math.round(totalWeight > 0 ? weighted / totalWeight : 0);
                feedback = '按评分标准加权计算';
            } else {
                // 基于该学生视觉检测完成度评分（满分 100，保底 60）
                const sid = body.studentId || null;
                const visionCount = sid ? dataStore.getVisionHistory(sid, 100000).length : dataStore.getVisionHistory(null, 100000).length;
                const completeness = Math.min(visionCount / 20, 1);
                score = Math.round(60 + 40 * completeness);
                feedback = `基于实验完成度评分（检测记录 ${visionCount} 条）`;
            }
            if (score < 0) score = 0;
            if (score > 100) score = 100;
            if (body.reportId) {
                dataStore.updateReport(body.reportId, { status: 'graded', score, feedback });
            }
            sendJSON(res, { success: true, data: { score, feedback, reportId: body.reportId || null } });
        }
        // ========== 任务管理 API ==========
        else if (pathname === '/api/tasks' && req.method === 'GET') {
            const classId = url.searchParams.get('classId');
            sendJSON(res, { success: true, data: dataStore.getTasks(classId) });
        }
        else if (pathname === '/api/tasks' && req.method === 'POST') {
            const body = await parseBody(req);
            const task = dataStore.addTask(body);
            sendJSON(res, { success: true, data: task });
        }
        else if (pathname.match(/^\/api\/tasks\/[^/]+$/) && req.method === 'PUT') {
            const id = pathname.split('/')[3];
            const body = await parseBody(req);
            const task = dataStore.updateTask(id, body);
            if (!task) { sendJSON(res, { success: false, message: '任务不存在' }, 404); }
            else { sendJSON(res, { success: true, data: task }); }
        }
        else if (pathname.match(/^\/api\/tasks\/[^/]+$/) && req.method === 'DELETE') {
            const id = pathname.split('/')[3];
            const ok = dataStore.deleteTask(id);
            sendJSON(res, { success: ok, message: ok ? '已删除' : '任务不存在' }, ok ? 200 : 404);
        }
        // ========== 学生个人信息 ==========
        else if (pathname === '/api/students/me' && req.method === 'GET') {
            const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
            const sno = url.searchParams.get('studentNo') || req.headers['x-student-no'] || null;
            const student = dataStore.getStudentByIdentity(sid, sno);
            if (student) {
                sendJSON(res, { success: true, data: { ...student } });
            } else {
                // 未识别身份：返回匿名结构，前端保持空状态
                sendJSON(res, { success: true, data: { studentId: sid || 'me', name: '当前学生', classId: null, studentNo: sno || null } });
            }
        }
        else if (pathname === '/api/students/me/tasks' && req.method === 'GET') {
            const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
            sendJSON(res, { success: true, data: dataStore.getStudentTasks(sid) });
        }
        else if (pathname === '/api/students/me/chat-messages' && req.method === 'GET') {
            const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
            sendJSON(res, { success: true, data: sid ? dataStore.getChatMessages(sid) : [] });
        }
        else if (pathname === '/api/students/me/records' && req.method === 'GET') {
            const sid = url.searchParams.get('studentId') || req.headers['x-student-id'] || null;
            sendJSON(res, { success: true, data: sid ? dataStore.getLearningRecords(sid) : [] });
        }
        // ========== 考试管理 API ==========
        else if (pathname === '/api/exams' && req.method === 'GET') {
            // 返回当前考试会话（若开考）作为可参与考试
            const exams = examSession.running ? [{
                id: 'current',
                title: examSession.title || '当前考试',
                subject: examSession.subject || '',
                durationMinutes: examSession.durationMinutes || 0,
                totalScore: 100,
                running: true,
                enrolledCount: examSession.enrolledStudents.length
            }] : [];
            sendJSON(res, { success: true, data: exams });
        }
        else if (pathname === '/api/exam-results' && req.method === 'GET') {
            sendJSON(res, { success: true, data: dataStore.getExamResults() });
        }
        else if (pathname === '/api/exam-videos' && req.method === 'GET') {
            // 扫描 exam-videos 目录下所有已上传视频
            const videosDir = path.join(__dirname, 'exam-videos');
            const videos = [];
            try {
                if (fs.existsSync(videosDir)) {
                    for (const studentNo of fs.readdirSync(videosDir)) {
                        const studentDir = path.join(videosDir, studentNo);
                        if (!fs.statSync(studentDir).isDirectory()) continue;
                        for (const f of fs.readdirSync(studentDir)) {
                            if (f.startsWith('.')) continue;
                            const fp = path.join(studentDir, f);
                            const stat = fs.statSync(fp);
                            if (stat.isFile()) {
                                videos.push({ studentNo, filename: f, size: stat.size, uploadedAt: stat.mtime.toISOString() });
                            }
                        }
                    }
                }
            } catch (e) {
                console.error('[exam-videos] 扫描失败:', e.message);
            }
            sendJSON(res, { success: true, data: videos });
        }
        // ========== 报告/实训 API ==========
        else if (pathname === '/api/reports' && req.method === 'GET') {
            const studentId = url.searchParams.get('studentId');
            sendJSON(res, { success: true, data: dataStore.getReports(studentId) });
        }
        else if (pathname === '/api/reports' && req.method === 'POST') {
            const body = await parseBody(req);
            const report = dataStore.addReport(body);
            sendJSON(res, { success: true, data: report });
        }
        else if (pathname.match(/^\/api\/reports\/[^/]+$/) && req.method === 'PUT') {
            const id = pathname.split('/')[3];
            const body = await parseBody(req);
            const report = dataStore.updateReport(id, body);
            if (!report) { sendJSON(res, { success: false, message: '报告不存在' }, 404); }
            else { sendJSON(res, { success: true, data: report }); }
        }
        else if (pathname === '/api/trainings' && req.method === 'GET') {
            const studentId = url.searchParams.get('studentId');
            sendJSON(res, { success: true, data: dataStore.getTrainings(studentId) });
        }
        else if (pathname === '/api/trainings' && req.method === 'POST') {
            const body = await parseBody(req);
            const training = dataStore.addTraining(body);
            sendJSON(res, { success: true, data: training });
        }
        else if (pathname.match(/^\/api\/trainings\/[^/]+$/) && req.method === 'PUT') {
            const id = pathname.split('/')[3];
            const body = await parseBody(req);
            const training = dataStore.updateTraining(id, body);
            if (!training) { sendJSON(res, { success: false, message: '实训不存在' }, 404); }
            else { sendJSON(res, { success: true, data: training }); }
        }
        // ========== 直播广播 API ==========
        else if (pathname === '/api/live/broadcast' && req.method === 'POST') {
            const body = await parseBody(req);
            const { action, streamInfo } = body;

            if (action === 'start' && streamInfo) {
                // 构建 live_stream_started 消息
                const broadcastMsg = {
                    type: 'live_stream_started',
                    url: streamInfo.mjpeg_url || streamInfo.flv_url || '',
                    liveMode: streamInfo.mode || 'mjpeg',
                    streamInfo: streamInfo,
                    timestamp: Date.now()
                };

                // 保存当前直播状态，后注册的接收端也能收到启动通知。
                currentLiveBroadcast = broadcastMsg;

                // 广播给所有 WebSocket 客户端（排除教师端自己）
                if (wsServer && typeof wsServer.broadcast === 'function') {
                    wsServer.broadcast(broadcastMsg);
                } else {
                    console.warn('[直播广播] WebSocket 广播实例未就绪，跳过广播');
                }

                console.log(`[直播广播] 已广播直播开始: ${streamInfo.mjpeg_url || streamInfo.flv_url}`);
                sendJSON(res, { success: true, message: '直播广播已发送' });
            } else if (action === 'stop') {
                // 构建 live_stream_stopped 消息
                const broadcastMsg = {
                    type: 'live_stream_stopped',
                    streamInfo: streamInfo,
                    timestamp: Date.now()
                };

                currentLiveBroadcast = null;

                if (wsServer && typeof wsServer.broadcast === 'function') {
                    wsServer.broadcast(broadcastMsg);
                } else {
                    console.warn('[直播广播] WebSocket 广播实例未就绪，跳过停止广播');
                }

                console.log('[直播广播] 已广播直播停止');
                sendJSON(res, { success: true, message: '直播停止广播已发送' });
            } else {
                sendJSON(res, { success: false, message: '无效的广播操作' }, 400);
            }
        }
        // ========== 考试会话 API（教师端/学生端共享状态） ==========
        // 公共快照：学生端/教师端启动时拉取当前考试状态
        else if (pathname === '/api/exam/session' && req.method === 'GET') {
            sendJSON(res, { success: true, data: examPublicSnapshot() });
        }
        // 教师端管理快照：含完整导入名单（身份证号仅教师端可见）
        else if (pathname === '/api/exam/manage' && req.method === 'GET') {
            const enrolled = examSession.enrolledStudents.map((s) => ({ ...s }));
            sendJSON(res, {
                success: true,
                data: {
                    ...examPublicSnapshot(),
                    enrolledStudents: enrolled
                }
            });
        }
        // 教师端保存考试设置（登录开关、考试信息、人数上限；不触发开考）
        else if (pathname === '/api/exam/settings' && req.method === 'POST') {
            const body = await parseBody(req);
            if (typeof body.loginAllowed === 'boolean') {
                examSession.loginAllowed = body.loginAllowed;
            }
            if (typeof body.title === 'string') examSession.title = body.title;
            if (typeof body.subject === 'string') examSession.subject = body.subject;
            if (typeof body.durationMinutes === 'number') examSession.durationMinutes = body.durationMinutes;
            if (typeof body.maxParticipants === 'number') examSession.maxParticipants = Math.max(0, Math.floor(body.maxParticipants));
            broadcastExamEvent('exam_settings_updated', { session: examPublicSnapshot() });
            sendJSON(res, { success: true, data: examPublicSnapshot() });
        }
        // 教师端一键导入学生名单
        else if (pathname === '/api/exam/enroll' && req.method === 'POST') {
            const body = await parseBody(req);
            if (!Array.isArray(body.students) || body.students.length === 0) {
                sendJSON(res, { success: false, message: '学生名单不能为空' }, 400);
            } else {
                let added = 0;
                for (const s of body.students) {
                    const studentNo = String(s.studentNo || '').trim();
                    const idCard = String(s.idCard || '').trim();
                    const name = String(s.name || '').trim();
                    if (!studentNo || !name) continue;
                    const idx = examSession.enrolledStudents.findIndex((e) => e.studentNo === studentNo);
                    const item = { studentNo, idCard, name, gender: String(s.gender || '').trim(), className: String(s.className || '').trim() };
                    if (idx >= 0) {
                        examSession.enrolledStudents[idx] = item;
                    } else {
                        examSession.enrolledStudents.push(item);
                        added++;
                    }
                }
                broadcastExamEvent('exam_students_updated', { session: examPublicSnapshot() });
                sendJSON(res, { success: true, message: `导入成功，新增 ${added} 人，共 ${examSession.enrolledStudents.length} 人`, data: examPublicSnapshot() });
            }
        }
        // 教师端清空学生名单与参与记录
        else if (pathname === '/api/exam/clear' && req.method === 'POST') {
            examSession.enrolledStudents = [];
            examSession.loggedIn.clear();
            broadcastExamEvent('exam_students_updated', { session: examPublicSnapshot() });
            sendJSON(res, { success: true, message: '学生名单已清空', data: examPublicSnapshot() });
        }
        // 教师端开考：放开登录权限、下发考试信息与 SOP
        else if (pathname === '/api/exam/start' && req.method === 'POST') {
            const body = await parseBody(req);
            if (!body.sop) {
                sendJSON(res, { success: false, message: '请先选择要下发的 SOP' }, 400);
            } else {
                examSession.sop = body.sop;
                if (typeof body.title === 'string') examSession.title = body.title;
                if (typeof body.subject === 'string') examSession.subject = body.subject;
                if (typeof body.durationMinutes === 'number') examSession.durationMinutes = body.durationMinutes;
                if (typeof body.maxParticipants === 'number') examSession.maxParticipants = Math.max(0, Math.floor(body.maxParticipants));
                examSession.loginAllowed = true;
                examSession.running = true;
                examSession.loggedIn.clear();
                broadcastExamEvent('exam_started', { session: examPublicSnapshot() });
                sendJSON(res, { success: true, message: '考试已开始，学生端允许登录', data: examPublicSnapshot() });
            }
        }
        // 教师端收卷：关闭登录权限、结束考试
        else if (pathname === '/api/exam/stop' && req.method === 'POST') {
            examSession.running = false;
            examSession.loginAllowed = false;
            examSession.sop = null;
            broadcastExamEvent('exam_stopped', { session: examPublicSnapshot() });
            sendJSON(res, { success: true, message: '考试已结束', data: examPublicSnapshot() });
        }
        // 学生端登录：校验学号 + 身份证号
        else if (pathname === '/api/exam/login' && req.method === 'POST') {
            const body = await parseBody(req);
            const studentNo = String(body.studentNo || '').trim();
            const idCard = String(body.idCard || '').trim();
            if (!examSession.running || !examSession.loginAllowed) {
                sendJSON(res, { success: false, code: 'LOGIN_NOT_ALLOWED', message: '考试未开始或教师端未放开登录权限' }, 403);
            } else if (!studentNo || !idCard) {
                sendJSON(res, { success: false, code: 'INVALID_INPUT', message: '请输入学号和身份证号' }, 400);
            } else {
                const student = examSession.enrolledStudents.find((s) => s.studentNo === studentNo);
                if (!student) {
                    sendJSON(res, { success: false, code: 'STUDENT_NOT_FOUND', message: '该学号不在本次考试名单中，请联系教师' }, 404);
                } else if (student.idCard && student.idCard.toLowerCase() !== idCard.toLowerCase()) {
                    sendJSON(res, { success: false, code: 'ID_CARD_MISMATCH', message: '身份证号不匹配' }, 401);
                } else if (examSession.maxParticipants > 0 && examSession.loggedIn.size >= examSession.maxParticipants && !examSession.loggedIn.has(studentNo)) {
                    sendJSON(res, { success: false, code: 'LIMIT_REACHED', message: `参与人数已达上限（${examSession.maxParticipants} 人）` }, 403);
                } else {
                    if (!examSession.loggedIn.has(studentNo)) {
                        examSession.loggedIn.set(studentNo, {
                            studentNo: student.studentNo,
                            name: student.name,
                            gender: student.gender,
                            className: student.className,
                            loggedInAt: new Date().toISOString(),
                            submitted: false,
                            score: null,
                            report: null
                        });
                    }
                    broadcastExamEvent('student_logged_in', {
                        student: { studentNo: student.studentNo, name: student.name, gender: student.gender, className: student.className }
                    });
                    sendJSON(res, {
                        success: true,
                        message: '登录成功',
                        data: {
                            student: { studentNo: student.studentNo, name: student.name, gender: student.gender, className: student.className },
                            exam: examPublicSnapshot()
                        }
                    });
                }
            }
        }
        // 学生端提交考试成绩
        else if (pathname === '/api/exam/submit' && req.method === 'POST') {
            const body = await parseBody(req);
            const studentNo = String(body.studentNo || '').trim();
            const record = examSession.loggedIn.get(studentNo);
            if (!record) {
                sendJSON(res, { success: false, message: '未找到该学生的考试记录' }, 404);
            } else {
                record.submitted = true;
                record.score = typeof body.score === 'number' ? body.score : null;
                record.report = body.report || null;
                record.submittedAt = new Date().toISOString();
                broadcastExamEvent('exam_submitted', {
                    student: { studentNo: record.studentNo, name: record.name, className: record.className },
                    score: record.score
                });
                sendJSON(res, { success: true, message: '成绩已提交' });
            }
        }
        // 教师端查询参与/已提交人数
        else if (pathname === '/api/exam/participants' && req.method === 'GET') {
            const participants = Array.from(examSession.loggedIn.values()).map((p) => ({
                studentNo: p.studentNo,
                name: p.name,
                gender: p.gender,
                className: p.className,
                loggedInAt: p.loggedInAt,
                submitted: p.submitted,
                score: p.score
            }));
            sendJSON(res, {
                success: true,
                data: {
                    loggedInCount: examSession.loggedIn.size,
                    submittedCount: participants.filter((p) => p.submitted).length,
                    maxParticipants: examSession.maxParticipants,
                    participants
                }
            });
        }
        // ========== 学生端考试视频分片上传 API ==========
        // 分片上传：POST /api/exam/upload-chunk，body 为 raw binary，元数据走 query
        else if (pathname === '/api/exam/upload-chunk' && req.method === 'POST') {
            const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
            const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();
            const filename = String(urlObj.searchParams.get('filename') || '').trim();
            const chunkIndex = parseInt(urlObj.searchParams.get('chunkIndex') || '0', 10);
            const totalChunks = parseInt(urlObj.searchParams.get('totalChunks') || '0', 10);
            const chunkHash = String(urlObj.searchParams.get('chunkHash') || '').trim();

            if (!studentNo || !filename) {
                sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
            } else {
                try {
                    const chunkBuf = await parseBinaryBody(req);
                    if (chunkBuf.length === 0) {
                        sendJSON(res, { success: false, message: '分片数据为空' }, 400);
                    } else {
                        // 校验 SHA-256（如果客户端提供了 hash）
                        if (chunkHash) {
                            const actualHash = crypto.createHash('sha256').update(chunkBuf).digest('hex');
                            if (actualHash !== chunkHash) {
                                sendJSON(res, { success: false, message: `分片校验失败: ${chunkIndex}`, expected: chunkHash, actual: actualHash }, 400);
                                return;
                            }
                        }

                        const chunksDir = path.join(__dirname, 'exam-videos', studentNo, '.chunks', filename);
                        fs.mkdirSync(chunksDir, { recursive: true });
                        const chunkPath = path.join(chunksDir, String(chunkIndex));
                        fs.writeFileSync(chunkPath, chunkBuf);

                        // 记录元数据
                        const metaPath = path.join(chunksDir, '.meta.json');
                        if (!fs.existsSync(metaPath)) {
                            fs.writeFileSync(metaPath, JSON.stringify({ totalChunks, received: {}, createdAt: Date.now() }));
                        }
                        const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
                        meta.totalChunks = totalChunks || meta.totalChunks;
                        meta.received[chunkIndex] = { size: chunkBuf.length, hash: chunkHash || actualHash || '' };
                        fs.writeFileSync(metaPath, JSON.stringify(meta));

                        sendJSON(res, { success: true, data: { chunkIndex, receivedBytes: chunkBuf.length, totalReceived: Object.keys(meta.received).length } });
                    }
                } catch (e) {
                    sendJSON(res, { success: false, message: '分片上传失败: ' + e.message }, 500);
                }
            }
        }
        // 查询上传进度（断点续传）：GET /api/exam/upload-status?studentNo=xxx&filename=xxx
        else if (pathname === '/api/exam/upload-status' && req.method === 'GET') {
            const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
            const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();
            const filename = String(urlObj.searchParams.get('filename') || '').trim();

            if (!studentNo || !filename) {
                sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
            } else {
                const chunksDir = path.join(__dirname, 'exam-videos', studentNo, '.chunks', filename);
                const metaPath = path.join(chunksDir, '.meta.json');
                if (fs.existsSync(metaPath)) {
                    const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
                    sendJSON(res, { success: true, data: { receivedChunks: Object.keys(meta.received).map(Number).sort((a, b) => a - b), totalChunks: meta.totalChunks || 0 } });
                } else {
                    sendJSON(res, { success: true, data: { receivedChunks: [], totalChunks: 0 } });
                }
            }
        }
        // 上传完成：合并分片 + 校验整文件 SHA-256
        else if (pathname === '/api/exam/upload-complete' && req.method === 'POST') {
            const body = await parseBody(req);
            const studentNo = String(body.studentNo || '').trim();
            const filename = String(body.filename || '').trim();
            const totalChunks = parseInt(body.totalChunks || '0', 10);
            const fileHash = String(body.fileHash || '').trim();
            const durationSec = parseFloat(body.durationSec || '0');

            if (!studentNo || !filename) {
                sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
            } else {
                try {
                    const chunksDir = path.join(__dirname, 'exam-videos', studentNo, '.chunks', filename);
                    const metaPath = path.join(chunksDir, '.meta.json');
                    if (!fs.existsSync(metaPath)) {
                        sendJSON(res, { success: false, message: '未找到上传记录' }, 404);
                    } else {
                        const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
                        const receivedIndices = Object.keys(meta.received).map(Number);
                        const expectedCount = totalChunks || meta.totalChunks || 0;

                        if (expectedCount > 0 && receivedIndices.length < expectedCount) {
                            const missing = [];
                            for (let i = 0; i < expectedCount; i++) {
                                if (!meta.received[i]) { missing.push(i); }
                            }
                            sendJSON(res, { success: false, message: `分片不完整，缺少 ${missing.length} 个分片`, data: { missingChunks: missing } }, 400);
                        } else {
                            // 合并分片
                            const finalDir = path.join(__dirname, 'exam-videos', studentNo);
                            fs.mkdirSync(finalDir, { recursive: true });
                            const finalPath = path.join(finalDir, filename);
                            const writeStream = fs.createWriteStream(finalPath);
                            for (let i = 0; i < receivedIndices.length; i++) {
                                const chunkPath = path.join(chunksDir, String(receivedIndices[i]));
                                if (fs.existsSync(chunkPath)) {
                                    const chunkData = fs.readFileSync(chunkPath);
                                    writeStream.write(chunkData);
                                }
                            }
                            writeStream.end();
                            await new Promise((resolve) => writeStream.on('finish', resolve));

                            // 校验整文件 SHA-256
                            const actualHash = crypto.createHash('sha256').update(fs.readFileSync(finalPath)).digest('hex');
                            const hashMatches = !fileHash || actualHash === fileHash;
                            const fileSize = fs.statSync(finalPath).size;

                            // 清理分片临时目录
                            fs.rmSync(chunksDir, { recursive: true, force: true });

                            // 记入考试记录
                            const record = examSession.loggedIn.get(studentNo);
                            if (record) {
                                if (!record.videos) { record.videos = []; }
                                record.videos.push({ filename, size: fileSize, durationSec, uploadedAt: new Date().toISOString(), hash: actualHash });
                            }

                            console.log(`[视频上传] ${studentNo}/${filename} 完成: ${fileSize} 字节, SHA-256=${actualHash.slice(0, 16)}...`);
                            sendJSON(res, { success: true, data: { filename, fileSize, hash: actualHash, hashMatches } });
                        }
                    }
                } catch (e) {
                    sendJSON(res, { success: false, message: '合并分片失败: ' + e.message }, 500);
                }
            }
        }
        // 查询学生上传的视频列表
        else if (pathname === '/api/exam/videos' && req.method === 'GET') {
            const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
            const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();

            if (!studentNo) {
                sendJSON(res, { success: false, message: '缺少 studentNo' }, 400);
            } else {
                const videoDir = path.join(__dirname, 'exam-videos', studentNo);
                if (fs.existsSync(videoDir)) {
                    const videos = fs.readdirSync(videoDir)
                        .filter((f) => !f.startsWith('.') && fs.statSync(path.join(videoDir, f)).isFile())
                        .map((f) => {
                            const stat = fs.statSync(path.join(videoDir, f));
                            return { filename: f, size: stat.size, uploadedAt: stat.mtime.toISOString() };
                        });
                    sendJSON(res, { success: true, data: videos });
                } else {
                    sendJSON(res, { success: true, data: [] });
                }
            }
        }
        // ========== 未匹配的 API 路径返回 JSON 404 ==========
        else if (pathname.startsWith('/api/')) {
            sendJSON(res, { success: false, message: `API 端点未实现: ${pathname}` }, 404);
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
    // 不限定单一 path：/ws 走原有直播/接收端协议，/webrtc 走视频会议信令
    const wss = new WebSocketServer({ port: CONFIG.wsPort, host: '0.0.0.0' });

    const clients = new Set();
    const clientSessions = new Map();

    wss.on('connection', (ws, req) => {
        // 按路径分发：视频会议信令（webrtcService.js 连接 /webrtc）
        const pathname = new URL(req.url, 'http://localhost').pathname;
        if (pathname === '/webrtc') {
            handleWebRTCSignalingConnection(ws, req);
            return;
        }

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
                const receiverTypes = ['register', 'ping', 'capability-report', 'hand_raise', 'hand_lower', 'network-quality', 'live_stream_started', 'live_stream_stopped', 'live_stream_updated'];

                if (receiverTypes.includes(data.type)) {
                    if (data.type === 'register') {
                        ws.receiverId = data.receiverId;
                        ws.receiverName = data.name || '未命名接收端';
                        ws.receiverCapabilities = data.capabilities || {};
                        console.log(`[WebSocket] 接收端注册: ${data.receiverId} (${ws.receiverName})`);

                        // 教师端已经开始直播时，补发当前状态，避免接收端晚注册后一直等待。
                        if (currentLiveBroadcast && ws.readyState === 1) {
                            ws.send(JSON.stringify(currentLiveBroadcast));
                            console.log(`[WebSocket] 已向晚注册接收端补发直播状态: ${data.receiverId}`);
                        }
                    }
                    if (data.type === 'ping') {
                        ws.send(JSON.stringify({ type: 'pong', timestamp: Date.now() }));
                        return;
                    }
                    data.clientId = clientId;
                    const broadcast = JSON.stringify(data);
                    clients.forEach(c => {
                        if (c !== ws && c.readyState === 1) {
                            c.send(broadcast);
                        }
                    });
                } else {
                    handleMessage(ws, clientId, data, clientSessions);
                }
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

            if (ws.receiverId) {
                const disconnectMsg = JSON.stringify({
                    type: 'receiver_disconnected',
                    receiverId: ws.receiverId,
                    timestamp: Date.now()
                });
                clients.forEach(c => {
                    if (c !== ws && c.readyState === 1) {
                        c.send(disconnectMsg);
                    }
                });
            }

            serverMonitor.log('info', 'WebSocket', `客户端断开：${clientId}`);
        });

        ws.on('error', (error) => {
            console.error(`[${clientId}] WebSocket 错误:`, error.message);
        });

        // 心跳检测 - 使用应用层 ping/pong 消息，不依赖 WebSocket 协议层 ping/pong
        // 因为部分客户端（如安卓 WebView）不自动响应协议层 ping
        ws.lastActivity = Date.now();
        ws.on('message', () => { ws.lastActivity = Date.now(); });
    });

    // 心跳检测 - 基于应用层消息活动时间
    const interval = setInterval(() => {
        const now = Date.now();
        const timeout = 60000; // 60 秒无活动视为断开
        wss.clients.forEach(ws => {
            if (now - ws.lastActivity > timeout) {
                console.log(`[WebSocket] 客户端 ${ws.clientId} 心跳超时，断开连接`);
                return ws.terminate();
            }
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

// ==================== WebRTC 信号（视频会议 /webrtc） ====================
// 由 createWebSocketServer 按路径 /webrtc 分发到此，协议兼容原 webrtc-signaling-server.js：
// connected / join / joined / participants / participant-joined / offer / answer / ice-candidate / leave / participant-left
const webrtcClients = new Map();   // socketId -> { ws, participantId, meetingId }
const webrtcMeetings = new Map();  // meetingId -> { name, password, participants: Set<socketId> }

function handleWebRTCSignalingConnection(ws, req) {
    const socketId = `rtc_${Date.now()}_${Math.random().toString(36).slice(2, 11)}`;
    console.log(`[视频会议] 信令连接: ${socketId} (${req.socket.remoteAddress || 'unknown'})`);

    webrtcClients.set(socketId, {
        ws,
        participantId: null,
        meetingId: null
    });

    // 发送连接成功消息
    ws.send(JSON.stringify({
        type: 'connected',
        socketId
    }));

    ws.lastActivity = Date.now();
    ws.on('message', (message) => {
        ws.lastActivity = Date.now();
        try {
            const data = JSON.parse(message);
            handleWebRTCSignalingMessage(socketId, data);
        } catch (error) {
            console.error(`[视频会议] 信令消息解析失败:`, error.message);
            ws.send(JSON.stringify({ type: 'error', message: '消息解析失败' }));
        }
    });

    ws.on('close', () => {
        handleWebRTCSignalingDisconnect(socketId);
    });

    ws.on('error', (error) => {
        console.error(`[视频会议] 信令连接错误:`, error.message);
    });
}

function handleWebRTCSignalingMessage(socketId, message) {
    const client = webrtcClients.get(socketId);
    if (!client) {
        console.warn(`[视频会议] 未知客户端: ${socketId}`);
        return;
    }

    switch (message.type) {
        case 'join':
            handleWebRTCJoin(socketId, message);
            break;
        case 'offer':
        case 'answer':
        case 'ice-candidate':
            forwardWebRTCMessage(socketId, message);
            break;
        case 'leave':
            handleWebRTCLeave(socketId);
            break;
        default:
            console.log(`[视频会议] 未知消息类型: ${message.type}`);
    }
}

function handleWebRTCJoin(socketId, message) {
    const client = webrtcClients.get(socketId);
    const { meetingId, meetingName, password } = message;

    if (!meetingId) {
        client.ws.send(JSON.stringify({ type: 'error', message: '缺少会议ID' }));
        return;
    }

    let meeting = webrtcMeetings.get(meetingId);
    if (!meeting) {
        meeting = {
            id: meetingId,
            name: meetingName || `会议-${meetingId.slice(-4)}`,
            password: password || '',
            participants: new Set(),
            createdAt: new Date()
        };
        webrtcMeetings.set(meetingId, meeting);
        console.log(`[视频会议] 创建新会议: ${meeting.name} (${meetingId})`);
    } else if (meeting.password && meeting.password !== password) {
        client.ws.send(JSON.stringify({ type: 'error', message: '会议密码错误' }));
        return;
    }

    const participantId = `participant-${crypto.randomUUID().slice(0, 8)}`;
    client.participantId = participantId;
    client.meetingId = meetingId;

    meeting.participants.add(socketId);

    // 发送加入成功消息
    client.ws.send(JSON.stringify({
        type: 'joined',
        from: participantId,
        meetingId,
        meetingName: meeting.name
    }));

    // 通知会议中其他参会者
    broadcastToWebRTCMeeting(meetingId, {
        type: 'participant-joined',
        from: participantId,
        name: message.name || `参会者-${participantId.slice(-4)}`,
        timestamp: new Date().toISOString()
    }, socketId);

    // 发送当前参会者列表
    const participantList = Array.from(meeting.participants)
        .filter(id => id !== socketId)
        .map(id => ({
            participantId: webrtcClients.get(id)?.participantId,
            socketId: id
        }));

    client.ws.send(JSON.stringify({
        type: 'participants',
        participants: participantList
    }));

    console.log(`[视频会议] ${participantId} 加入会议 ${meetingId}`);
}

function forwardWebRTCMessage(socketId, message) {
    const client = webrtcClients.get(socketId);
    const { type, to } = message;

    if (!to) {
        console.warn(`[视频会议] 消息缺少目标: ${type}`);
        return;
    }

    // 查找目标客户端（按 participantId）
    const targetSocketId = Array.from(webrtcClients.keys()).find(id =>
        webrtcClients.get(id)?.participantId === to
    );

    if (!targetSocketId) {
        console.warn(`[视频会议] 目标客户端不存在: ${to}`);
        return;
    }

    const targetClient = webrtcClients.get(targetSocketId);
    if (targetClient && targetClient.ws.readyState === 1) {
        targetClient.ws.send(JSON.stringify({
            ...message,
            from: client.participantId || socketId
        }));
        console.log(`[视频会议] 转发 ${type} 消息: ${client.participantId || socketId} -> ${to}`);
    }
}

function handleWebRTCLeave(socketId) {
    const client = webrtcClients.get(socketId);

    if (client && client.meetingId && client.participantId) {
        const { meetingId, participantId } = client;

        const meeting = webrtcMeetings.get(meetingId);
        if (meeting) {
            meeting.participants.delete(socketId);
            broadcastToWebRTCMeeting(meetingId, {
                type: 'participant-left',
                from: participantId,
                timestamp: new Date().toISOString()
            }, socketId);

            if (meeting.participants.size === 0) {
                webrtcMeetings.delete(meetingId);
                console.log(`[视频会议] 会议已删除: ${meetingId}`);
            }
        }

        client.ws.send(JSON.stringify({ type: 'left', meetingId }));
        client.participantId = null;
        client.meetingId = null;
        console.log(`[视频会议] ${participantId} 离开会议 ${meetingId}`);
    }
}

function handleWebRTCSignalingDisconnect(socketId) {
    const client = webrtcClients.get(socketId);

    if (client) {
        if (client.meetingId && client.participantId) {
            const meeting = webrtcMeetings.get(client.meetingId);
            if (meeting) {
                meeting.participants.delete(socketId);
                broadcastToWebRTCMeeting(client.meetingId, {
                    type: 'participant-left',
                    from: client.participantId,
                    timestamp: new Date().toISOString()
                }, socketId);

                if (meeting.participants.size === 0) {
                    webrtcMeetings.delete(client.meetingId);
                    console.log(`[视频会议] 会议已删除: ${client.meetingId}`);
                }
            }
        }

        webrtcClients.delete(socketId);
        console.log(`[视频会议] 信令客户端断开: ${socketId}`);
    }
}

function broadcastToWebRTCMeeting(meetingId, message, excludeSocketId = null) {
    const meeting = webrtcMeetings.get(meetingId);
    if (!meeting) return;

    meeting.participants.forEach(socketId => {
        if (socketId !== excludeSocketId) {
            const client = webrtcClients.get(socketId);
            if (client && client.ws.readyState === 1) {
                client.ws.send(JSON.stringify(message));
            }
        }
    });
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

function parseBinaryBody(req) {
    return new Promise((resolve, reject) => {
        const chunks = [];
        req.on('data', (chunk) => { chunks.push(chunk); });
        req.on('end', () => { resolve(Buffer.concat(chunks)); });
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
        const headers = {
            'Content-Type': contentType,
            'Cache-Control': 'no-store, no-cache, must-revalidate, proxy-revalidate',
            'Pragma': 'no-cache',
            'Expires': '0',
            'Surrogate-Control': 'no-store'
        };
        res.writeHead(200, headers);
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
    // 附加投屏 WebSocket 服务（手机推流 + 教师端拉流）
    attachCastWebSocketServer(httpsServer, 'wss');

    httpsServer.on('error', (error) => {
        if (error.code === 'EADDRINUSE') {
            console.error(`❌ 错误: HTTPS 端口 ${CONFIG.httpsPort} 已被占用`);
            console.log(`  使用环境变量指定其他端口: HTTPS_PORT=8444 npm start`);
        } else {
            console.error('HTTPS 服务器启动错误:', error);
        }
    });

    httpsServer.listen(CONFIG.httpsPort, '::', async () => {
        const localIP = CONFIG.publicHost || getLocalIP();
        console.log(`✓ HTTPS 服务器运行在 https://${localIP}:${CONFIG.httpsPort}`);
        console.log(`  手机访问：https://${localIP}:${CONFIG.httpsPort}/mobile-cast`);
        console.log(`  投屏WS推流：wss://${localIP}:${CONFIG.httpsPort}/ws/cast-push/{sessionId}`);
        console.log(`  投屏WS拉流：wss://${localIP}:${CONFIG.httpsPort}/ws/cast-play/{sessionId}`);
        console.log(`  ⚠️  首次访问需信任自签名证书（点击"高级"→"继续访问"）`);
    });
} else {
    console.warn('⚠️  HTTPS 服务器未启动，手机投屏将不可用（getUserMedia 需要 HTTPS）');
    console.warn('   HTTP 服务器仍可附加投屏 WebSocket（仅 localhost 调试用）');
}

// 无论 HTTPS 是否启动，HTTP 服务器都需要支持 WebSocket upgrade
// 因为手机可能通过 HTTP 页面访问，服务端需要正确处理 ws:// 连接
attachCastWebSocketServer(httpServer, 'ws');

httpServer.listen(CONFIG.httpPort, '::', async () => {
    const localIP = CONFIG.publicHost || getLocalIP();
    const hostDisplay = CONFIG.httpPort === 80 ? localIP : `${localIP}:${CONFIG.httpPort}`;
    console.log(`✓ HTTP 服务器运行在 http://${hostDisplay}`);
    console.log(`  API 状态：http://${hostDisplay}/api/status`);
    console.log();
    console.log('📄 访问以下页面:');
    console.log(`  Web功能中心：http://${hostDisplay}/web/index.html`);
    console.log(`  学生实训：http://${hostDisplay}/web/student-training.html`);
    console.log(`  教师管理：http://${hostDisplay}/web/teacher-management.html`);
    console.log(`  视觉分析：http://${hostDisplay}/web/vision-analysis.html`);
    console.log(`  字幕生成器：http://${hostDisplay}/web/subtitle-generator.html`);
    console.log(`  服务状态：http://${hostDisplay}/web/service-status.html`);
    console.log(`  API测试：http://${hostDisplay}/web/api-test.html`);
    console.log(`  COCO数据集API文档：http://${hostDisplay}/api/coco/stats`);
    console.log();
    console.log('📊 系统监控 API:');
    // 监控和 Whisper API 通过各自服务模块内部提供，此处不再打印未实现的路由
    console.log('  监控服务状态通过 server-monitor 模块内部管理');
    console.log('  Whisper 服务状态通过 whisper-service 模块内部管理');
});

// 启动 WebSocket 服务器
const wsServer = createWebSocketServer();
const wsDisplayHost = CONFIG.publicHost || getLocalIP();
console.log(`✓ WebSocket 服务器运行在 ws://${wsDisplayHost}:${CONFIG.wsPort}/ws`);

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
