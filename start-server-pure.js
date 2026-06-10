// 直接启动后端服务器
const { spawn } = require('child_process');
const path = require('path');

console.log('正在启动后端服务器...');

// 直接执行node命令，不使用任何shell
const serverProcess = spawn('node', [path.join(__dirname, 'server', 'server.js')], {
  stdio: 'inherit',
  shell: false,
  env: {
    PATH: process.env.PATH,
    NODE_ENV: 'development'
  }
});

serverProcess.on('exit', (code) => {
  console.log(`服务器进程退出，代码: ${code}`);
});

serverProcess.on('error', (err) => {
  console.error('启动服务器失败:', err);
});

console.log('后端服务器启动完成！');
