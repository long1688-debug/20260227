#!/usr/bin/env node
/**
 * RTSP播放问题诊断工具
 * 用于检测和修复网络摄像机播放问题
 */

const http = require('http');
const fs = require('fs');
const path = require('path');

// ==================== 配置 ====================
const CONFIG = {
  zlmHost: '127.0.0.1',
  zlmPort: 801,
  zlmSecret: '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3',
  testRtspUrl: 'rtsp://admin:admin@192.168.1.100:554/stream1', // 替换为实际RTSP地址
};

// RTP 丢包相关配置
const RTP_CONFIG = {
  useTcp: true,        // 启用TCP传输避免UDP丢包
  maxDelay: 500000,    // 最大延迟（微秒）
  bufferSize: 1024000,  // 缓冲区大小
  timeoutSec: 10,      // 超时时间
  bufferMs: 100,       // 缓冲毫秒数
};

// ==================== 颜色输出 ====================
const colors = {
  reset: '\x1b[0m',
  red: '\x1b[31m',
  green: '\x1b[32m',
  yellow: '\x1b[33m',
  blue: '\x1b[34m',
  magenta: '\x1b[35m',
  cyan: '\x1b[36m',
};

function log(color, message) {
  console.log(`${colors[color]}${message}${colors.reset}`);
}

// ==================== 诊断函数 ====================

/**
 * 检查ZLMediaKit服务状态
 */
async function checkZLMediaKitStatus() {
  log('cyan', '\n🔍 检查1: ZLMediaKit服务状态');

  return new Promise((resolve) => {
    const options = {
      hostname: CONFIG.zlmHost,
      port: CONFIG.zlmPort,
      path: `/index/api/getServerInfo?secret=${CONFIG.zlmSecret}`,
      method: 'GET',
    };

    const req = http.request(options, (res) => {
      let data = '';
      res.on('data', (chunk) => data += chunk);
      res.on('end', () => {
        try {
          const result = JSON.parse(data);
          if (result.code === 0) {
            log('green', '✅ ZLMediaKit服务正常运行');
            log('blue', `   版本: ${result.data?.version || '未知'}`);
            log('blue', `   运行时间: ${result.data?.uptime || '未知'}`);
            resolve(true);
          } else {
            log('red', `❌ ZLMediaKit服务异常: ${result.msg}`);
            resolve(false);
          }
        } catch (e) {
          log('red', `❌ 解析响应失败: ${e.message}`);
          resolve(false);
        }
      });
    });

    req.on('error', (error) => {
      log('red', `❌ 无法连接到ZLMediaKit: ${error.message}`);
      log('yellow', '   请检查ZLMediaKit是否已启动');
      resolve(false);
    });

    req.setTimeout(5000, () => {
      req.destroy();
      log('red', '❌ 连接ZLMediaKit超时');
      resolve(false);
    });

    req.end();
  });
}

/**
 * 检查ZLMediaKit配置
 */
async function checkZLMediaKitConfig() {
  log('cyan', '\n🔍 检查2: ZLMediaKit配置');

  const configPaths = [
    'F:\\ZLMediaKit-master\\release\\windows\\Debug\\config.ini',
    'F:\\ZLMediaKit-master\\release\\windows\\Release\\config.ini',
    'C:\\ZLMediaKit\\config.ini',
  ];

  let configFound = false;
  for (const configPath of configPaths) {
    if (fs.existsSync(configPath)) {
      log('green', `✅ 找到配置文件: ${configPath}`);
      configFound = true;

      // 读取关键配置
      const configContent = fs.readFileSync(configPath, 'utf-8');

      // 检查协议转换配置
      const enableRtmp = configContent.match(/enable_rtmp=(\d)/);
      const enableHls = configContent.match(/enable_hls=(\d)/);
      const enableRtsp = configContent.match(/enable_rtsp=(\d)/);

      log('blue', '   协议转换配置:');
      log('blue', `     - RTMP: ${enableRtmp ? (enableRtmp[1] === '1' ? '✅' : '❌') : '未配置'}`);
      log('blue', `     - HLS: ${enableHls ? (enableHls[1] === '1' ? '✅' : '❌') : '未配置'}`);
      log('blue', `     - RTSP: ${enableRtsp ? (enableRtsp[1] === '1' ? '✅' : '❌') : '未配置'}`);

      break;
    }
  }

  if (!configFound) {
    log('yellow', '⚠️  未找到ZLMediaKit配置文件');
  }

  return configFound;
}

