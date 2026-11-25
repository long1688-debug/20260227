const crypto = require('crypto');
const path = require('path');
const { sendJSON, parseBody } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  if (pathname === '/api/training/start' && req.method === 'POST') {
    const body = await parseBody(req);
    const trainingId = crypto.randomBytes(16).toString('hex');
    const { modelType = 'yolo', feedbackDir, baseModel, output, epochs = 50, lr = 0.001 } = body;

    const script = modelType === 'pose' ? 'train_pose.py' : 'train_yolo.py';
    const scriptPath = path.join(__dirname, '..', '..', 'training', script);
    const args = [
      scriptPath,
      '--feedback-dir', feedbackDir || 'feedback',
      '--base-model', baseModel || '',
      '--output', output || `model_v${Date.now()}.onnx`,
      '--epochs', String(epochs),
      '--lr', String(lr),
    ];

    const { spawn } = require('child_process');
    const proc = spawn('python', args, { cwd: path.join(__dirname, '..', '..') });
    const training = { id: trainingId, status: 'running', progress: 0, pid: proc.pid, output: [], startedAt: new Date().toISOString() };
    dataStore.trainingJobs = dataStore.trainingJobs || new Map();
    dataStore.trainingJobs.set(trainingId, training);

    proc.stdout.on('data', (d) => {
      const lines = d.toString().split('\n').filter(l => l.trim());
      for (const line of lines) {
        try { const msg = JSON.parse(line); training.output.push(msg); if (msg.status === 'done') { training.status = 'done'; training.result = msg; } } catch (_) { training.output.push({ raw: line }); }
      }
    });
    proc.stderr.on('data', (d) => { training.output.push({ error: d.toString() }); });
    proc.on('close', (code) => { if (training.status !== 'done') { training.status = code === 0 ? 'done' : 'failed'; } training.finishedAt = new Date().toISOString(); });

    sendJSON(res, { success: true, trainingId });
    return true;
  }

  if (pathname.startsWith('/api/training/') && req.method === 'GET') {
    const trainingId = pathname.split('/').pop();
    dataStore.trainingJobs = dataStore.trainingJobs || new Map();
    const job = dataStore.trainingJobs.get(trainingId);
    if (!job) { sendJSON(res, { success: false, message: '训练任务不存在' }); return true; }
    sendJSON(res, { success: true, data: { id: job.id, status: job.status, progress: job.progress, output: job.output.slice(-20), result: job.result, startedAt: job.startedAt, finishedAt: job.finishedAt } });
    return true;
  }

  if (pathname.startsWith('/api/training/') && req.method === 'POST') {
    const trainingId = pathname.split('/').pop();
    const body = await parseBody(req);
    dataStore.trainingJobs = dataStore.trainingJobs || new Map();
    const job = dataStore.trainingJobs.get(trainingId);
    if (!job) { sendJSON(res, { success: false, message: '训练任务不存在' }); return true; }
    if (body.status) job.status = body.status;
    if (body.progress !== undefined) job.progress = body.progress;
    sendJSON(res, { success: true, data: { id: job.id, status: job.status, progress: job.progress } });
    return true;
  }

  if (pathname === '/api/training' && req.method === 'GET') {
    dataStore.trainingJobs = dataStore.trainingJobs || new Map();
    const jobs = Array.from(dataStore.trainingJobs.values()).map(j => ({ id: j.id, status: j.status, startedAt: j.startedAt, finishedAt: j.finishedAt }));
    sendJSON(res, { success: true, data: jobs });
    return true;
  }

  if (pathname === '/api/online-learning/start-service' && req.method === 'POST') {
    const body = await parseBody(req);
    const { baseModel = 'yolov8n.pt', port = 8765 } = body;
    const scriptPath = path.join(__dirname, '..', '..', 'training', 'online_learning_server.py');
    const args = [scriptPath, '--port', String(port), '--base-model', baseModel];
    const { spawn } = require('child_process');
    const proc = spawn('python', args, { cwd: path.join(__dirname, '..', '..') });
    dataStore.onlineLearningProc = proc;
    dataStore.onlineLearningPort = port;
    proc.stdout.on('data', (d) => { console.log(`[OnlineLearning] ${d.toString().trim()}`); });
    proc.stderr.on('data', (d) => { console.error(`[OnlineLearning] ${d.toString().trim()}`); });
    proc.on('close', (code) => { console.log(`[OnlineLearning] 服务退出 code=${code}`); dataStore.onlineLearningProc = null; });
    sendJSON(res, { success: true, port, pid: proc.pid });
    return true;
  }

  if (pathname === '/api/online-learning/stop-service' && req.method === 'POST') {
    if (dataStore.onlineLearningProc) {
      dataStore.onlineLearningProc.kill('SIGTERM');
      dataStore.onlineLearningProc = null;
      sendJSON(res, { success: true, message: '服务已停止' });
    } else {
      sendJSON(res, { success: false, message: '服务未运行' });
    }
    return true;
  }

  if (pathname === '/api/online-learning/service-status' && req.method === 'GET') {
    const port = dataStore.onlineLearningPort || 8765;
    try {
      const resp = await fetch(`http://127.0.0.1:${port}/online-learning/health`, { signal: AbortSignal.timeout(2000) });
      sendJSON(res, { success: true, running: resp.ok, port });
    } catch (_) {
      sendJSON(res, { success: true, running: false, port });
    }
    return true;
  }

  if (pathname.startsWith('/api/online-learning/proxy/') && (req.method === 'GET' || req.method === 'POST')) {
    const port = dataStore.onlineLearningPort || 8765;
    const olPath = pathname.replace('/api/online-learning/proxy', '');
    try {
      const opts = { method: req.method, signal: AbortSignal.timeout(10000) };
      if (req.method === 'POST') {
        opts.headers = { 'Content-Type': 'application/json' };
        opts.body = JSON.stringify(await parseBody(req));
      }
      const resp = await fetch(`http://127.0.0.1:${port}${olPath}`, opts);
      const data = await resp.json();
      sendJSON(res, data);
    } catch (e) {
      sendJSON(res, { success: false, message: '在线学习服务不可用: ' + e.message });
    }
    return true;
  }

  return false;
};
