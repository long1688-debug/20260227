const { execSync, spawn } = require('child_process');
const path = require('path');

console.log('🔍 正在清理占用端口的进程...\n');

try {
  execSync('taskkill /F /IM node.exe', { stdio: 'ignore' });
  console.log('✅ 已终止所有 Node.js 进程');
} catch (err) {
  console.log('ℹ️ 没有 Node.js 进程需要终止');
}

console.log('\n🔍 正在清理指定端口...');
const PORTS = [5181, 5182, 8080, 801, 1935, 554];

PORTS.forEach(port => {
  try {
    const output = execSync(`netstat -ano | findstr :${port}`, { encoding: 'utf-8' });
    const lines = output.split('\n').filter(line => line.trim());

    lines.forEach(line => {
      const parts = line.trim().split(/\s+/);
      const pid = parts[parts.length - 1];

      if (pid && pid.match(/^\d+$/)) {
        try {
          execSync(`taskkill /PID ${pid} /F`, { stdio: 'ignore' });
          console.log(`✅ 已释放端口 ${port} (PID: ${pid})`);
        } catch (err) {
          console.log(`⚠️ 无法终止进程 ${pid}`);
        }
      }
    });
  } catch (err) {
    console.log(`ℹ️ 端口 ${port} 未被占用`);
  }
});

console.log('\n🚀 正在启动开发服务器...');

const tauriAppDir = path.join(__dirname, 'tauri-app');

const child = spawn('npm', ['run', 'tauri:dev'], {
  cwd: tauriAppDir,
  stdio: 'inherit',
  shell: true
});

child.on('error', (err) => {
  console.error('❌ 启动开发服务器失败:', err);
});

child.on('exit', (code) => {
  if (code !== 0) {
    console.error(`❌ 开发服务器退出，代码: ${code}`);
  }
});