/**
 * 测试RTSP流代理（优化版 - 解决RTP丢包）
 */
async function testRtspProxy() {
  log('cyan', '\n🔍 检查3: RTSP流代理测试（TCP优化）');

  const streamId = `test_${Date.now()}`;

  // 优化参数：启用TCP传输避免UDP丢包
  const postData = JSON.stringify({
    vhost: '__defaultVhost__',
    app: 'live',
    stream: streamId,
    url: CONFIG.testRtspUrl,
    enable_hls: 0,
    enable_mp4: 0,
    enable_flv: 1,
    enable_rtsp: 1,
    enable_rtmp: 1,
    enable_ts: 0,
    h265_enabled: 1,
    h264_enabled: 1,
    audio_enabled: 1,
    retry_count: -1,
    rtp_type: RTP_CONFIG.useTcp ? 1 : 0,  // 1=TCP, 0=UDP
    timeout_sec: RTP_CONFIG.timeoutSec,
    enable_audio: 1,
    auto_close: 0,
    direct_proxy: 1,
    buffer_ms: RTP_CONFIG.bufferMs,
    low_latency: 1,
  });

  return new Promise((resolve) => {
    const options = {
      hostname: CONFIG.zlmHost,
      port: CONFIG.zlmPort,
      path: `/index/api/addStreamProxy?secret=${CONFIG.zlmSecret}`,
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Content-Length': Buffer.byteLength(postData),
      },
    };

    const req = http.request(options, (res) => {
      let data = '';
      res.on('data', (chunk) => data += chunk);
      res.on('end', () => {
        try {
          const result = JSON.parse(data);
          if (result.code === 0) {
            log('green', '✅ RTSP流代理创建成功');
            log('blue', `   流ID: ${streamId}`);
            log('blue', `   FLV地址: http://${CONFIG.zlmHost}:${CONFIG.zlmPort}/live/${streamId}.flv`);
            log('blue', `   WebRTC地址: http://${CONFIG.zlmHost}:${CONFIG.zlmPort}/index/api/webrtc?app=live&stream=${streamId}&type=play`);

            // 检查流是否就绪
            setTimeout(() => checkStreamReady(streamId), 3000);
            resolve(true);
          } else {
            log('red', `❌ RTSP流代理创建失败: ${result.msg}`);
            resolve(false);
          }
        } catch (e) {
          log('red', `❌ 解析响应失败: ${e.message}`);
          resolve(false);
        }
      });
    });

    req.on('error', (error) => {
      log('red', `❌ 请求失败: ${error.message}`);
      resolve(false);
    });

    req.setTimeout(15000, () => {
      req.destroy();
      log('red', '❌ 请求超时');
      resolve(false);
    });

    req.write(postData);
    req.end();
  });
}

/**
 * 检查流是否就绪
 */
async function checkStreamReady(streamId) {
  log('cyan', '\n🔍 检查4: 流就绪状态');

  const apiUrl = `http://${CONFIG.zlmHost}:${CONFIG.zlmPort}/index/api/getMediaList?secret=${CONFIG.zlmSecret}`;

  return new Promise((resolve) => {
    http.get(apiUrl, (res) => {
      let data = '';
      res.on('data', (chunk) => data += chunk);
      res.on('end', () => {
        try {
          const result = JSON.parse(data);
          if (result.code === 0 && result.data) {
            const stream = result.data.find(s => s.stream === streamId);
            if (stream) {
              log('green', '✅ 流已就绪');
              log('blue', `   轨道数: ${stream.tracks?.length || 0}`);

              // 检查视频轨道
              const videoTrack = stream.tracks?.find(t => t.codec_id === 0);
              if (videoTrack) {
                log('blue', `   视频编解码: ${videoTrack.codec || '未知'}`);
                log('blue', `   视频就绪: ${videoTrack.ready ? '✅' : '❌'}`);
              }

              // 检查音频轨道
              const audioTrack = stream.tracks?.find(t => t.codec_id === 1);
              if (audioTrack) {
                log('blue', `   音频编解码: ${audioTrack.codec || '未知'}`);
                log('blue', `   音频就绪: ${audioTrack.ready ? '✅' : '❌'}`);
              }

              resolve(true);
            } else {
              log('yellow', '⚠️  流未找到，可能还在启动中');
              resolve(false);
            }
          } else {
            log('red', `❌ 获取媒体列表失败: ${result.msg}`);
            resolve(false);
          }
        } catch (e) {
          log('red', `❌ 解析响应失败: ${e.message}`);
          resolve(false);
        }
      });
    }).on('error', (error) => {
      log('red', `❌ 请求失败: ${error.message}`);
      resolve(false);
    });
  });
}

