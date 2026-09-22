/**
 * 视频管理系统 - 授权限制中间件
 *
 * 试用：系统从「首次收到使用请求」（状态文件创建时刻）开始计时，累计 TRIAL_MINUTES 分钟后
 * 所有业务接口返回 403，前端配合全屏遮罩阻断操作；状态持久化到 data/license-trial.json，
 * 重启服务不重置（防绕过）。
 *
 * 激活（已接入统一授权服务器）：激活页提交的授权码经授权服务器
 * （默认 http://localhost:8083，可用 VMS_LICENSE_SERVER_URL 覆盖）的 /api/activate-license
 * 完成验签 / 产品匹配（须为 vms 或通用码）/ 绑定本机机器码，成功后写入
 * data/license-state.json；已激活且未过期时业务接口直接放行，不再受试用限制。
 * 本机机器码持久化在 data/vms-machine-id，供管理员在控制台按机器码签发绑定码。
 */
const fs = require('fs');
const path = require('path');
const axios = require('axios');

// 试用时长（分钟），可用环境变量覆盖（便于测试）
const TRIAL_MINUTES = (() => {
  const parsed = parseInt(process.env.VMS_TRIAL_MINUTES || '30', 10);
  return Number.isNaN(parsed) ? 30 : Math.max(0, parsed);
})();

// 试用状态文件路径（可用 VMS_TRIAL_STATE_FILE 覆盖，便于测试隔离/多实例部署）
// 默认放在 server/data/（__dirname 位于 server/src/middleware，需向上两层到 server/）
const STATE_FILE = process.env.VMS_TRIAL_STATE_FILE
  ? path.resolve(process.env.VMS_TRIAL_STATE_FILE)
  : path.join(__dirname, '..', '..', 'data', 'license-trial.json');

// 激活状态与本机机器码跟试用状态同目录（测试用临时目录时自动隔离）
const LICENSE_STATE_FILE = process.env.VMS_LICENSE_STATE_FILE
  ? path.resolve(process.env.VMS_LICENSE_STATE_FILE)
  : path.join(path.dirname(STATE_FILE), 'license-state.json');
const MACHINE_ID_FILE = path.join(path.dirname(STATE_FILE), 'vms-machine-id');

// 统一授权服务器地址（VMS 服务端代为调用，浏览器不直连 8083）
const LICENSE_SERVER_URL = (process.env.VMS_LICENSE_SERVER_URL || 'http://localhost:8083').replace(/\/+$/, '');

function readJsonFile(file, fallback) {
  try {
    if (!fs.existsSync(file)) return fallback;
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (e) {
    return fallback;
  }
}

function writeJsonFile(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(data, null, 2), 'utf8');
}

// 本机机器码：首次生成后持久化（格式与教师端一致，4x4 十六进制，便于控制台签发绑定码）
function getMachineId() {
  try {
    const existing = fs.existsSync(MACHINE_ID_FILE) ? fs.readFileSync(MACHINE_ID_FILE, 'utf8').trim() : '';
    if (existing) return existing;
  } catch (e) { /* 生成失败时继续 */ }
  const hex = '0123456789ABCDEF';
  let raw = '';
  for (let i = 0; i < 16; i++) raw += hex[Math.floor(Math.random() * 16)];
  const id = raw.match(/.{4}/g).join('-');
  try {
    fs.mkdirSync(path.dirname(MACHINE_ID_FILE), { recursive: true });
    fs.writeFileSync(MACHINE_ID_FILE, id, 'utf8');
  } catch (e) { /* 写失败也返回本次生成值，下次启动会重新生成 */ }
  return id;
}

// 读取或创建试用状态（startAt 为首次计时的 epoch 毫秒）
function ensureState() {
  if (!fs.existsSync(STATE_FILE)) {
    fs.mkdirSync(path.dirname(STATE_FILE), { recursive: true });
    fs.writeFileSync(STATE_FILE, JSON.stringify({ startAt: Date.now() }, null, 2), 'utf8');
  }
  try {
    return JSON.parse(fs.readFileSync(STATE_FILE, 'utf8'));
  } catch (e) {
    fs.writeFileSync(STATE_FILE, JSON.stringify({ startAt: Date.now() }, null, 2), 'utf8');
    return JSON.parse(fs.readFileSync(STATE_FILE, 'utf8'));
  }
}

// ==================== 激活状态 ====================

function getLicenseState() {
  return readJsonFile(LICENSE_STATE_FILE, null);
}

