const fs = require('fs');
const path = require('path');

console.log('=== 检查前端源码与 dist 时间戳 ===\n');

const tauriDir = path.join(__dirname, 'tauri-app');
const distDir = path.join(tauriDir, 'dist');
const srcDir = path.join(tauriDir, 'src');

// 检查 dist 目录是否存在
if (!fs.existsSync(distDir)) {
  console.log('❌ dist 目录不存在，需要构建前端');
  process.exit(1);
}

// 获取 dist 目录的最新修改时间
function getLatestMtime(dir) {
  let latest = 0;
  function walk(current) {
    const entries = fs.readdirSync(current, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = path.join(current, entry.name);
      const stat = fs.statSync(fullPath);
      if (stat.mtimeMs > latest) {
        latest = stat.mtimeMs;
      }
      if (entry.isDirectory()) {
        walk(fullPath);
      }
    }
  }
  walk(dir);
  return latest;
}

const distMtime = getLatestMtime(distDir);
console.log(`dist 最新修改时间: ${new Date(distMtime).toLocaleString()}`);

// 获取 src 目录的最新修改时间
const srcMtime = getLatestMtime(srcDir);
console.log(`src 最新修改时间: ${new Date(srcMtime).toLocaleString()}`);

// 比较时间戳
if (srcMtime > distMtime) {
  console.log('\n⚠️ 前端源码比 dist 新，需要重新构建前端');
  console.log(`  源码更新于: ${new Date(srcMtime).toLocaleString()}`);
  console.log(`  dist 构建于: ${new Date(distMtime).toLocaleString()}`);
  console.log(`  时间差: ${((srcMtime - distMtime) / 1000).toFixed(0)} 秒`);
  process.exit(1);
} else {
  console.log('\n✅ dist 是最新的，无需重新构建前端');
  process.exit(0);
}
