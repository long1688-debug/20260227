const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

console.log('=== 强制清理 FLAC-8.dll ===');

const targetFile = 'F:\\20260227\\tauri-app\\target\\release\\FLAC-8.dll';

// 1. 杀掉进程 PID 45668
console.log('\n1. 杀掉进程 PID 45668...');
try {
    execSync('taskkill /F /PID 45668 2>nul', { stdio: 'pipe' });
    console.log('   ✅ 进程已杀掉');
} catch (e) {
    console.log('   ℹ️  进程可能已不存在');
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
    
    // 尝试重命名
    console.log('\n4. 尝试重命名...');
    try {
        const newFile = targetFile + '.old';
        fs.renameSync(targetFile, newFile);
        console.log('   ✅ 已重命名为 FLAC-8.dll.old');
        
        // 删除重命名后的文件
        fs.unlinkSync(newFile);
        console.log('   ✅ 已删除重命名后的文件');
    } catch (e2) {
        console.log(`   ❌ 重命名也失败: ${e2.message}`);
    }
}

console.log('\n=== 完成 ===');