// 激活有效性：已激活且未过期（码内带 expiry_date 时以它为准）
function isLicenseValid(state) {
  if (!state || !state.activated) return false;
  if (state.expiry_date && new Date(state.expiry_date) <= new Date()) return false;
  return true;
}

function publicLicense(state) {
  if (!state) return null;
  return {
    license_type: state.license_type || '',
    expiry_date: state.expiry_date || null,
    activated_at: state.activated_at || null,
    school_name: state.school_name || '',
    machine_id: state.machine_id || getMachineId()
  };
}

// 当前有效激活状态，无/过期返回 null
function getLicense() {
  const state = getLicenseState();
  return isLicenseValid(state) ? state : null;
}

// 把授权服务器的错误码翻译成中文提示
function mapActivateError(data) {
  switch (data && data.error) {
    case 'ALREADY_BOUND':
      return '该授权码已绑定到其它设备，无法在本机激活';
    case 'EXPIRED':
      return data.message || '授权码已过期，请续期或重新申请';
    case 'PRODUCT_MISMATCH':
      return data.message || '该授权码仅限教师端使用';
    case 'CODE_SIGNATURE_INVALID':
    case 'CODE_FORMAT_INVALID':
      return '授权码无效或已被篡改';
    case 'KEY_ID_UNKNOWN':
      return '授权码使用的密钥版本未知，请更新系统或联系管理员';
    case 'MACHINE_ID_REQUIRED':
      return '服务器拒绝激活：缺少机器码';
    default:
      return (data && data.message) || '激活失败，请稍后重试';
  }
}

// 激活：调用授权服务器验签/绑定，成功后本地持久化激活状态
async function activateLicense({ code, user_name }) {
  try {
    const resp = await axios.post(`${LICENSE_SERVER_URL}/api/activate-license`, {
      code,
      machine_id: getMachineId(),
      user_name: user_name || '',
      product: 'vms'
    }, { timeout: 10000 });
    const data = resp.data || {};
    if (data.success) {
      const state = {
        activated: true,
        code: data.code,
        license_type: data.license_type || '',
        expiry_date: data.expiry_date || null,
        activated_at: data.activated_at || new Date().toISOString(),
        school_name: user_name || '',
        machine_id: getMachineId(),
        product: (data.payload && data.payload.product) || 'vms'
      };
      writeJsonFile(LICENSE_STATE_FILE, state);
      return { success: true, license: publicLicense(state) };
    }
    // 业务拒绝：授权服务器按约定返回 HTTP 200 + success:false
    return { success: false, code: data.error || 'ACTIVATE_FAILED', message: mapActivateError(data) };
  } catch (e) {
    if (e.response && e.response.data) {
      const data = e.response.data;
      return { success: false, code: data.error || 'ACTIVATE_FAILED', message: mapActivateError(data) };
    }
    return {
      success: false,
      code: 'LICENSE_SERVER_OFFLINE',
      message: `无法连接许可证服务器（${LICENSE_SERVER_URL}），请检查网络后重试`
    };
  }
}

// ==================== 状态与中间件 ====================

// 计算当前授权状态（激活优先，未激活回落到试用倒计时）
function getTrialStatus() {
  const license = getLicense();
  const state = ensureState();
  const startAt = typeof state.startAt === 'number' ? state.startAt : Date.now();
  const durationMs = TRIAL_MINUTES * 60 * 1000;
  const endAt = startAt + durationMs;
  const remainingMs = Math.max(0, endAt - Date.now());
  return {
    limited: !license,
    activated: !!license,
    license: license ? publicLicense(license) : null,
    machine_id: getMachineId(),
    trialMinutes: TRIAL_MINUTES,
    startAt,
    endAt,
    remainingMs: license ? 0 : remainingMs,
    expired: license ? false : remainingMs <= 0
  };
}

// 业务接口拦截中间件：已激活直接放行；未激活到期后一律 403（不区分是否登录）
function licenseLimitMiddleware(req, res, next) {
  if (getLicense()) return next();
  const { expired } = getTrialStatus();
  if (expired) {
    return res.status(403).json({
      success: false,
      code: 'LICENSE_EXPIRED',
      message: '30 分钟使用时间已到，系统已锁定，请激活授权码或联系管理员'
    });
  }
  next();
}

module.exports = {
  getTrialStatus,
  licenseLimitMiddleware,
  activateLicense,
  getMachineId,
  getLicense,
  TRIAL_MINUTES
};
