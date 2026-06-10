const { spawn } = require('child_process');
const path = require('path');

// 启动后端服务器
const serverProc = spawn('node', ['server.js'], {
  cwd: path.join(__dirname, 'server'),
  stdio: 'inherit',
  shell: true
});

serverProc.on('exit', (code) => {
  console.log(`后端服务器退出，代码: ${code}`);
});

serverProc.on('error', (err) => {
  console.error(`启动后端服务器失败: ${err.message}`);
});

console.log('正在启动后端服务器...');
