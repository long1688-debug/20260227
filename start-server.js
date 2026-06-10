const { execFileSync } = require('child_process');
const path = require('path');

try {
  console.log('正在启动后端服务器...');

  // 直接执行node命令，不使用shell
  const serverPath = path.join(__dirname, 'server', 'server.js');

  // 使用spawn而不是exec，避免shell解析问题
  const { spawn } = require('child_process');
  const child = spawn('node', [serverPath], {
    stdio: 'inherit',
    shell: false
  });

  child.on('error', (err) => {
    console.error('启动失败:', err);
  });

  child.on('exit', (code) => {
    console.log(`服务器退出，代码: ${code}`);
  });

} catch (err) {
  console.error('启动失败:', err);
}
