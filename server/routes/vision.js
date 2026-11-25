const { sendJSON, parseBody } = require('../lib/utils');
const { dataStore } = require('../lib/data-store');

module.exports = async function (req, res, pathname, url, extra) {
  if (pathname === '/api/vision/detect' && req.method === 'POST') {
    const body = await parseBody(req);
    const objects = Array.isArray(body.objects) ? body.objects : [];
    const labels = objects.map(o => String(o.class || o.label || o.name || '').toLowerCase());
    const labelSet = new Set(labels.filter(Boolean));
    // 动作映射可由客户端随请求下发（body.actionRules），默认规则作为兜底。
    // 规则格式：[{ action, requires: ['scissors'], minConfidence: 0.5 }]
    const rules = Array.isArray(body.actionRules) && body.actionRules.length > 0
      ? body.actionRules
      : [
        { action: '使用剪刀', requires: ['scissors'], minConfidence: 0.5 },
        { action: '操作电脑', requires: ['person', 'laptop'], minConfidence: 0.5 },
        { action: '使用试剂/容器', requires: ['person', 'bottle|cup'], minConfidence: 0.5 },
        { action: '使用设备', requires: ['cell phone|remote|tv'], minConfidence: 0.5 },
        { action: '使用工具', requires: ['knife|fork'], minConfidence: 0.5 },
      ];
    // 真实置信度：取参与匹配检测框的置信度均值（前端模型实测值），
    // 不再写死 0.85/0.8；未提供置信度时无法给出可信结果。
    const confidenceOf = (label) => {
      const matches = objects.filter(o => {
        const l = String(o.class || o.label || o.name || '').toLowerCase();
        return l === label || (rules.some(r => String(r.action) === label) && l === label);
      });
      const cs = matches.map(o => Number(o.confidence ?? o.score)).filter(n => Number.isFinite(n));
      return cs.length > 0 ? cs.reduce((a, b) => a + b, 0) / cs.length : null;
    };
    let action = null;
    let confidence = null;
    for (const rule of rules) {
      const requires = Array.isArray(rule.requires) ? rule.requires : [];
      if (requires.length === 0) { continue; }
      const ok = requires.every(req => String(req).split('|').some(alt => labelSet.has(alt.trim())));
      if (!ok) { continue; }
      const cs = requires.flatMap(req => String(req).split('|').map(alt => confidenceOf(alt.trim())).filter(n => n !== null));
      const avg = cs.length > 0 ? cs.reduce((a, b) => a + b, 0) / cs.length : null;
      const min = typeof rule.minConfidence === 'number' ? rule.minConfidence : 0.5;
      if (avg === null || avg < min) { continue; }
      action = String(rule.action || '未命名动作');
      confidence = Math.round(avg * 1000) / 1000;
      break;
    }
    const detected = !!action;
    const result = { action, confidence, detected, objectsCount: objects.length, timestamp: body.timestamp || Date.now() };
    dataStore.saveVisionResult({ ...result, studentId: body.studentId || null, sopId: body.sopId || null, objects });
    sendJSON(res, { success: true, data: result });
    return true;
  }

  if (pathname === '/api/exams/evaluate' && req.method === 'POST') {
    const body = await parseBody(req);
    const totalScore = typeof body.totalScore === 'number' ? body.totalScore : 100;
    let score;
    let feedback = '';
    let stepResults = Array.isArray(body.stepResults) ? body.stepResults : null;
    if (stepResults && stepResults.length > 0) {
      let totalWeight = 0;
      let weighted = 0;
      stepResults.forEach(s => {
        const w = typeof s.weight === 'number' ? s.weight : 1;
        const sc = typeof s.score === 'number' ? s.score : 0;
        totalWeight += w;
        weighted += sc * w;
      });
      const ratio = totalWeight > 0 ? weighted / totalWeight : 0;
      score = Math.round(ratio * totalScore);
      feedback = `共 ${stepResults.length} 个步骤，加权完成度 ${(ratio * 100).toFixed(1)}%`;
    } else {
      // 无显式步骤结果：用该学生的视觉检测记录匹配 SOP 步骤动作，按覆盖度评分。
      // 不再用「检测记录条数/20」的固定公式（与真实操作完成情况无关）。
      const sid = body.studentId || null;
      const history = dataStore.getVisionHistory(sid, 100000);
      const requiredActions = Array.isArray(body.sopSteps) && body.sopSteps.length > 0
        ? body.sopSteps.map(s => String(s.action || s.name || s.label || ''))
        : Array.isArray(body.requiredActions) ? body.requiredActions.map(String) : [];
      if (requiredActions.length > 0) {
        const detectedActions = new Set(history.map(r => String(r.action || '').trim()).filter(Boolean));
        const matched = requiredActions.filter(a => detectedActions.has(a)).length;
        const ratio = matched / requiredActions.length;
        score = Math.round(totalScore * ratio);
        stepResults = requiredActions.map(action => ({
          action, completed: detectedActions.has(action),
          score: detectedActions.has(action) ? 1 : 0, weight: 1
        }));
        feedback = `SOP 步骤覆盖 ${matched}/${requiredActions.length}（${(ratio * 100).toFixed(1)}%）`;
      } else {
        // 连 SOP 定义都没有：无法真实评分，明确返回失败而不是编造成绩
        sendJSON(res, { success: false, message: '缺少 stepResults 或 sopSteps，无法评分' }, 400);
        return true;
      }
    }
    if (score < 0) score = 0;
    if (score > totalScore) score = totalScore;
    const evaluation = dataStore.saveEvaluation({
      videoId: body.videoId || null,
      studentName: body.studentName || body.student || null,
      examId: body.examId || null,
      examTitle: body.exam || body.examTitle || null,
      score, totalScore, feedback, stepResults
    });
    dataStore.addExamResult({
      videoId: body.videoId || null,
      studentName: body.studentName || body.student || null,
      examTitle: body.exam || body.examTitle || null,
      examId: body.examId || null,
      score, totalScore, feedback,
      submitTime: new Date().toISOString()
    });
    sendJSON(res, { success: true, data: { score, totalScore, feedback, stepResults: stepResults || [], evaluationId: evaluation.id } });
    return true;
  }

  if (pathname === '/api/feedback' && req.method === 'POST') {
    const body = await parseBody(req);
    const sample = dataStore.saveFeedbackSample(body);
    sendJSON(res, { success: true, id: sample.id });
    return true;
  }

  if (pathname === '/api/feedback' && req.method === 'GET') {
    const { type, mode, limit } = url.searchParams;
    const filter = {};
    if (type) filter.type = type;
    if (mode) filter.mode = mode;
    const samples = dataStore.getFeedbackSamples(filter, parseInt(limit) || 100);
    sendJSON(res, { success: true, data: samples });
    return true;
  }

  if (pathname === '/api/feedback/stats' && req.method === 'GET') {
    sendJSON(res, { success: true, data: dataStore.getFeedbackStats() });
    return true;
  }

  if (pathname === '/api/feedback/export-coco' && req.method === 'POST') {
    const body = await parseBody(req);
    const samples = dataStore.getFeedbackSamples({}, 10000);
    const coco = {
      images: [],
      annotations: [],
      categories: [
        { id: 1, name: 'person' }, { id: 2, name: 'bicycle' }, { id: 3, name: 'car' },
        { id: 4, name: 'motorcycle' }, { id: 6, name: 'bus' }, { id: 8, name: 'truck' },
        { id: 13, name: 'stop sign' }, { id: 15, name: 'bench' },
        { id: 16, name: 'bird' }, { id: 17, name: 'cat' }, { id: 18, name: 'dog' },
        { id: 44, name: 'bottle' }, { id: 47, name: 'cup' }, { id: 48, name: 'fork' },
        { id: 49, name: 'knife' }, { id: 50, name: 'spoon' }, { id: 51, name: 'bowl' },
        { id: 62, name: 'chair' }, { id: 63, name: 'couch' }, { id: 73, name: 'laptop' },
        { id: 76, name: 'keyboard' }, { id: 77, name: 'cell phone' },
        { id: 84, name: 'clock' }, { id: 86, name: 'scissors' },
      ],
    };
    let annId = 1;
    for (const s of samples) {
      if (s.annotationType === 'false_positive') continue;
      const imgId = coco.images.length + 1;
      coco.images.push({
        id: imgId, file_name: `${s.id}.jpg`,
        width: s.imageWidth, height: s.imageHeight,
      });
      for (const det of (s.correctedDetections || [])) {
        const bbox = det.bbox;
        const xywh = Array.isArray(bbox)
          ? { x: bbox[0], y: bbox[1], w: bbox[2] - bbox[0], h: bbox[3] - bbox[1] }
          : { x: bbox.x, y: bbox.y, w: bbox.width, h: bbox.height };
        coco.annotations.push({
          id: annId++, image_id: imgId,
          category_id: coco.categories.find(c => c.name === (det.label || det.class))?.id || 90,
          bbox: [xywh.x, xywh.y, xywh.w, xywh.h],
          area: xywh.w * xywh.h, iscrowd: 0,
        });
      }
    }
    sendJSON(res, { success: true, data: { imageCount: coco.images.length, annotationCount: coco.annotations.length, coco } });
    return true;
  }

  return false;
};
