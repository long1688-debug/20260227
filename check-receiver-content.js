const fs = require('fs');
const path = require('path');

console.log('=== 检查 receiver 目录内容 ===\n');

const receiverDir = 'F:\\20260227\\tauri-app\\dist\\receiver';

function walk(dir, depth = 0) {
    const entries = fs.readdirSync(dir, { withFileTypes: true });
    for (const entry of entries) {
        const fullPath = path.join(dir, entry.name);
        const indent = '  '.repeat(depth);
        if (entry.isFile()) {
            const size = (fs.statSync(fullPath).size / 1024 / 1024).toFixed(2);
            console.log(`${indent}${entry.name} (${size} MB)`);
        } else if (entry.isDirectory()) {
            console.log(`${indent}${entry.name}/`);
            walk(fullPath, depth + 1);
        }
    }
}

walk(receiverDir);
