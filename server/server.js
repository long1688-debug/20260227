const http = require('http');
const https = require('https');
const fs = require('fs');
const path = require('path');

const { CONFIG, setWsServer, setHttpsServer } = require('./lib/state');
const { ensureCertificate, checkFfmpegAvailable, getLocalIP } = require('./lib/utils');
const { attachCastWebSocketServer, cleanupAllWaitingSessions, cleanupExpiredCastSessions } = require('./lib/cast-ws');
const { createWebSocketServer } = require('./lib/ws-server');
const handleRequest = require('./routes/index');
const { whisperService } = require('./services/whisper-service');
const serverMonitor = require('./services/server-monitor');

function createRequestHandler() {
    return (req, res) => {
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

        handleRequest(req, res, pathname, url);
    };
}

function createHttpServer() {
    return http.createServer(createRequestHandler());
}

function createHttpsServer() {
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

console.log('==========================================');
console.log('  🎓 实训教学系统 - 后端服务器');
console.log('==========================================');
console.log();

if (!fs.existsSync(CONFIG.dataDir)) {
    fs.mkdirSync(CONFIG.dataDir, { recursive: true });
}

(async () => {
    console.log('🔍 系统环境检测:');

    const ffmpegAvailable = await checkFfmpegAvailable();
    console.log(ffmpegAvailable ? '  ✓ FFmpeg 可用' : '  ✗ FFmpeg 不可用');

    const whisperStatus = await whisperService.getStatus();
    console.log(whisperStatus.available ? '  ✓ Whisper 可用' : '  ✗ Whisper 不可用');
    if (!whisperStatus.available) {
        console.log('     💡 请安装 Python 和 whisper 库: pip install openai-whisper');
    }

    console.log();
})();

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

const httpsServer = createHttpsServer();
setHttpsServer(httpsServer);

if (httpsServer) {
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
    console.log('  监控服务状态通过 server-monitor 模块内部管理');
    console.log('  Whisper 服务状态通过 whisper-service 模块内部管理');
});

const wsServer = createWebSocketServer();
setWsServer(wsServer);
const wsDisplayHost = CONFIG.publicHost || getLocalIP();
console.log(`✓ WebSocket 服务器运行在 ws://${wsDisplayHost}:${CONFIG.wsPort}/ws`);

cleanupAllWaitingSessions();

(async () => {
    const whisperStatus = await whisperService.initialize();
    serverMonitor.updateService('whisper', whisperStatus.available ? 'online' : 'offline', '-');
})();

serverMonitor.log('success', '系统启动', '系统监控模块已加载');
serverMonitor.updateService('nodeServer', 'online', CONFIG.httpPort);
serverMonitor.updateService('websocket', 'online', CONFIG.wsPort);

console.log();
console.log('按 Ctrl+C 停止服务器');
console.log('==========================================');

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

setInterval(cleanupExpiredCastSessions, 30000);
console.log('[投屏] 会话过期清理已启动 (间隔30秒, 过期时间5分钟)');
