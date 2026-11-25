const crypto = require('crypto');
const path = require('path');
const fs = require('fs');
const { CONFIG, examSession, examPublicSnapshot, broadcastExamEvent } = require('../lib/state');
const { sendJSON, parseBody, parseBinaryBody } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  if (pathname === '/api/exams' && req.method === 'GET') {
    const exams = examSession.running ? [{
      id: 'current',
      title: examSession.title || '当前考试',
      subject: examSession.subject || '',
      durationMinutes: examSession.durationMinutes || 0,
      totalScore: 100,
      running: true,
      enrolledCount: examSession.enrolledStudents.length
    }] : [];
    sendJSON(res, { success: true, data: exams });
    return true;
  }

  if (pathname === '/api/exam-results' && req.method === 'GET') {
    sendJSON(res, { success: true, data: dataStore.getExamResults() });
    return true;
  }

  if (pathname === '/api/exam-videos' && req.method === 'GET') {
    const videosDir = path.join(__dirname, '..', 'exam-videos');
    const videos = [];
    try {
      if (fs.existsSync(videosDir)) {
        for (const studentNo of fs.readdirSync(videosDir)) {
          const studentDir = path.join(videosDir, studentNo);
          if (!fs.statSync(studentDir).isDirectory()) continue;
          for (const f of fs.readdirSync(studentDir)) {
            if (f.startsWith('.')) continue;
            const fp = path.join(studentDir, f);
            const stat = fs.statSync(fp);
            if (stat.isFile()) {
              videos.push({ studentNo, filename: f, size: stat.size, uploadedAt: stat.mtime.toISOString() });
            }
          }
        }
      }
    } catch (e) {
      console.error('[exam-videos] 扫描失败:', e.message);
    }
    sendJSON(res, { success: true, data: videos });
    return true;
  }

  if (pathname === '/api/exam/session' && req.method === 'GET') {
    sendJSON(res, { success: true, data: examPublicSnapshot() });
    return true;
  }

  if (pathname === '/api/exam/manage' && req.method === 'GET') {
    const enrolled = examSession.enrolledStudents.map((s) => ({ ...s }));
    sendJSON(res, {
      success: true,
      data: {
        ...examPublicSnapshot(),
        enrolledStudents: enrolled
      }
    });
    return true;
  }

  if (pathname === '/api/exam/settings' && req.method === 'POST') {
    const body = await parseBody(req);
    if (typeof body.loginAllowed === 'boolean') {
      examSession.loginAllowed = body.loginAllowed;
    }
    if (typeof body.title === 'string') examSession.title = body.title;
    if (typeof body.subject === 'string') examSession.subject = body.subject;
    if (typeof body.durationMinutes === 'number') examSession.durationMinutes = body.durationMinutes;
    if (typeof body.maxParticipants === 'number') examSession.maxParticipants = Math.max(0, Math.floor(body.maxParticipants));
    broadcastExamEvent('exam_settings_updated', { session: examPublicSnapshot() });
    sendJSON(res, { success: true, data: examPublicSnapshot() });
    return true;
  }

  if (pathname === '/api/exam/enroll' && req.method === 'POST') {
    const body = await parseBody(req);
    if (!Array.isArray(body.students) || body.students.length === 0) {
      sendJSON(res, { success: false, message: '学生名单不能为空' }, 400);
    } else {
      let added = 0;
      for (const s of body.students) {
        const studentNo = String(s.studentNo || '').trim();
        const idCard = String(s.idCard || '').trim();
        const name = String(s.name || '').trim();
        if (!studentNo || !name) continue;
        const idx = examSession.enrolledStudents.findIndex((e) => e.studentNo === studentNo);
        const item = { studentNo, idCard, name, gender: String(s.gender || '').trim(), className: String(s.className || '').trim() };
        if (idx >= 0) {
          examSession.enrolledStudents[idx] = item;
        } else {
          examSession.enrolledStudents.push(item);
          added++;
        }
      }
      broadcastExamEvent('exam_students_updated', { session: examPublicSnapshot() });
      sendJSON(res, { success: true, message: `导入成功，新增 ${added} 人，共 ${examSession.enrolledStudents.length} 人`, data: examPublicSnapshot() });
    }
    return true;
  }

  if (pathname === '/api/exam/clear' && req.method === 'POST') {
    examSession.enrolledStudents = [];
    examSession.loggedIn.clear();
    broadcastExamEvent('exam_students_updated', { session: examPublicSnapshot() });
    sendJSON(res, { success: true, message: '学生名单已清空', data: examPublicSnapshot() });
    return true;
  }

  if (pathname === '/api/exam/start' && req.method === 'POST') {
    const body = await parseBody(req);
    if (!body.sop) {
      sendJSON(res, { success: false, message: '请先选择要下发的 SOP' }, 400);
    } else {
      examSession.sop = body.sop;
      if (typeof body.title === 'string') examSession.title = body.title;
      if (typeof body.subject === 'string') examSession.subject = body.subject;
      if (typeof body.durationMinutes === 'number') examSession.durationMinutes = body.durationMinutes;
      if (typeof body.maxParticipants === 'number') examSession.maxParticipants = Math.max(0, Math.floor(body.maxParticipants));
      examSession.loginAllowed = true;
      examSession.running = true;
      examSession.loggedIn.clear();
      broadcastExamEvent('exam_started', { session: examPublicSnapshot() });
      sendJSON(res, { success: true, message: '考试已开始，学生端允许登录', data: examPublicSnapshot() });
    }
    return true;
  }

  if (pathname === '/api/exam/stop' && req.method === 'POST') {
    examSession.running = false;
    examSession.loginAllowed = false;
    examSession.sop = null;
    broadcastExamEvent('exam_stopped', { session: examPublicSnapshot() });
    sendJSON(res, { success: true, message: '考试已结束', data: examPublicSnapshot() });
    return true;
  }

  if (pathname === '/api/exam/login' && req.method === 'POST') {
    const body = await parseBody(req);
    const studentNo = String(body.studentNo || '').trim();
    const idCard = String(body.idCard || '').trim();
    if (!examSession.running || !examSession.loginAllowed) {
      sendJSON(res, { success: false, code: 'LOGIN_NOT_ALLOWED', message: '考试未开始或教师端未放开登录权限' }, 403);
    } else if (!studentNo || !idCard) {
      sendJSON(res, { success: false, code: 'INVALID_INPUT', message: '请输入学号和身份证号' }, 400);
    } else {
      const student = examSession.enrolledStudents.find((s) => s.studentNo === studentNo);
      if (!student) {
        sendJSON(res, { success: false, code: 'STUDENT_NOT_FOUND', message: '该学号不在本次考试名单中，请联系教师' }, 404);
      } else if (student.idCard && student.idCard.toLowerCase() !== idCard.toLowerCase()) {
        sendJSON(res, { success: false, code: 'ID_CARD_MISMATCH', message: '身份证号不匹配' }, 401);
      } else if (examSession.maxParticipants > 0 && examSession.loggedIn.size >= examSession.maxParticipants && !examSession.loggedIn.has(studentNo)) {
        sendJSON(res, { success: false, code: 'LIMIT_REACHED', message: `参与人数已达上限（${examSession.maxParticipants} 人）` }, 403);
      } else {
        if (!examSession.loggedIn.has(studentNo)) {
          examSession.loggedIn.set(studentNo, {
            studentNo: student.studentNo,
            name: student.name,
            gender: student.gender,
            className: student.className,
            loggedInAt: new Date().toISOString(),
            submitted: false,
            score: null,
            report: null
          });
        }
        broadcastExamEvent('student_logged_in', {
          student: { studentNo: student.studentNo, name: student.name, gender: student.gender, className: student.className }
        });
        sendJSON(res, {
          success: true,
          message: '登录成功',
          data: {
            student: { studentNo: student.studentNo, name: student.name, gender: student.gender, className: student.className },
            exam: examPublicSnapshot()
          }
        });
      }
    }
    return true;
  }

  if (pathname === '/api/exam/submit' && req.method === 'POST') {
    const body = await parseBody(req);
    const studentNo = String(body.studentNo || '').trim();
    const record = examSession.loggedIn.get(studentNo);
    if (!record) {
      sendJSON(res, { success: false, message: '未找到该学生的考试记录' }, 404);
    } else {
      record.submitted = true;
      record.score = typeof body.score === 'number' ? body.score : null;
      record.report = body.report || null;
      record.submittedAt = new Date().toISOString();
      broadcastExamEvent('exam_submitted', {
        student: { studentNo: record.studentNo, name: record.name, className: record.className },
        score: record.score
      });
      sendJSON(res, { success: true, message: '成绩已提交' });
    }
    return true;
  }

  if (pathname === '/api/exam/participants' && req.method === 'GET') {
    const participants = Array.from(examSession.loggedIn.values()).map((p) => ({
      studentNo: p.studentNo,
      name: p.name,
      gender: p.gender,
      className: p.className,
      loggedInAt: p.loggedInAt,
      submitted: p.submitted,
      score: p.score
    }));
    sendJSON(res, {
      success: true,
      data: {
        loggedInCount: examSession.loggedIn.size,
        submittedCount: participants.filter((p) => p.submitted).length,
        maxParticipants: examSession.maxParticipants,
        participants
      }
    });
    return true;
  }

  if (pathname === '/api/exam/upload-chunk' && req.method === 'POST') {
    const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
    const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();
    const filename = String(urlObj.searchParams.get('filename') || '').trim();
    const chunkIndex = parseInt(urlObj.searchParams.get('chunkIndex') || '0', 10);
    const totalChunks = parseInt(urlObj.searchParams.get('totalChunks') || '0', 10);
    const chunkHash = String(urlObj.searchParams.get('chunkHash') || '').trim();

    if (!studentNo || !filename) {
      sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
    } else {
      try {
        const chunkBuf = await parseBinaryBody(req);
        if (chunkBuf.length === 0) {
          sendJSON(res, { success: false, message: '分片数据为空' }, 400);
        } else {
          if (chunkHash) {
            const actualHash = crypto.createHash('sha256').update(chunkBuf).digest('hex');
            if (actualHash !== chunkHash) {
              sendJSON(res, { success: false, message: `分片校验失败: ${chunkIndex}`, expected: chunkHash, actual: actualHash }, 400);
              return true;
            }
          }

          const chunksDir = path.join(__dirname, '..', 'exam-videos', studentNo, '.chunks', filename);
          fs.mkdirSync(chunksDir, { recursive: true });
          const chunkPath = path.join(chunksDir, String(chunkIndex));
          fs.writeFileSync(chunkPath, chunkBuf);

          const metaPath = path.join(chunksDir, '.meta.json');
          if (!fs.existsSync(metaPath)) {
            fs.writeFileSync(metaPath, JSON.stringify({ totalChunks, received: {}, createdAt: Date.now() }));
          }
          const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
          meta.totalChunks = totalChunks || meta.totalChunks;
          meta.received[chunkIndex] = { size: chunkBuf.length, hash: chunkHash || actualHash || '' };
          fs.writeFileSync(metaPath, JSON.stringify(meta));

          sendJSON(res, { success: true, data: { chunkIndex, receivedBytes: chunkBuf.length, totalReceived: Object.keys(meta.received).length } });
        }
      } catch (e) {
        sendJSON(res, { success: false, message: '分片上传失败: ' + e.message }, 500);
      }
    }
    return true;
  }

  if (pathname === '/api/exam/upload-status' && req.method === 'GET') {
    const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
    const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();
    const filename = String(urlObj.searchParams.get('filename') || '').trim();

    if (!studentNo || !filename) {
      sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
    } else {
      const chunksDir = path.join(__dirname, '..', 'exam-videos', studentNo, '.chunks', filename);
      const metaPath = path.join(chunksDir, '.meta.json');
      if (fs.existsSync(metaPath)) {
        const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
        sendJSON(res, { success: true, data: { receivedChunks: Object.keys(meta.received).map(Number).sort((a, b) => a - b), totalChunks: meta.totalChunks || 0 } });
      } else {
        sendJSON(res, { success: true, data: { receivedChunks: [], totalChunks: 0 } });
      }
    }
    return true;
  }

  if (pathname === '/api/exam/upload-complete' && req.method === 'POST') {
    const body = await parseBody(req);
    const studentNo = String(body.studentNo || '').trim();
    const filename = String(body.filename || '').trim();
    const totalChunks = parseInt(body.totalChunks || '0', 10);
    const fileHash = String(body.fileHash || '').trim();
    const durationSec = parseFloat(body.durationSec || '0');

    if (!studentNo || !filename) {
      sendJSON(res, { success: false, message: '缺少 studentNo 或 filename' }, 400);
    } else {
      try {
        const chunksDir = path.join(__dirname, '..', 'exam-videos', studentNo, '.chunks', filename);
        const metaPath = path.join(chunksDir, '.meta.json');
        if (!fs.existsSync(metaPath)) {
          sendJSON(res, { success: false, message: '未找到上传记录' }, 404);
        } else {
          const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
          const receivedIndices = Object.keys(meta.received).map(Number);
          const expectedCount = totalChunks || meta.totalChunks || 0;

          if (expectedCount > 0 && receivedIndices.length < expectedCount) {
            const missing = [];
            for (let i = 0; i < expectedCount; i++) {
              if (!meta.received[i]) { missing.push(i); }
            }
            sendJSON(res, { success: false, message: `分片不完整，缺少 ${missing.length} 个分片`, data: { missingChunks: missing } }, 400);
          } else {
            const finalDir = path.join(__dirname, '..', 'exam-videos', studentNo);
            fs.mkdirSync(finalDir, { recursive: true });
            const finalPath = path.join(finalDir, filename);
            const writeStream = fs.createWriteStream(finalPath);
            for (let i = 0; i < receivedIndices.length; i++) {
              const chunkPath = path.join(chunksDir, String(receivedIndices[i]));
              if (fs.existsSync(chunkPath)) {
                const chunkData = fs.readFileSync(chunkPath);
                writeStream.write(chunkData);
              }
            }
            writeStream.end();
            await new Promise((resolve) => writeStream.on('finish', resolve));

            const actualHash = crypto.createHash('sha256').update(fs.readFileSync(finalPath)).digest('hex');
            const hashMatches = !fileHash || actualHash === fileHash;
            const fileSize = fs.statSync(finalPath).size;

            fs.rmSync(chunksDir, { recursive: true, force: true });

            const record = examSession.loggedIn.get(studentNo);
            if (record) {
              if (!record.videos) { record.videos = []; }
              record.videos.push({ filename, size: fileSize, durationSec, uploadedAt: new Date().toISOString(), hash: actualHash });
            }

            console.log(`[视频上传] ${studentNo}/${filename} 完成: ${fileSize} 字节, SHA-256=${actualHash.slice(0, 16)}...`);
            sendJSON(res, { success: true, data: { filename, fileSize, hash: actualHash, hashMatches } });
          }
        }
      } catch (e) {
        sendJSON(res, { success: false, message: '合并分片失败: ' + e.message }, 500);
      }
    }
    return true;
  }

  if (pathname === '/api/exam/videos' && req.method === 'GET') {
    const urlObj = new URL(req.url, `http://${req.headers.host || '127.0.0.1'}`);
    const studentNo = String(urlObj.searchParams.get('studentNo') || '').trim();

    if (!studentNo) {
      sendJSON(res, { success: false, message: '缺少 studentNo' }, 400);
    } else {
      const videoDir = path.join(__dirname, '..', 'exam-videos', studentNo);
      if (fs.existsSync(videoDir)) {
        const videos = fs.readdirSync(videoDir)
          .filter((f) => !f.startsWith('.') && fs.statSync(path.join(videoDir, f)).isFile())
          .map((f) => {
            const stat = fs.statSync(path.join(videoDir, f));
            return { filename: f, size: stat.size, uploadedAt: stat.mtime.toISOString() };
          });
        sendJSON(res, { success: true, data: videos });
      } else {
        sendJSON(res, { success: true, data: [] });
      }
    }
    return true;
  }

  return false;
};
