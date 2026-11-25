const fs = require('fs');
const path = require('path');

console.log('=== 检查构建前置条件 ===\n');

// 1. 检查 Cargo.toml 的 cuda feature
const cargoPath = path.join(__dirname, 'tauri-app', 'src-tauri', 'Cargo.toml');
const cargoContent = fs.readFileSync(cargoPath, 'utf-8');
const hasCudaFeature = cargoContent.includes('features = ["directml", "cuda"]');
console.log('1. Cargo.toml cuda feature:', hasCudaFeature ? '⚠️ 仍启用（应移除）' : '✅ 已移除');

// 2. 检查 target/release 目录
const targetDir = path.join(__dirname, 'tauri-app', 'target', 'release');
const targetExists = fs.existsSync(targetDir);
console.log('2. target/release 目录:', targetExists ? '✅ 存在' : '❌ 不存在');

// 3. 检查 CUDA 残留 DLL
if (targetExists) {
  const dlls = fs.readdirSync(targetDir)
    .filter(f => f.endsWith('.dll'))
    .filter(f => f.toLowerCase().includes('cudnn') || f.toLowerCase().includes('onnxruntime_providers'));
  
  if (dlls.length > 0) {
    console.log('3. CUDA 残留 DLL:', `⚠️ 发现 ${dlls.length} 个文件`);
    dlls.forEach(f => {
      const filePath = path.join(targetDir, f);
      const size = (fs.statSync(filePath).size / 1024 / 1024).toFixed(2);
      console.log(`   - ${f} (${size} MB)`);
    });
  } else {
    console.log('3. CUDA 残留 DLL: ✅ 无残留');
  }
}

// 4. 检查前端 dist 目录
const distDir = path.join(__dirname, 'tauri-app', 'dist');
const distExists = fs.existsSync(distDir);
console.log('4. 前端 dist 目录:', distExists ? '✅ 存在' : '❌ 不存在');

// 5. 检查 Inno Setup
const isccPath = 'C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe';
const isccExists = fs.existsSync(isccPath);
console.log('5. Inno Setup (ISCC.exe):', isccExists ? '✅ 已安装' : '❌ 未安装');

console.log('\n=== 检查完成 ===');
