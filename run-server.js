// 直接运行后端服务器
const { spawn } = require('child_process');
const path = require('path');

const serverProcess = spawn(process.execPath, [path.join(__dirname, 'server', 'server.js')], {
  stdio: 'inherit',
  env: {
    // 只传递必要的环境变量
    PATH: process.env.PATH,
    NODE_ENV: 'development',
    USERPROFILE: process.env.USERPROFILE,
    APPDATA: process.env.APPDATA
  }
});

serverProcess.on('exit', (code) => {
  console.log(`服务器进程退出，代码: ${code}`);
});

serverProcess.on('error', (err) => {
  console.error('启动服务器失败:', err);
});

console.log('后端服务器已启动...');
