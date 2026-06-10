const { spawn } = require('child_process');
const path = require('path');

// Start Vite dev server directly
const viteProc = spawn('npm', ['run', 'dev'], {
  cwd: path.join(__dirname, 'tauri-app'),
  stdio: 'inherit',
  shell: true
});

viteProc.on('exit', (code) => {
  console.log(`Vite dev server exited with code ${code}`);
});

viteProc.on('error', (err) => {
  console.error(`Failed to start Vite dev server: ${err.message}`);
});
