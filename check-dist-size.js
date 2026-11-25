const fs = require('fs');
const path = require('path');

console.log('=== 检查 dist 目录大小 ===\n');

const distDir = 'F:\\20260227\\tauri-app\\dist';
const dirs = fs.readdirSync(distDir);

dirs.forEach(dir => {
    const dirPath = path.join(distDir, dir);
    if (fs.statSync(dirPath).isDirectory()) {
        let totalSize = 0;
        function walk(current) {
            const entries = fs.readdirSync(current, { withFileTypes: true });
            for (const entry of entries) {
                const fullPath = path.join(current, entry.name);
                if (entry.isFile()) {
                    totalSize += fs.statSync(fullPath).size;
                } else if (entry.isDirectory()) {
                    walk(fullPath);
                }
            }
        }
        walk(dirPath);
        console.log(`${dir}: ${(totalSize / 1024 / 1024).toFixed(2)} MB`);
    }
});