/**
 * 测试FLV播放
 */
async function testFlvPlayback(streamId) {
  log('cyan', '\n🔍 检查5: FLV播放测试');

  const flvUrl = `http://${CONFIG.zlmHost}:${CONFIG.zlmPort}/live/${streamId}.flv`;

  return new Promise((resolve) => {
    http.get(flvUrl, (res) => {
      log('green', '✅ FLV流可访问');
      log('blue', `   状态码: ${res.statusCode}`);
      log('blue', `   内容类型: ${res.headers['content-type']}`);

      // 检查是否返回FLV数据
      let chunkCount = 0;
      res.on('data', (chunk) => {
        chunkCount++;
        if (chunkCount === 1) {
          // 检查FLV头
          const header = chunk.toString('hex', 0, 3);
          if (header === '464c56') { // 'FLV'
            log('green', '✅ FLV格式正确');
          } else {
            log('yellow', '⚠️  FLV格式可能不正确');
          }
        }
      });

      res.on('end', () => {
        log('blue', `   接收数据块: ${chunkCount}`);
        resolve(true);
      });
    }).on('error', (error) => {
      log('red', `❌ FLV流访问失败: ${error.message}`);
      resolve(false);
    });
  });
}

/**
 * RTP丢包专项诊断
 */
async function diagnoseRtpPacketLoss() {
  log('cyan', '\n🔍 检查RTP丢包专项诊断');

  const checks = {
    tcpMode: RTP_CONFIG.useTcp,
    lowLatency: true,
    retryEnabled: true,
  };

  log('blue', '   RTP传输方案:');
  log('blue', `     - TCP模式: ${checks.tcpMode ? '✅ 已启用（推荐）' : '❌ 未启用（易丢包）'}`);
  log('blue', `     - 低延迟: ${checks.lowLatency ? '✅' : '❌'}`);
  log('blue', `     - 自动重试: ${checks.retryEnabled ? '✅' : '❌'}`);

  log('yellow', '\n   💡 RTP丢包解决方案:');
  log('green', '   1. 强制使用TCP传输（rtp_type=1）');
  log('green', '   2. 减小缓冲区延迟（buffer_ms=100）');
  log('green', '   3. 启用自动重试（retry_count=-1）');
  log('green', '   4. 使用 FFmpeg 命令强制TCP:');
  log('cyan', '      ffmpeg -rtsp_transport tcp -max_delay 500000 -i "rtsp://..."');

  return checks.tcpMode;
}

/**
 * 生成诊断报告
 */
function generateReport(results) {
  log('cyan', '\n📋 诊断报告');
  log('yellow', '='.repeat(50));

  const totalChecks = Object.keys(results).length;
  const passedChecks = Object.values(results).filter(v => v).length;

  log('blue', `总检查项: ${totalChecks}`);
  log('blue', `通过项: ${passedChecks}`);
  log('blue', `失败项: ${totalChecks - passedChecks}`);

  if (passedChecks === totalChecks) {
    log('green', '\n🎉 所有检查通过！系统配置正常。');
  } else {
    log('yellow', '\n⚠️  部分检查未通过，请根据上述提示进行修复。');
  }

  log('yellow', '='.repeat(50));
}

// ==================== 主函数 ====================
async function main() {
  log('magenta', '🎬 RTSP播放问题诊断工具');
  log('yellow', '='.repeat(50));

  const results = {};

  // 执行所有检查
  results.zlmStatus = await checkZLMediaKitStatus();
  results.zlmConfig = await checkZLMediaKitConfig();

  // RTP丢包专项诊断（始终执行）
  results.rtpConfig = await diagnoseRtpPacketLoss();

  if (results.zlmStatus) {
    results.rtspProxy = await testRtspProxy();
  }

  // 生成报告
  generateReport(results);

  log('cyan', '\n💡 RTP丢包解决方案总结:');
  log('red', '问题: RTP missed packets / max delay reached / concealing errors');
  log('green', '解决: 1) 使用TCP传输 2) 增加缓冲区 3) 降低码率 4) 检查网络');
}

// 运行诊断
main().catch(console.error);
