const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

console.log('=== 彻底清理 target 目录 ===');

const targetDir = 'F:\\20260227\\tauri-app\\target';

// 1. 杀掉所有可能占用 target 目录的进程
console.log('\n1. 杀掉占用进程...');
const processesToKill = [
    'node', 'npx', 'tauri', 'training-teaching-system',
    'TrainingTeachingSystem-Server', 'ollama'
];

for (const procName of processesToKill) {
    try {
        execSync(`taskkill /F /IM ${procName}.exe 2>nul`, { stdio: 'pipe' });
        console.log(`   ✅ 已杀掉: ${procName}`);
    } catch (e) {
        console.log(`   ℹ️  ${procName} 未运行`);
    }
}

// 2. 等待
console.log('\n2. 等待...');
execSync('powershell -Command "Start-Sleep -Seconds 5"', { stdio: 'pipe' });

// 3. 删除 target 目录
console.log('\n3. 删除 target 目录...');
try {
    if (fs.existsSync(targetDir)) {
        // 先尝试重命名
        const newDir = targetDir + '.old';
        try {
            fs.renameSync(targetDir, newDir);
            console.log('   ✅ 已重命名为 target.old');
            
            // 删除重命名后的目录
            fs.rmSync(newDir, { recursive: true, force: true });
            console.log('   ✅ target.old 已删除');
        } catch (e) {
            console.log(`   ❌ 重命名失败: ${e.message}`);
            
            // 直接删除
            try {
                fs.rmSync(targetDir, { recursive: true, force: true });
                console.log('   ✅ target 已删除');
            } catch (e2) {
                console.log(`   ❌ 删除失败: ${e2.message}`);
            }
        }
    } else {
        console.log('   ℹ️  target 目录不存在');
    }
} catch (e) {
    console.log(`   ❌ 删除失败: ${e.message}`);
}

console.log('\n=== 完成 ===');
