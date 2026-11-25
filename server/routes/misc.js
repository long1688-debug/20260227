const { CONFIG, examSession, getCurrentLiveBroadcast, setCurrentLiveBroadcast, getWsServer, broadcastExamEvent } = require('../lib/state');
const { sendJSON, parseBody, readSubtitles, writeSubtitles, formatSubtitleTime } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  if (pathname === '/api/reports/grade' && req.method === 'POST') {
    const body = await parseBody(req);
    let score;
    let feedback = '';
    if (Array.isArray(body.scores) && body.scores.length > 0 && Array.isArray(body.rubric)) {
      let totalWeight = 0;
      let weighted = 0;
      body.rubric.forEach((item, i) => {
        const w = typeof item.weight === 'number' ? item.weight : 1;
        const sc = typeof body.scores[i] === 'number' ? body.scores[i] : 0;
        totalWeight += w;
        weighted += sc * w;
      });
      score = Math.round(totalWeight > 0 ? weighted / totalWeight : 0);
      feedback = '按评分标准加权计算';
    } else if (Array.isArray(body.sopSteps) && body.sopSteps.length > 0) {
      // 无显式分数：用该学生视觉检测动作覆盖 SOP 步骤计分（真实操作证据）
      const sid = body.studentId || null;
      const history = dataStore.getVisionHistory(sid, 100000);
      const detected = new Set(history.map(r => String(r.action || '').trim()).filter(Boolean));
      const required = body.sopSteps.map(s => String(s.action || s.name || s.label || '').trim()).filter(Boolean);
      const matched = required.filter(a => detected.has(a)).length;
      score = required.length > 0 ? Math.round(100 * matched / required.length) : 0;
      feedback = `SOP 步骤覆盖 ${matched}/${required.length}（基于 ${history.length} 条视觉检测记录）`;
    } else {
      sendJSON(res, { success: false, message: '缺少 scores/rubric 或 sopSteps，无法评分' }, 400);
      return true;
    }
    if (score < 0) score = 0;
    if (score > 100) score = 100;
    if (body.reportId) {
      dataStore.updateReport(body.reportId, { status: 'graded', score, feedback });
    }
    sendJSON(res, { success: true, data: { score, feedback, reportId: body.reportId || null } });
    return true;
  }

  if (pathname === '/api/tasks' && req.method === 'GET') {
    const classId = url.searchParams.get('classId');
    sendJSON(res, { success: true, data: dataStore.getTasks(classId) });
    return true;
  }

  if (pathname === '/api/tasks' && req.method === 'POST') {
    const body = await parseBody(req);
    const task = dataStore.addTask(body);
    sendJSON(res, { success: true, data: task });
    return true;
  }

  if (pathname.match(/^\/api\/tasks\/[^/]+$/) && req.method === 'PUT') {
    const id = pathname.split('/')[3];
    const body = await parseBody(req);
    const task = dataStore.updateTask(id, body);
    if (!task) { sendJSON(res, { success: false, message: '任务不存在' }, 404); }
    else { sendJSON(res, { success: true, data: task }); }
    return true;
  }

  if (pathname.match(/^\/api\/tasks\/[^/]+$/) && req.method === 'DELETE') {
    const id = pathname.split('/')[3];
    const ok = dataStore.deleteTask(id);
    sendJSON(res, { success: ok, message: ok ? '已删除' : '任务不存在' }, ok ? 200 : 404);
    return true;
  }

  if (pathname === '/api/reports' && req.method === 'GET') {
    const studentId = url.searchParams.get('studentId');
    sendJSON(res, { success: true, data: dataStore.getReports(studentId) });
    return true;
  }

  if (pathname === '/api/reports' && req.method === 'POST') {
    const body = await parseBody(req);
    const report = dataStore.addReport(body);
    sendJSON(res, { success: true, data: report });
    return true;
  }

  if (pathname.match(/^\/api\/reports\/[^/]+$/) && req.method === 'PUT') {
    const id = pathname.split('/')[3];
    const body = await parseBody(req);
    const report = dataStore.updateReport(id, body);
    if (!report) { sendJSON(res, { success: false, message: '报告不存在' }, 404); }
    else { sendJSON(res, { success: true, data: report }); }
    return true;
  }

  if (pathname.match(/^\/api\/reports\/[^/]+$/) && req.method === 'DELETE') {
    const id = pathname.split('/')[3];
    const ok = dataStore.deleteReport(id);
    sendJSON(res, { success: ok, message: ok ? '已删除' : '报告不存在' }, ok ? 200 : 404);
    return true;
  }

  if (pathname === '/api/trainings' && req.method === 'GET') {
    const studentId = url.searchParams.get('studentId');
    sendJSON(res, { success: true, data: dataStore.getTrainings(studentId) });
    return true;
  }

  if (pathname === '/api/trainings' && req.method === 'POST') {
    const body = await parseBody(req);
    const training = dataStore.addTraining(body);
    sendJSON(res, { success: true, data: training });
    return true;
  }

  if (pathname.match(/^\/api\/trainings\/[^/]+$/) && req.method === 'PUT') {
    const id = pathname.split('/')[3];
    const body = await parseBody(req);
    const training = dataStore.updateTraining(id, body);
    if (!training) { sendJSON(res, { success: false, message: '实训不存在' }, 404); }
    else { sendJSON(res, { success: true, data: training }); }
    return true;
  }

  if (pathname.match(/^\/api\/trainings\/[^/]+$/) && req.method === 'DELETE') {
    const id = pathname.split('/')[3];
    const ok = dataStore.deleteTraining(id);
    sendJSON(res, { success: ok, message: ok ? '已删除' : '实训不存在' }, ok ? 200 : 404);
    return true;
  }

  if (pathname === '/api/live/broadcast' && req.method === 'POST') {
    const body = await parseBody(req);
    const { action, streamInfo } = body;

    if (action === 'start' && streamInfo) {
      const broadcastMsg = {
        type: 'live_stream_started',
        url: streamInfo.mjpeg_url || streamInfo.flv_url || '',
        liveMode: streamInfo.mode || 'mjpeg',
        streamInfo: streamInfo,
        timestamp: Date.now()
      };

      setCurrentLiveBroadcast(broadcastMsg);

      const wsServer = getWsServer();
      if (wsServer && typeof wsServer.broadcast === 'function') {
        wsServer.broadcast(broadcastMsg);
      } else {
        console.warn('[直播广播] WebSocket 广播实例未就绪，跳过广播');
      }

      console.log(`[直播广播] 已广播直播开始: ${streamInfo.mjpeg_url || streamInfo.flv_url}`);
      sendJSON(res, { success: true, message: '直播广播已发送' });
    } else if (action === 'stop') {
      const broadcastMsg = {
        type: 'live_stream_stopped',
        streamInfo: streamInfo,
        timestamp: Date.now()
      };

      setCurrentLiveBroadcast(null);

      const wsServer = getWsServer();
      if (wsServer && typeof wsServer.broadcast === 'function') {
        wsServer.broadcast(broadcastMsg);
      } else {
        console.warn('[直播广播] WebSocket 广播实例未就绪，跳过停止广播');
      }

      console.log('[直播广播] 已广播直播停止');
      sendJSON(res, { success: true, message: '直播停止广播已发送' });
    } else {
      sendJSON(res, { success: false, message: '无效的广播操作' }, 400);
    }
    return true;
  }

  if (pathname.match(/^\/api\/subtitles\/[^/]+\/export$/) && req.method === 'GET') {
    const recordingId = pathname.split('/')[3];
    const format = (url.searchParams.get('format') || 'srt').toLowerCase();
    const allData = readSubtitles();
    const list = allData[recordingId] || [];
    const sorted = [...list].sort((a, b) => (a.startTime || 0) - (b.startTime || 0));
    const isSRT = format !== 'vtt';
    let output = isSRT ? '' : 'WEBVTT\n\n';
    sorted.forEach((item, idx) => {
      if (isSRT) {
        output += `${idx + 1}\n`;
      }
      output += `${formatSubtitleTime(item.startTime, isSRT)} --> ${formatSubtitleTime(item.endTime, isSRT)}\n`;
      output += `${item.text || ''}\n\n`;
    });
    res.writeHead(200, {
      'Content-Type': isSRT ? 'text/plain; charset=utf-8' : 'text/vtt; charset=utf-8',
      'Content-Disposition': `attachment; filename="${recordingId}.${isSRT ? 'srt' : 'vtt'}"`
    });
    res.end(output);
    return true;
  }

  if (pathname.match(/^\/api\/subtitles\/[^/]+$/) && req.method === 'GET') {
    const recordingId = pathname.split('/')[3];
    const allData = readSubtitles();
    const list = allData[recordingId] || [];
    sendJSON(res, { success: true, data: list });
    return true;
  }

  if (pathname === '/api/subtitles' && req.method === 'POST') {
    const body = await parseBody(req);
    if (body.recordingId && body.items) {
      const allData = readSubtitles();
      const list = allData[body.recordingId] || [];
      list.push({
        id: body.id || Date.now().toString(),
        text: body.text,
        startTime: body.startTime,
        endTime: body.endTime,
        speaker: body.speaker || '未知',
        confidence: body.confidence || 0,
        language: body.language || 'zh',
        timestamp: new Date().toISOString()
      });
      allData[body.recordingId] = list;
      writeSubtitles(allData);
      sendJSON(res, { success: true, message: '字幕保存成功' });
    } else {
      sendJSON(res, { success: false, message: '缺少 recordingId 或 items' }, 400);
    }
    return true;
  }

  return false;
};
