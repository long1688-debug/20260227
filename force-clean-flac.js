const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

console.log('=== 强制清理 FLAC-8.dll ===');

const targetFile = 'F:\\20260227\\tauri-app\\target\\release\\FLAC-8.dll';

// 1. 杀掉所有占用进程
console.log('\n1. 杀掉占用进程...');
try {
    execSync('taskkill /F /IM node.exe 2>nul', { stdio: 'pipe' });
    execSync('taskkill /F /IM npx.exe 2>nul', { stdio: 'pipe' });
    execSync('taskkill /F /IM tauri.exe 2>nul', { stdio: 'pipe' });
    execSync('taskkill /F /IM training-teaching-system.exe 2>nul', { stdio: 'pipe' });
    console.log('   ✅ 进程已清理');
} catch (e) {
    console.log('   ℹ️  无占用进程');
}

// 2. 等待
console.log('\n2. 等待...');
execSync('powershell -Command "Start-Sleep -Seconds 3"', { stdio: 'pipe' });

// 3. 删除文件
console.log('\n3. 删除 FLAC-8.dll...');
try {
    if (fs.existsSync(targetFile)) {
        fs.unlinkSync(targetFile);
        console.log('   ✅ FLAC-8.dll 已删除');
    } else {
        console.log('   ℹ️  FLAC-8.dll 不存在');
    }
} catch (e) {
    console.log(`   ❌ 删除失败: ${e.message}`);
}

console.log('\n=== 完成 ===');
