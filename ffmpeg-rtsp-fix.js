#!/usr/bin/env node
/**
 * FFmpeg RTSP 丢包修复命令生成器
 * 生成优化的 FFmpeg 命令解决 RTP 丢包问题
 */

const fs = require('fs');
const path = require('path');

const colors = {
  reset: '\x1b[0m',
  red: '\x1b[31m',
  green: '\x1b[32m',
  yellow: '\x1b[33m',
  blue: '\x1b[34m',
  cyan: '\x1b[36m',
  white: '\x1b[37m',
};

function log(color, message) {
  console.log(`${colors[color]}${message}${colors.reset}`);
}

// RTP 丢包解决方案命令模板
const SOLUTIONS = {
  tcp_transport: {
    name: 'TCP 传输（强烈推荐）',
    desc: '避免 UDP 丢包，确保数据可靠到达',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -i "${rtspUrl}" -c copy "${output}"`
  },
  tcp_timestamps: {
    name: 'TCP + 时间戳修复',
    desc: 'TCP传输 + 修复丢包引起的时间戳问题',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -use_wallclock_as_timestamps 1 -fflags +genpts+igndts -vsync cfr -i "${rtspUrl}" -c copy "${output}"`
  },
  tcp_with_buffer: {
    name: 'TCP + 缓冲优化',
    desc: 'TCP传输 + 增大缓冲区容忍网络抖动',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -max_delay 500000 -buffer_size 1024000 -use_wallclock_as_timestamps 1 -fflags +genpts+igndts -i "${rtspUrl}" -c copy "${output}"`
  },
  tcp_timestamps_full: {
    name: 'TCP + 完整时间戳修复（荐）',
    desc: '强制时间戳重置，解决Non-monotonic DTS',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -use_wallclock_as_timestamps 1 -fflags +genpts+igndts -video_track_timescale 90000 -vsync cfr -i "${rtspUrl}" -c copy -avoid_negative_ts make_zero "${output}"`
  },
  tcp_with_retry: {
    name: 'TCP + 重试机制',
    desc: 'TCP传输 + 自动重连',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -timeout 5000000 -use_wallclock_as_timestamps 1 -fflags +genpts -i "${rtspUrl}" -c copy "${output}"`
  },
  reconnect: {
    name: '自动重连',
    desc: '当流中断时自动重连',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -rw_timeout 5000000 -i "${rtspUrl}" -c copy -fflags +genpts "${output}"`
  },
  low_latency: {
    name: '低延迟模式',
    desc: '减少延迟，及时丢弃过期帧',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -max_delay 100000 -fflags nobuffer+genpts -flags low_delay -use_wallclock_as_timestamps 1 -i "${rtspUrl}" -c copy "${output}"`
  },
  ultra_low_latency: {
    name: '超低延迟（荐）',
    desc: '最小延迟，实时流推荐',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -fflags nobuffer+genpts+igndts -flags low_delay -use_wallclock_as_timestamps 1 -max_delay 100000 -i "${rtspUrl}" -c copy -f flv "${output.replace('.mp4', '.flv')}"`
  },
  analyze_h264: {
    name: 'H.264 错误恢复',
    desc: '启用错误隐藏，降低帧依赖',
    cmd: (rtspUrl, output) => `ffmpeg -rtsp_transport tcp -use_wallclock_as_timestamps 1 -fflags +genpts -i "${rtspUrl}" -c:v libx264 -err_detect ignore_err -x264-params keyint=30:scenecut=0 -c:a copy "${output}"`
  }
};

function printSolutions(rtspUrl, output) {
  log('magenta', '🛠️ FFmpeg RTSP 丢包修复命令');
  log('yellow', '='.repeat(60));

  log('cyan', `\n目标地址: ${rtspUrl}`);
  log('cyan', `输出文件: ${output}\n`);

  Object.entries(SOLUTIONS).forEach(([key, sol]) => {
    log('green', `\n【${sol.name}】`);
    log('blue', `   说明: ${sol.desc}`);
    log('yellow', `   命令: ${sol.cmd(rtspUrl, output)}`);
  });

  log('yellow', '\n' + '='.repeat(60));
  log('red', '\n⚠️ 核心原理:');
  log('white', '1. UDP → TCP: 解决 "missed X packets" 丢包问题');
  log('white', '2. max_delay: 解决 "max delay reached" 缓冲溢出问题');
  log('white', '3. error_detect: 解决 "concealing errors" 解码错误');
  log('white', '4. keyint=30: 增加I帧频率降低P帧依赖');
}

function main() {
  const args = process.argv.slice(2);

  if (args.length < 1) {
    console.log('用法: node ffmpeg-rtsp-fix.js <rtsp_url> [output_file]');
    console.log('示例: node ffmpeg-rtsp-fix.js "rtsp://admin:admin@192.168.1.100:554/stream1" output.mp4');
    process.exit(1);
  }

  const rtspUrl = args[0];
  const output = args[1] || 'output.mp4';

  printSolutions(rtspUrl, output);
}

main();