#!/usr/bin/env node
/**
 * 打包依赖文件检查脚本
 * 用途: 在执行 Tauri 构建或 Inno Setup 打包前，检查所有必需文件是否存在
 * 运行: node scripts/check-build-deps.cjs
 */

const fs = require('fs');
const path = require('path');

const PROJECT_ROOT = path.resolve(__dirname, '../..');
const TAURI_APP = path.resolve(PROJECT_ROOT, 'tauri-app');
const SRC_TAURI = path.resolve(TAURI_APP, 'src-tauri');
const SERVER_DIR = path.resolve(PROJECT_ROOT, 'server');

// 颜色输出
const colors = {
  reset: '\x1b[0m',
  red: '\x1b[31m',
  green: '\x1b[32m',
  yellow: '\x1b[33m',
  blue: '\x1b[34m',
  cyan: '\x1b[36m',
};

function log(color, msg) {
  console.log(`${color}${msg}${colors.reset}`);
}

function checkFile(relativePath, description) {
  const fullPath = path.resolve(PROJECT_ROOT, relativePath);
  const exists = fs.existsSync(fullPath);

  if (exists) {
    log(colors.green, `  ✓ ${relativePath}`);
    if (description) log(colors.green, `    └─ ${description}`);
    return true;
  } else {
    log(colors.red, `  ✗ ${relativePath}`);
    if (description) log(colors.red, `    └─ ${description}`);
    return false;
  }
}

function checkDir(relativePath, description) {
  const fullPath = path.resolve(PROJECT_ROOT, relativePath);
  const exists = fs.existsSync(fullPath) && fs.statSync(fullPath).isDirectory();

  if (exists) {
    const files = fs.readdirSync(fullPath);
    log(colors.green, `  ✓ ${relativePath}/ (${files.length} 个文件)`);
    if (description) log(colors.green, `    └─ ${description}`);
    return true;
  } else {
    log(colors.red, `  ✗ ${relativePath}/`);
    if (description) log(colors.red, `    └─ ${description}`);
    return false;
  }
}

function checkGlob(pattern, description) {
  const glob = require('glob');
  const fullPath = path.resolve(PROJECT_ROOT, pattern);
  const files = glob.sync(fullPath);

  if (files.length > 0) {
    log(colors.green, `  ✓ ${pattern} (${files.length} 个文件)`);
    if (description) log(colors.green, `    └─ ${description}`);
    return true;
  } else {
    log(colors.red, `  ✗ ${pattern}`);
    if (description) log(colors.red, `    └─ ${description}`);
    return false;
  }
}

