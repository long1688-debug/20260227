#!/usr/bin/env node
/**
 * CUDA 加速安装包 - 一键准备与打包脚本
 *
 * 用法:
 *   node scripts/build-cuda-installer.cjs          # 收集 DLL + 编译 iss
 *   node scripts/build-cuda-installer.cjs --check   # 仅检查前置条件
 *
 * 前置条件:
 *   1. CUDA Toolkit 12.x 已安装（提供 cudart/cublas）
 *   2. cuDNN 9.x DLL 已放入 cuda-files/（从 NVIDIA 官网下载）
 *   3. onnxruntime_providers_cuda.dll 已放入 cuda-files/（从 cuda feature 编译提取）
 */

const fs = require('fs');
const path = require('path');
const { execSync, execFileSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
const CUDA_FILES_DIR = path.join(ROOT, 'cuda-files');
const ISCC = 'C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe';
const ISS_FILE = path.join(ROOT, 'installer-cuda.iss');

// CUDA Toolkit 路径
const CUDA_BASE = 'C:\\Program Files\\NVIDIA GPU Computing Toolkit\\CUDA';

// 需要的 DLL 清单
const CUDA_RUNTIME_DLLS = [
  'cudart64_12.dll',
  'cublas64_12.dll',
  'cublasLt64_12.dll',
];

const CUDNN_DLLS = [
  'cudnn64_9.dll',
  'cudnn_ops_infer64_9.dll',
  'cudnn_cnn_infer64_9.dll',
  'cudnn_adv_infer64_9.dll',
];

const ONNXRUNTIME_DLLS = [
  'onnxruntime_providers_cuda.dll',
  'onnxruntime_providers_shared.dll',
];

function log(msg) { console.log('[build-cuda] ' + msg); }
function warn(msg) { console.warn('[WARN] ' + msg); }
function ok(msg) { console.log('[OK] ' + msg); }
function fail(msg) { console.error('[FAIL] ' + msg); }

function fileExists(p) { try { return fs.statSync(p).isFile(); } catch(e) { return false; } }
function fileSize(p) { try { return fs.statSync(p).size; } catch(e) { return 0; } }
function mb(bytes) { return (bytes / 1048576).toFixed(1) + ' MB'; }

function copyFile(src, dst) {
  fs.copyFileSync(src, dst);
  log('  ' + path.basename(src) + ' (' + mb(fileSize(src)) + ') -> ' + dst);
}

// 1. 从系统 CUDA Toolkit 收集 CUDA Runtime DLL
function collectCudaRuntime() {
  log('=== 1. 收集 CUDA Runtime DLL ===');
  if (!fs.existsSync(CUDA_BASE)) {
    fail('CUDA Toolkit 未安装: ' + CUDA_BASE);
    return false;
  }
  var versions = fs.readdirSync(CUDA_BASE).filter(function(v) {
    return fs.existsSync(path.join(CUDA_BASE, v, 'bin'));
  });
  if (versions.length === 0) {
    fail('未找到 CUDA Toolkit bin 目录');
    return false;
  }
  var cudaBin = path.join(CUDA_BASE, versions[0], 'bin');
  log('  CUDA Toolkit: ' + versions[0] + ' (' + cudaBin + ')');

  var allFound = true;
  CUDA_RUNTIME_DLLS.forEach(function(dll) {
    var src = path.join(cudaBin, dll);
    var dst = path.join(CUDA_FILES_DIR, dll);
    if (fileExists(src)) {
      copyFile(src, dst);
      ok(dll);
    } else {
      fail('缺失: ' + dll + ' (在 ' + cudaBin + ')');
      allFound = false;
    }
  });
  return allFound;
}

// 2. 检查 cuDNN 9.x
function checkCudnn() {
  log('=== 2. 检查 cuDNN 9.x DLL ===');
  var allFound = true;
  CUDNN_DLLS.forEach(function(dll) {
    var p = path.join(CUDA_FILES_DIR, dll);
    if (fileExists(p)) {
      ok(dll + ' (' + mb(fileSize(p)) + ')');
    } else {
      warn('缺失: ' + dll);
      allFound = false;
    }
  });
  if (!allFound) {
    log('');
    log('cuDNN 9.x 获取方式:');
    log('  1. 访问 NVIDIA cuDNN 下载页（需 NVIDIA 账号）');
    log('  2. 下载 cuDNN 9.x for CUDA 12.x (Windows x86_64)');
    log('  3. 解压后将 bin/ 下的 DLL 拷贝到: ' + CUDA_FILES_DIR);
    log('');
  }
  return allFound;
}

// 3. 检查 onnxruntime CUDA providers
function checkOnnxProviders() {
  log('=== 3. 检查 ONNX Runtime CUDA Provider DLL ===');
  var allFound = true;
  ONNXRUNTIME_DLLS.forEach(function(dll) {
    var p = path.join(CUDA_FILES_DIR, dll);
    if (fileExists(p)) {
      ok(dll + ' (' + mb(fileSize(p)) + ')');
    } else {
      warn('缺失: ' + dll);
      allFound = false;
    }
  });
  if (!allFound) {
    log('');
    log('ONNX Runtime CUDA Provider 获取方式:');
    log('  1. 临时修改 Cargo.toml: features = ["directml", "cuda"]');
    log('  2. 编译: cd tauri-app/src-tauri && cargo build --release --features role-teacher');
    log('  3. 从 target/release/ 提取以下 DLL 到 ' + CUDA_FILES_DIR + ':');
    ONNXRUNTIME_DLLS.forEach(function(d) { log('     - ' + d); });
    log('  4. 恢复 Cargo.toml: features = ["directml"]');
    log('');
  }
  return allFound;
}

// 4. 编译 Inno Setup 安装包
function buildInstaller() {
  log('=== 4. 编译 CUDA 加速安装包 ===');
  if (!fileExists(ISCC)) {
    fail('ISCC 未找到: ' + ISCC);
    return false;
  }
  if (!fileExists(ISS_FILE)) {
    fail('iss 脚本未找到: ' + ISS_FILE);
    return false;
  }
  log('  ISCC: ' + ISCC);
  log('  ISS: ' + ISS_FILE);
  try {
    execFileSync(ISCC, [ISS_FILE], { stdio: 'inherit', cwd: ROOT });
    ok('安装包编译完成');
    var outputFile = path.join(ROOT, 'CUDA-Acceleration-Setup-2.0.0.exe');
    if (fileExists(outputFile)) {
      ok('产物: ' + outputFile + ' (' + mb(fileSize(outputFile)) + ')');
    }
    return true;
  } catch(e) {
    fail('ISCC 编译失败: ' + e.message);
    return false;
  }
}

// 主流程
function main() {
  var checkOnly = process.argv.indexOf('--check') !== -1;
  log('CUDA 加速安装包构建工具');
  log('');

  // 创建 cuda-files 目录
  if (!fs.existsSync(CUDA_FILES_DIR)) {
    fs.mkdirSync(CUDA_FILES_DIR, { recursive: true });
    log('已创建: ' + CUDA_FILES_DIR);
  }

  var r1 = collectCudaRuntime();
  var r2 = checkCudnn();
  var r3 = checkOnnxProviders();
  log('');

  if (checkOnly) {
    log('=== 检查结果 ===');
    log('  CUDA Runtime: ' + (r1 ? 'OK' : '缺失'));
    log('  cuDNN 9.x: ' + (r2 ? 'OK' : '缺失'));
    log('  ONNX Runtime CUDA: ' + (r3 ? 'OK' : '缺失'));
    process.exit(r1 && r2 && r3 ? 0 : 1);
    return;
  }

  if (!r1) {
    fail('CUDA Runtime DLL 缺失，无法继续');
    process.exit(1);
    return;
  }
  if (!r2 || !r3) {
    warn('部分 DLL 缺失，安装包将生成但可能不完整');
    warn('缺失的 DLL 在安装时会跳过（skipifsourcedoesntexist）');
    log('');
  }

  buildInstaller();
}

main();
