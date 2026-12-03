/**
 * 考试会话服务 - 封装教师端/学生端共享的考试会话 API
 *
 * 后端：server/server.js（HTTP 8080），状态变更后通过 WebSocket 广播
 * 事件类型（服务端主动推送，客户端监听即可）：
 *   exam_settings_updated / exam_students_updated / exam_started
 *   exam_stopped / student_logged_in / exam_submitted
 */
import { getServiceUrl } from '../utils/networkConfig';

let BASE_URL = null;

async function ensureBaseUrl() {
  if (!BASE_URL) {
    try {
      BASE_URL = await getServiceUrl('server');
    } catch (e) {
      console.warn('[examSessionService] 获取服务器地址失败，使用默认:', e?.message);
      BASE_URL = `http://${window.location.hostname || '127.0.0.1'}:8080`;
    }
  }
  return BASE_URL;
}

/**
 * 请求封装：解析服务端 { success, data, message, code }，错误时抛出含 code 的 Error
 */
async function request(method, path, body) {
  const base = await ensureBaseUrl();
  const response = await fetch(`${base}${path}`, {
    method,
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  let json = null;
  try {
    json = await response.json();
  } catch (e) {
    json = null;
  }
  if (!response.ok || !json || json.success === false) {
    const err = new Error(json?.message || `请求失败（HTTP ${response.status}）`);
    err.code = json?.code || `HTTP_${response.status}`;
    err.status = response.status;
    err.data = json?.data || null;
    throw err;
  }
  return json.data;
}

/**
 * 批量导入学生名单解析：支持
 *  1) 粘贴文本（每行：学号,身份证号,姓名,性别,班级，逗号/制表符/空格分隔）
 *  2) CSV 文件内容（第一行为表头）
 *  3) 直接传入对象数组 [{ studentNo, idCard, name, gender, className }]
 * @returns {Array<{studentNo,idCard,name,gender,className}>}
 */
export function parseStudentText(text) {
  const rows = String(text || '')
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  const students = [];
  for (const row of rows) {
    // 去掉可能的首行表头
    const lower = row.toLowerCase();
    if (/^(学号|studentno|student_no|序号)/.test(lower) && /(身份证|姓名|性别|班级)/.test(lower)) {
      continue;
    }
    const parts = row.split(/[\t,，;；\s]+/).map((p) => p.trim()).filter(Boolean);
    if (parts.length < 2) {continue;}
    const [studentNo, idCard, name, gender, className] = parts;
    if (!studentNo || !name) {continue;}
    students.push({
      studentNo,
      idCard: idCard || '',
      name,
      gender: gender || '',
      className: className || '',
    });
  }
  return students;
}

export default {
  // ===== 公共查询 =====
  /** 获取考试会话公共快照（学生端/教师端启动时同步状态） */
  async getSession() {
    return request('GET', '/api/exam/session');
  },
  /** 教师端管理快照（含完整导入名单） */
  async getManage() {
    return request('GET', '/api/exam/manage');
  },
  /** 参与/已提交统计 */
  async getParticipants() {
    return request('GET', '/api/exam/participants');
  },

  // ===== 教师端操作 =====
  /** 保存考试设置（登录开关、考试信息、人数上限；不触发开考） */
  async saveSettings(settings) {
    return request('POST', '/api/exam/settings', settings);
  },
  /** 一键导入学生名单 */
  async enroll(students) {
    return request('POST', '/api/exam/enroll', { students });
  },
  /** 清空学生名单与参与记录 */
  async clear() {
    return request('POST', '/api/exam/clear', {});
  },
  /** 开考：下发 SOP 与考试信息，放开登录权限 */
  async startExam(sop, info = {}) {
    return request('POST', '/api/exam/start', { sop, ...info });
  },
  /** 收卷：关闭登录权限、结束考试 */
  async stopExam() {
    return request('POST', '/api/exam/stop', {});
  },

  // ===== 学生端操作 =====
  /** 学生登录（学号 + 身份证号） */
  async login(studentNo, idCard) {
    return request('POST', '/api/exam/login', { studentNo, idCard });
  },
  /** 提交考试成绩 */
  async submit(studentNo, score, report = null) {
    return request('POST', '/api/exam/submit', { studentNo, score, report });
  },

  // ===== 视频评判 =====
  /** 提交视频评判结果 */
  async evaluateVideo(payload) {
    return request('POST', '/api/exam/evaluate', payload);
  },
  /** 查询视频评判结果（可按学号/文件名过滤） */
  async listEvaluations(params = {}) {
    const parts = [];
    if (params.studentNo) { parts.push(`studentNo=${encodeURIComponent(params.studentNo)}`); }
    if (params.filename) { parts.push(`filename=${encodeURIComponent(params.filename)}`); }
    const q = parts.join('&');
    return request('GET', `/api/exam/evaluations${q ? `?${q}` : ''}`);
  },
};

// 导出事件常量，供 WebSocket 消息分支使用
export const EXAM_EVENTS = {
  SETTINGS_UPDATED: 'exam_settings_updated',
  STUDENTS_UPDATED: 'exam_students_updated',
  STARTED: 'exam_started',
  STOPPED: 'exam_stopped',
  STUDENT_LOGGED_IN: 'student_logged_in',
  SUBMITTED: 'exam_submitted',
  EVALUATED: 'exam_evaluated',
};