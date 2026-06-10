const { execSync } = require('child_process');

function killPort(port) {
  try {
    // Find all processes listening on the port
    const output = execSync(`netstat -ano | findstr :${port}`, { encoding: 'utf-8' });
    const lines = output.trim().split('\n');

    const pids = new Set();
    lines.forEach(line => {
      const parts = line.trim().split(/\s+/);
      const pid = parts[parts.length - 1];
      if (pid && !isNaN(pid)) {
        pids.add(pid);
      }
    });

    if (pids.size === 0) {
      console.log(`No processes found listening on port ${port}`);
      return;
    }

    console.log(`Killing processes listening on port ${port}: ${Array.from(pids).join(', ')}`);
    pids.forEach(pid => {
      try {
        execSync(`taskkill /F /PID ${pid} /T`, { stdio: 'ignore' });
        console.log(`Killed PID ${pid}`);
      } catch (err) {
        console.log(`Failed to kill PID ${pid}: ${err.message}`);
      }
    });
  } catch (err) {
    console.log(`Error: ${err.message}`);
  }
}

killPort(5181);
