const fs = require('fs');
const path = require('path');

console.log('=== 清理接收端 dist 目录中的 AI 文件 ===\n');

const receiverDir = 'F:\\20260227\\tauri-app\\dist\\receiver';

// 要删除的目录
const dirsToRemove = ['mediapipe', 'models', 'ort'];

let totalRemoved = 0;

dirsToRemove.forEach(dir => {
    const dirPath = path.join(receiverDir, dir);
    if (fs.existsSync(dirPath)) {
        // 计算目录大小
        let size = 0;
        function calcSize(current) {
            const entries = fs.readdirSync(current, { withFileTypes: true });
            for (const entry of entries) {
                const fullPath = path.join(current, entry.name);
                if (entry.isFile()) {
                    size += fs.statSync(fullPath).size;
                } else if (entry.isDirectory()) {
                    calcSize(fullPath);
                }
            }
        }
        calcSize(dirPath);
        
        // 删除目录
        fs.rmSync(dirPath, { recursive: true, force: true });
        totalRemoved += size;
        console.log(`✅ 已删除 ${dir}/ (${(size / 1024 / 1024).toFixed(2)} MB)`);
    } else {
        console.log(`ℹ️  ${dir}/ 不存在`);
    }
});

console.log(`\n总计清理: ${(totalRemoved / 1024 / 1024).toFixed(2)} MB`);
console.log('清理完成！');
