const fs = require('fs');
const path = require('path');

console.log('=== 最终安装包产物 ===\n');

const rootDir = 'F:\\20260227';
const files = fs.readdirSync(rootDir)
    .filter(f => f.endsWith('.exe') && (f.includes('Setup') || f.includes('Training')))
    .map(f => {
        const filePath = path.join(rootDir, f);
        const stats = fs.statSync(filePath);
        return {
            name: f,
            size: (stats.size / 1024 / 1024).toFixed(2),
            date: stats.mtime.toLocaleString('zh-CN')
        };
    });

files.forEach(f => {
    console.log(`${f.name}`);
    console.log(`  大小: ${f.size} MB`);
    console.log(`  时间: ${f.date}`);
    console.log('');
});