// 主检查逻辑
function main() {
  log(colors.cyan, '═══════════════════════════════════════════════════════');
  log(colors.cyan, '  打包依赖文件检查');
  log(colors.cyan, '═══════════════════════════════════════════════════════\n');

  let allPassed = true;
  let totalChecks = 0;
  let passedChecks = 0;

  function check(relativePath, description, type = 'file') {
    totalChecks++;
    let result;
    if (type === 'dir') {
      result = checkDir(relativePath, description);
    } else if (type === 'glob') {
      result = checkGlob(relativePath, description);
    } else {
      result = checkFile(relativePath, description);
    }
    if (result) passedChecks++;
    else allPassed = false;
    console.log();
  }

  // 1. Tauri 核心 DLL（构建后生成）
  log(colors.blue, '📦 Tauri 构建产物（需先执行 tauri build）');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/target/release/*.dll', 'Tauri 运行时 DLL（构建后生成）', 'glob');
  check('tauri-app/target/release/lib/gstreamer-1.0', 'GStreamer 插件目录', 'dir');
  console.log();

  // 2. 第三方 DLL
  log(colors.blue, '🔧 第三方 DLL 文件');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/src-tauri/MRCamera.dll', '相机 DLL');
  check('tauri-app/src-tauri/MediaCoreX.dll', '媒体核心 DLL');
  check('tauri-app/src-tauri/VCAM_x64.dll', '虚拟相机 DLL (x64)');
  check('tauri-app/src-tauri/VCAM_x86.dll', '虚拟相机 DLL (x86)');
  check('tauri-app/src-tauri/h264_qsv_encoder.dll', 'Intel QSV H.264 编码器');
  check('tauri-app/src-tauri/hi_mjpeg_dec_w64.dll', 'MJPEG 解码器');
  check('tauri-app/src-tauri/libavserver_MT.dll', '视频服务器库');
  check('tauri-app/src-tauri/libmrsoap.dll', 'SOAP 协议库');
  check('tauri-app/src-tauri/libyuv.dll', 'YUV 转换库');
  check('tauri-app/src-tauri/wgc.dll', 'Windows 图形捕获');
  check('tauri-app/src-tauri/xvidcore.dll', 'XVID 编码器');
  console.log();

  // 3. VC++ 运行时
  log(colors.blue, '📦 VC++ 运行时');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/src-tauri/vc_redist.x64.exe', 'VC++ Redistributable 安装器');
  console.log();

  // 4. GStreamer DLLs
  log(colors.blue, '🎬 GStreamer 运行时');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/src-tauri/gstreamer_dlls/bin', 'GStreamer 核心 DLL', 'dir');
  check('tauri-app/src-tauri/gstreamer_dlls/lib/gstreamer-1.0', 'GStreamer 插件', 'dir');
  console.log();

  // 5. AI 模型文件
  log(colors.blue, '🤖 AI 模型文件');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/models/yolov8n.onnx', 'YOLOv8 目标检测模型');
  check('tauri-app/models/isnet_rmbg.onnx', 'ISNet 背景分割模型');
  check('tauri-app/models/ggml-base.bin', 'Whisper 语音识别模型');
  check('tauri-app/models/person_reid_youtu_2021nov.onnx', '人员重识别模型');
  console.log();

  // 6. 工具文件
  log(colors.blue, '🛠️ 工具与诊断文件');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/src-tauri/bin/ffmpeg.exe', 'FFmpeg 工具');
  check('tauri-app/src-tauri/bin/ffprobe.exe', 'FFprobe 工具');
  check('tauri-app/src-tauri/bin/ollama.exe', 'Ollama AI 助手');
  check('diagnose.bat', '系统诊断脚本');
  check('auto-fix.bat', '一键修复脚本');
  check('QUICK_TROUBLESHOOTING.md', '故障排查指南');
  console.log();

  // 7. 服务端文件
  log(colors.blue, '🖥️ 服务端文件');
  log(colors.blue, '─'.repeat(50));
  check('server/dist/TrainingTeachingSystem-Server.exe', '服务端主程序');
  check('server/config.json', '服务端配置文件');
  check('server/web', '服务端 Web 界面', 'dir');
  check('server/license_data', '许可证数据目录', 'dir');
  check('server/certs', '证书目录', 'dir');
  console.log();

  // 8. 图标文件
  log(colors.blue, '🎨 图标文件');
  log(colors.blue, '─'.repeat(50));
  check('tauri-app/src-tauri/icons/icon.ico', '安装器图标 (ICO)');
  check('tauri-app/src-tauri/icons/icon.png', '应用图标 (PNG)');
  check('tauri-app/src-tauri/icons/32x32.png', '32x32 图标');
  check('tauri-app/src-tauri/icons/128x128.png', '128x128 图标');
  check('tauri-app/src-tauri/icons/128x128@2x.png', '256x256 图标');
  console.log();

  // 9. Inno Setup 语言文件
  log(colors.blue, '🌐 Inno Setup 语言文件');
  log(colors.blue, '─'.repeat(50));
  check('ChineseSimplified.isl', '简体中文语言包');
  console.log();

  // 汇总
  log(colors.cyan, '═══════════════════════════════════════════════════════');
  log(colors.cyan, `  检查完成: ${passedChecks}/${totalChecks} 通过`);
  log(colors.cyan, '═══════════════════════════════════════════════════════\n');

  if (allPassed) {
    log(colors.green, '✅ 所有依赖文件已就绪，可以开始打包！');
    process.exit(0);
  } else {
    log(colors.red, '❌ 部分文件缺失，请补充后再执行打包。');
    log(colors.yellow, '\n💡 提示:');
    log(colors.yellow, '   - 第三方 DLL 请参考: tauri-app/src-tauri/MISSING_DLLS_README.md');
    log(colors.yellow, '   - VC++ 运行时请运行: tauri-app/src-tauri/download_vc_redist.ps1');
    log(colors.yellow, '   - Tauri 构建产物需要先执行: npm run build:teacher\n');
    process.exit(1);
  }
}

main();
