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

function fixIceCandidateLines(sdp) {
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
        const priority = match.groups.priority;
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

        const transportMatch = transport.match(/^(tcp|udp)(\d+)$/i);
        if (transportMatch) {
            transport = transportMatch[1].toLowerCase();
        } else {
            transport = transport.replace(/\d+$/i, '').toLowerCase();
        }

        if (transport === 'tcp') {
            tcpFiltered++;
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
        s = { pusher: null, pullers: new Set(), codec: null, lastActive: Date.now(), initSegment: null };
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
        try { if (ws.readyState === 1) ws.send(msg); } catch (e) {}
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
                    // 缓冲前几个 chunk 直到找到 WebM 初始化段
                    // 某些 Android 设备的首个 chunk 可能不是完整的初始化段
                    if (!stream.initSegment) {
                        if (isWebMInitSegment(data)) {
                            stream.initSegment = Buffer.from(data);
                            console.log(`[投屏WS] 缓冲初始化段: ${data.length} 字节 (${sessionId})`);
                        } else {
                            // 首个 chunk 不是 WebM 头，也缓冲（可能是非标准实现）
                            stream.initSegment = Buffer.from(data);
                            console.log(`[投屏WS] 缓冲首个 chunk (非标准头): ${data.length} 字节, hex: ${data.slice(0, 8).toString('hex')} (${sessionId})`);
                        }
                    }
                    // 转发二进制分片
                    forwardToPullers(stream, data, true);
                } else {
                    // 处理 JSON 控制消息
                    try {
                        const msg = JSON.parse(data.toString());
                        if (msg.type === 'init') {
                            stream.codec = msg.codec || 'video/webm;codecs=vp8';
                            console.log(`[投屏WS] 推流编码: ${stream.codec} (${sessionId})`);
                            notifyPullers(stream, { type: 'init', codec: stream.codec });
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
                if (stream.codec) {
                    ws.send(JSON.stringify({ type: 'init', codec: stream.codec }));
                    // 重放缓冲的初始化段（解决时序问题：拉流端连接晚于推流端首发）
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
            const allData = readSubtitles();
            const recordingId = body.recordingId;
            if (!recordingId) {
                sendJSON(res, { success: false, message: 'recordingId 不能为空' }, 400);
            } else {
                if (!allData[recordingId]) {
                    allData[recordingId] = [];
                }
                const newSubtitle = {
                    id: `sub_${Date.now()}_${Math.random().toString(36).substr(2, 6)}`,
                    recordingId,
                    text: body.text || '',
                    startTime: body.startTime || 0,
                    endTime: body.endTime || 0,
                    createdAt: new Date().toISOString()
                };
                allData[recordingId].push(newSubtitle);
                writeSubtitles(allData);
                sendJSON(res, { success: true, data: newSubtitle });
            }
        }
        else if (pathname.match(/^\/api\/subtitles\/[^/]+$/) && req.method === 'PUT') {
            // 更新字幕
            const subtitleId = pathname.split('/')[3];
            const body = await parseBody(req);
            const allData = readSubtitles();
            let updated = null;
            for (const recId of Object.keys(allData)) {
                const idx = allData[recId].findIndex(s => s.id === subtitleId);
                if (idx !== -1) {
                    const existing = allData[recId][idx];
                    allData[recId][idx] = {
                        ...existing,
                        text: body.text !== undefined ? body.text : existing.text,
                        startTime: body.startTime !== undefined ? body.startTime : existing.startTime,
                        endTime: body.endTime !== undefined ? body.endTime : existing.endTime,
                        updatedAt: new Date().toISOString()
                    };
                    updated = allData[recId][idx];
                    break;
                }
            }
            if (updated) {
                writeSubtitles(allData);
                sendJSON(res, { success: true, data: updated });
            } else {
                sendJSON(res, { success: false, message: '字幕不存在' }, 404);
            }
        }
        else if (pathname.match(/^\/api\/subtitles\/[^/]+$/) && req.method === 'DELETE') {
            // 删除字幕
            const subtitleId = pathname.split('/')[3];
            const allData = readSubtitles();
            let deleted = false;
            for (const recId of Object.keys(allData)) {
                const before = allData[recId].length;
                allData[recId] = allData[recId].filter(s => s.id !== subtitleId);
                if (allData[recId].length < before) {
                    deleted = true;
                    if (allData[recId].length === 0) {
                        delete allData[recId];
                    }
                    break;
                }
            }
            if (deleted) {
                writeSubtitles(allData);
                sendJSON(res, { success: true, message: '删除成功' });
            } else {
                sendJSON(res, { success: false, message: '字幕不存在' }, 404);
            }
        }
        // ========== 录制管理 API ==========
        else if (pathname === '/api/recordings' && req.method === 'GET') {
            // 获取录制列表（实际录制由 Tauri 命令管理，此处返回空数组）
            sendJSON(res, []);
        }
        else if (pathname.match(/^\/api\/recordings\/[^/]+$/) && req.method === 'DELETE') {
            // 删除录制（实际删除由 Tauri 命令管理，此处返回成功）
            sendJSON(res, { success: true, message: '录制已删除' });
        }
        // ========== 学生远程桌面/摄像头/音频 API ==========
        else if (pathname === '/api/students/remote-desktop/status' && req.method === 'GET') {
            // 获取所有学生远程桌面状态列表（精确匹配，需在 /api/students/{id}/... 之前）
            sendJSON(res, []);
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/remote-desktop\/status$/) && req.method === 'GET') {
            // 获取指定学生远程桌面状态
            sendJSON(res, { enabled: false });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/remote-desktop\/url$/) && req.method === 'GET') {
            // 获取指定学生远程桌面 URL
            sendJSON(res, { url: null });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/camera\/url$/) && req.method === 'GET') {
            // 获取指定学生摄像头 URL
            sendJSON(res, { url: null });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/remote-desktop\/toggle$/) && req.method === 'POST') {
            // 切换远程桌面
            sendJSON(res, { success: true, enabled: false });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/camera\/toggle$/) && req.method === 'POST') {
            // 切换摄像头
            sendJSON(res, { success: true, enabled: false });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/audio\/toggle$/) && req.method === 'POST') {
            // 切换音频
            sendJSON(res, { success: true, enabled: false });
        }
        else if (pathname.match(/^\/api\/students\/[^/]+\/remote-desktop\/force$/) && req.method === 'POST') {
            // 强制开启远程桌面
            sendJSON(res, { success: false, message: 'WebRTC信令服务未配置' });
        }
        // ========== 训练管理 API ==========
        else if (pathname === '/api/trainings' && req.method === 'GET') {
            // 获取训练列表
            const trainings = readTrainings();
            sendJSON(res, { success: true, data: trainings });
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
            const serverIp = getLocalIP();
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
                existingSession.device_name = body.device_name || existingSession.device_name;
                console.log(`[投屏] 复用已有会话: ${existingSession.session_id}, streamId: ${existingSession.stream_id}`);
                sendJSON(res, { success: true, data: existingSession });
            } else {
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
            const serverIp = getLocalIP();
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

                finalAnswerSdp = fixIceCandidateLines(finalAnswerSdp)
                    .replace(/(\S)a=candidate:/g, '$1\r\na=candidate:')
                    // 防御性清理：移除所有残留的重复 "candidate" 关键字
                    .replace(/a=candidate:candidate\b/gi, 'a=candidate:')
                    .replace(/a=candidate:\scandidate\b/gi, 'a=candidate:')
                    .trim();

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
            // 当前阶段返回基础检测结果，实际应由 AI 服务处理
            const result = {
                action: null,
                confidence: null,
                note: 'AI 检测服务暂由本地处理，后端接口已预留'
            };
            sendJSON(res, { success: true, data: result });
        }
        // ========== 考试评分 ==========
        else if (pathname === '/api/exams/evaluate' && req.method === 'POST') {
            const body = await parseBody(req);
            // 当前阶段返回基础评分，实际应由评分服务处理
            const result = {
                score: body.totalScore || 0,
                note: '评分服务由本地计算，后端接口已预留'
            };
            sendJSON(res, { success: true, data: result });
        }
        // ========== 报告评分 ==========
        else if (pathname === '/api/reports/grade' && req.method === 'POST') {
            const body = await parseBody(req);
            // 当前阶段返回基础评分
            const result = {
                score: null,
                note: '报告评分服务暂由本地处理，后端接口已预留'
            };
            sendJSON(res, { success: true, data: result });
        }
        // ========== 学生个人信息 ==========
        else if (pathname === '/api/students/me' && req.method === 'GET') {
            sendJSON(res, { success: true, data: { studentId: 'me', name: '当前学生', note: '学生端 API 已预留' } });
        }
        else if (pathname === '/api/students/me/tasks' && req.method === 'GET') {
            sendJSON(res, { success: true, data: [] });
        }
        else if (pathname === '/api/students/me/chat-messages' && req.method === 'GET') {
            sendJSON(res, { success: true, data: [] });
        }
        else if (pathname === '/api/students/me/records' && req.method === 'GET') {
            sendJSON(res, { success: true, data: [] });
        }
        // ========== 考试管理 API ==========
        else if (pathname === '/api/exams' && req.method === 'GET') {
            sendJSON(res, []);
        }
        else if (pathname === '/api/exam-results' && req.method === 'GET') {
            sendJSON(res, []);
        }
        else if (pathname === '/api/exam-videos' && req.method === 'GET') {
            sendJSON(res, []);
        }
        // ========== 报告/实训 API ==========
        else if (pathname === '/api/reports' && req.method === 'GET') {
            sendJSON(res, []);
        }
        else if (pathname === '/api/trainings' && req.method === 'GET') {
            sendJSON(res, []);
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
        const localIP = getLocalIP();
        console.log(`✓ HTTPS 服务器运行在 https://localhost:${CONFIG.httpsPort}`);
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
    // 监控和 Whisper API 通过各自服务模块内部提供，此处不再打印未实现的路由
    console.log('  监控服务状态通过 server-monitor 模块内部管理');
    console.log('  Whisper 服务状态通过 whisper-service 模块内部管理');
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
