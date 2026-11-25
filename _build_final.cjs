const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const ROOT = 'F:/20260227';
const iss = fs.readFileSync(path.join(ROOT, 'installer-cuda.iss'), 'utf8');
// 用中等压缩平衡速度和体积
const testIss = iss
  .replace('Compression=lzma2/ultra64', 'Compression=lzma2/normal')
  .replace('SolidCompression=yes', 'SolidCompression=yes')
  .replace('LZMADictionarySize=262144', 'LZMADictionarySize=65536')
  ., 'LZMANumFastBytes=128');

const testFile = path.join(ROOT, 'installer-cuda-build.iss');
fs.writeFileSync(testFile, testIss);

console.log('正在用中等压缩编译 CUDA 安装包（1.5GB DLL）...');
console.log('这可能需要几分钟...');
try {
  var output = execFileSync('C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe', [testFile], {
    encoding: 'utf8',
    timeout: 600000,
    cwd: ROOT,
    stdio: ['pipe', 'pipe', 'pipe']
  });
  console.log('ISCC 编译成功!');
  var outFile = path.join(ROOT, 'CUDA-Acceleration-Setup-2.0.0.exe');
  if (fs.existsSync(outFile)) {
    var sz = fs.statSync(outFile).size;
    console.log('安装包: ' + outFile);
    console.log('大小: ' + (sz/1048576).toFixed(1) + ' MB');
  }
} catch(e) {
  var out = (e.stdout || '') + (e.stderr || '');
  var lines = out.split('\n');
  lines.forEach(function(l) {
    if (2 && l.trim()) console.log(l.trim());
  });
  console.log('exit: ' + e.status);
} finally {
  try { fs.unlinkSync(testFile); } catch(e) {}
  // 清理后台编译的临时文件
  try { fs.unlinkSync(path.join(ROOT, '_iscc_cuda.ps1')); } catch(e) {}
  try { fs.unlinkSync(path.join(ROOT, 'iscc_cuda.log')); } catch(e) {}
}
