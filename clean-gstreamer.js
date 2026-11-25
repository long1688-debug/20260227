const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

console.log('=== 清理 GStreamer DLL 占用 ===\n');

const gstreamerDir = path.join(__dirname, 'tauri-app', 'src-tauri', 'gstreamer_dlls');
const targetDir = path.join(__dirname, 'tauri-app', 'target', 'release');

// 1. 杀掉可能的占用进程
console.log('1. 杀掉可能的占用进程...');
try {
  execSync('taskkill /F /IM tauri.exe 2>nul', { stdio: 'pipe' });
  execSync('taskkill /F /IM npx.exe 2>nul', { stdio: 'pipe' });
  console.log('   ✅ 进程已清理');
} catch (e) {
  console.log('   ℹ️  无占用进程');
}

// 2. 等待文件释放
console.log('2. 等待文件释放...');
execSync('powershell -Command "Start-Sleep -Seconds 3"', { stdio: 'pipe' });

// 3. 清理 gstreamer_dlls 目录
console.log('3. 清理 gstreamer_dlls 目录...');
if (fs.existsSync(gstreamerDir)) {
  try {
    const files = fs.readdirSync(gstreamerDir);
    files.forEach(file => {
      const filePath = path.join(gstreamerDir, file);
      try {
        fs.unlinkSync(filePath);
        console.log(`   ✅ 删除: ${file}`);
      } catch (e) {
        console.log(`   ❌ 删除失败: ${file} - ${e.message}`);
      }
    });
  } catch (e) {
    console.log(`   ℹ️  gstreamer_dlls 目录清理失败: ${e.message}`);
  }
}

// 4. 清理 target/release 中的 GStreamer DLL
console.log('4. 清理 target/release 中的 GStreamer DLL...');
if (fs.existsSync(targetDir)) {
  const dlls = fs.readdirSync(targetDir)
    .filter(f => f.endsWith('.dll') && (
      f.toLowerCase().includes('avcodec') ||
      f.toLowerCase().includes('avutil') ||
      f.toLowerCase().includes('avformat') ||
      f.toLowerCase().includes('avfilter') ||
      f.toLowerCase().includes('swresample') ||
      f.toLowerCase().includes('swscale')
    ));
  
  dlls.forEach(dll => {
    try {
      fs.unlinkSync(path.join(targetDir, dll));
      console.log(`   ✅ 删除: ${dll}`);
    } catch (e) {
      console.log(`   ❌ 删除失败: ${dll} - ${e.message}`);
    }
  });
}

console.log('\n=== 清理完成 ===');
console.log('请重新运行构建命令: npm run build:receiver');
