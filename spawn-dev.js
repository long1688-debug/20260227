const { spawn } = require('child_process');

console.log('🔍 正在清理占用端口的进程...');

// 终止所有 Node.js 进程
const killNode = spawn('taskkill', ['/F', '/IM', 'node.exe'], {
  stdio: 'ignore'
});

killNode.on('exit', () => {
  console.log('✅ 已终止所有 Node.js 进程');

  // 启动开发服务器
  console.log('\n🚀 正在启动开发服务器...');

  const devServer = spawn('npm', ['run', 'tauri:dev'], {
    cwd: 'f:\\20260227\\tauri-app',
    stdio: 'inherit',
    shell: true
  });

  devServer.on('error', (err) => {
    console.error('❌ 启动开发服务器失败:', err);
  });

  devServer.on('exit', (code) => {
    if (code !== 0) {
      console.error(`❌ 开发服务器退出，代码: ${code}`);
    }
  });
});
