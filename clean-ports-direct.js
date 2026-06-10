const { execSync } = require('child_process');

const PORTS = [5181, 5182, 8080, 801, 1935, 554];

function killProcessOnPort(port) {
  try {
    const output = execSync(`netstat -ano | findstr :${port}`, { encoding: 'utf-8' });
    const lines = output.split('\n').filter(line => line.trim());

    for (const line of lines) {
      const parts = line.trim().split(/\s+/);
      const pid = parts[parts.length - 1];

      if (pid && pid.match(/^\d+$/)) {
        try {
          execSync(`taskkill /PID ${pid} /F`, { stdio: 'ignore' });
          console.log(`✅ 已释放端口 ${port} (PID: ${pid})`);
        } catch (err) {
          console.log(`⚠️ 无法终止进程 ${pid}: ${err.message}`);
        }
      }
    }
  } catch (err) {
    console.log(`ℹ️ 端口 ${port} 未被占用`);
  }
}

function killNodeProcesses() {
  try {
    const output = execSync('tasklist /FI "IMAGENAME eq node.exe" /FO CSV', { encoding: 'utf-8' });
    const lines = output.split('\n').slice(1).filter(line => line.trim());

    for (const line of lines) {
      const parts = line.split(',');
      const pid = parts[1]?.replace(/"/g, '');

      if (pid && pid.match(/^\d+$/)) {
        try {
          execSync(`taskkill /PID ${pid} /F`, { stdio: 'ignore' });
          console.log(`✅ 已终止 Node.js 进程 (PID: ${pid})`);
        } catch (err) {
          console.log(`⚠️ 无法终止进程 ${pid}: ${err.message}`);
        }
      }
    }
  } catch (err) {
    console.log('ℹ️ 没有找到 Node.js 进程');
  }
}

console.log('🔍 正在清理占用端口的进程...\n');

killNodeProcesses();
console.log('');

PORTS.forEach(port => {
  killProcessOnPort(port);
});

console.log('\n✅ 端口清理完成');
