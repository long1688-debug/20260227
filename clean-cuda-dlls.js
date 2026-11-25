const fs = require('fs');
const path = require('path');

const targetDir = path.join(__dirname, 'tauri-app', 'target', 'release');

if (!fs.existsSync(targetDir)) {
  console.log('target/release 目录不存在，无需清理');
  process.exit(0);
}

const dlls = fs.readdirSync(targetDir)
  .filter(f => f.endsWith('.dll'))
  .filter(f => {
    const lower = f.toLowerCase();
    return lower.includes('cudnn') || 
           lower.includes('onnxruntime_providers_cuda') ||
           lower.includes('onnxruntime_providers_shared') ||
           lower.includes('onnxruntime_providers_tensorrt');
  });

if (dlls.length === 0) {
  console.log('未发现 CUDA 残留 DLL，无需清理');
  process.exit(0);
}

console.log(`发现 ${dlls.length} 个 CUDA 残留 DLL，开始清理...\n`);

let totalSize = 0;
dlls.forEach(f => {
  const filePath = path.join(targetDir, f);
  const size = fs.statSync(filePath).size;
  totalSize += size;
  fs.unlinkSync(filePath);
  console.log(`✅ 已删除: ${f} (${(size / 1024 / 1024).toFixed(2)} MB)`);
});

console.log(`\n总计清理: ${(totalSize / 1024 / 1024).toFixed(2)} MB`);
console.log('清理完成');
