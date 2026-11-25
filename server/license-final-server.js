const http = require('http');
const fs = require('fs');
const path = require('path');
const url = require('url');
const bcrypt = require('bcryptjs');
const crypto = require('crypto');

// pkg 编译后 __dirname 是虚拟 snapshot 路径（只读），需用 process.execPath 定位真实可写目录
const APP_ROOT = process.pkg ? path.dirname(process.execPath) : __dirname;

// 配置（从 config/network.ini 统一加载，环境变量优先）
const netConfigLoader = require('./utils/config-loader');
const NET_CONFIG = netConfigLoader.loadConfig();

const CONFIG = {
    httpPort: parseInt(process.env.LICENSE_PORT || NET_CONFIG.license.port || '8083', 10),
    publicHost: NET_CONFIG.license.public_host || NET_CONFIG.host_ip,
    licenseDataDir: path.join(APP_ROOT, 'license_data')
};

// 获取本机局域网 IPv4 地址
function getLocalIP() {
    const os = require('os');
    const interfaces = os.networkInterfaces();
    for (const name of Object.keys(interfaces)) {
        for (const iface of interfaces[name]) {
            if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
                return iface.address;
            }
        }
    }
    return '127.0.0.1';
}

// 产品分类：teacher=教师端 / vms=视频管理系统
// 签发时可写入签名 payload 做产品隔离；留空即通用码（存量码行为）
const PRODUCTS = ['teacher', 'vms'];

// 数据文件
const licenseFiles = {
    admins: path.join(CONFIG.licenseDataDir, 'admins.json'),
    codes: path.join(CONFIG.licenseDataDir, 'codes.json'),
    activations: path.join(CONFIG.licenseDataDir, 'activations.json'),
    // 未绑定码的消耗记录：code -> 绑定到的机器，防止同一张未绑定码被多台机器重复绑定
    bindings: path.join(CONFIG.licenseDataDir, 'bindings.json'),
    // SN 短码签发记录：在线激活用 16 位 SN 查表，与 codes.json（批量注册码）分离避免结构冲突
    signedCodes: path.join(CONFIG.licenseDataDir, 'signed-codes.json')
};

function loadPrivateKey(keyId) {
    const pemPath = path.join(CONFIG.licenseDataDir, 'keys', `license_private_key_${keyId}.pem`);
    if (!fs.existsSync(pemPath)) {
        throw new Error('LICENSE_PRIVATE_KEY_MISSING');
    }
    const pem = fs.readFileSync(pemPath, 'utf8');
    const b64 = pem.replace(/-----BEGIN PRIVATE KEY-----/, '').replace(/-----END PRIVATE KEY-----/, '').replace(/\s/g, '');
    const der = Buffer.from(b64, 'base64');
    if (der.length < 48) {
        throw new Error('LICENSE_PRIVATE_KEY_INVALID');
    }
    const seed = der.slice(der.length - 32);
    const nacl = require('tweetnacl');
    const keyPair = nacl.sign.keyPair.fromSeed(seed);
    return keyPair.secretKey;
}

function signPayload(payload, secretKey) {
    const nacl = require('tweetnacl');
    const payloadJson = JSON.stringify(payload);
    const payloadBytes = Buffer.from(payloadJson, 'utf8');
    const signature = nacl.sign.detached(payloadBytes, secretKey);
    return Buffer.from(signature).toString('base64');
}

function assembleSignedCode(header, payload, signatureBase64) {
    const payloadBase64 = Buffer.from(JSON.stringify(payload), 'utf8').toString('base64');
    return `${header}-${payloadBase64}-${signatureBase64}`;
}

function logIssueAudit(payload, keyId, code, extra = {}) {
    try {
        const activations = readData(licenseFiles.activations);
        const clean = obj => Object.fromEntries(Object.entries(obj).filter(([, v]) => v !== undefined && v !== null && v !== ''));
        activations.push({
            id: Date.now(),
            timestamp: new Date().toISOString(),
            operator: 'admin',
            action: 'issue',
            result: 'success',
            license_type: payload.license_type,
            expiry_date: payload.expiry_date,
            max_devices: payload.max_devices,
            target_machine_id: payload.machine_id,
            key_id: keyId,
            // 完整授权码：控制台可据此回溯/重新分发（激活审计 logActivation 也存明文，口径一致）
            code,
            code_prefix: code.substring(0, 12),
            ...clean(extra)
        });
        saveData(licenseFiles.activations, activations);
    } catch (e) {
        console.error('审计日志写入失败:', e.message);
    }
}

async function handleIssueSigned(req, res, body) {
    try {
        const {
            license_type, expiry_date, max_devices, machine_id, key_id,
            school_name, remark, receiver_cap, master_cap, count, product
        } = body;
        const kid = key_id || 'v1';

        if (!['permanent', 'temporary', 'trial'].includes(license_type)) {
            return sendJSON(res, { success: false, error: 'INVALID_LICENSE_TYPE' }, 400);
        }
        // 适用产品：写入签名 payload，客户端激活时比对产品；
        // 留空即通用码，任何产品均可使用（与不带 product 的存量码一致）
        const signedProduct = product === undefined || product === null ? '' : String(product).trim();
        if (signedProduct && !PRODUCTS.includes(signedProduct)) {
            return sendJSON(res, { success: false, error: 'INVALID_PRODUCT', message: `产品分类不合法，可选值：${PRODUCTS.join(' / ')}` }, 400);
        }
        // machine_id 可留空：留空即「未绑定码」，目标机激活时由 /api/bind-license 回填机器码并重签
        const boundMachineId = machine_id ? String(machine_id).trim() : '';

        // 批量签发数量（默认 1，上限 100）
        const issueCount = Math.min(Math.max(parseInt(count, 10) || 1, 1), 100);

        // 规范化为 RFC3339（带时区）：教师端用 DateTime<Utc>::from_str 解析，
        // 原始的 "2026-09-27T11:38" 缺时区会解析失败，导致过期时间静默失效
        let normalizedExpiry = null;
        if (expiry_date) {
            const d = new Date(expiry_date);
            if (isNaN(d.getTime())) {
                return sendJSON(res, { success: false, error: 'INVALID_EXPIRY_DATE' }, 400);
            }
            normalizedExpiry = d.toISOString();
        }
        if (license_type === 'permanent' && normalizedExpiry) {
            return sendJSON(res, { success: false, error: 'PERMANENT_NO_EXPIRY' }, 400);
        }
        if (normalizedExpiry && new Date(normalizedExpiry) < new Date()) {
            return sendJSON(res, { success: false, error: 'EXPIRY_IN_PAST' }, 400);
        }

        let secretKey;
        try {
            secretKey = loadPrivateKey(kid);
        } catch (e) {
            return sendJSON(res, { success: false, error: e.message }, 500);
        }

        const header = `TTS-${license_type === 'permanent' ? 'PRO' : license_type === 'temporary' ? 'TMP' : 'TRL'}`;
        const issuedAtBase = Date.now();
        const results = [];

        // SN 短码签发记录：与 codes.json 分离，避免与 handleGenerateCodes 的 camelCase 结构冲突
        const signedCodes = readData(licenseFiles.signedCodes);
        const existingSNs = new Set(signedCodes.map(c => c.sn).filter(Boolean));

        for (let i = 0; i < issueCount; i++) {
            const payload = {
                machine_id: boundMachineId,
                license_type: license_type,
                expiry_date: license_type === 'permanent' ? null : normalizedExpiry,
                max_devices: max_devices || 1,
                // 毫秒级错开，保证同一批次每个码的 payload 互不相同（payload 即码的内容本身）
                issued_at: new Date(issuedAtBase + i).toISOString(),
                key_id: kid
            };
            // 产品分类进签名 payload（选了产品才写入，通用码保持原 6 字段结构）
            if (signedProduct) payload.product = signedProduct;

            const signatureBase64 = signPayload(payload, secretKey);
            const code = assembleSignedCode(header, payload, signatureBase64);

            // 生成 16 位随机 SN（在线激活查表用），与长签名码 code 并存
            const sn = generateSN(existingSNs);
            existingSNs.add(sn);
            signedCodes.push({
                sn,
                license_type: license_type,
                expiry_date: license_type === 'permanent' ? null : normalizedExpiry,
                machine_id: boundMachineId,
                product: signedProduct,
                key_id: kid,
                signed_code: code,
                created_at: new Date().toISOString(),
                activated: false,
                activated_machine_id: '',
                activated_mac_address: ''
            });

            // 其余业务附加信息只写进审计记录，不进签名 payload（payload 参与签名，客户端按固定结构验签）
            // sn + mac_address 进审计，控制台签发记录可显示 SN 与目标 MAC
            logIssueAudit(payload, kid, code, { school_name, remark, receiver_cap, master_cap, product: signedProduct, sn, mac_address: body.mac_address });

            results.push({ code, sn, payload, signature_base64: signatureBase64 });
        }
        saveData(licenseFiles.signedCodes, signedCodes);

        sendJSON(res, {
            success: true,
            count: results.length,
            bound: !!boundMachineId,
            codes: results,
            // 兼容旧调用方：单码字段
            code: results[0].code,
            sn: results[0].sn,
            payload: results[0].payload,
            signature_base64: results[0].signature_base64
        });
    } catch (e) {
        sendJSON(res, { success: false, error: e.message }, 500);
    }
}

// 拆解签名码，返回公共部分；格式非法返回 null
function splitSignedCode(code) {
    const parts = code.split('-');
    if (parts.length < 4) return null;
    const payloadB64 = parts[parts.length - 2];
    const signatureB64 = parts[parts.length - 1];
    const payloadBytes = Buffer.from(payloadB64, 'base64');
    const signatureBytes = Buffer.from(signatureB64, 'base64');
    if (signatureBytes.length !== 64 || payloadBytes.length === 0) return null;
    let payload;
    try {
        payload = JSON.parse(payloadBytes.toString('utf8'));
    } catch (e) {
        return null;
    }
    if (!payload || typeof payload !== 'object'
        || typeof payload.machine_id !== 'string'
        || typeof payload.key_id !== 'string' || !payload.key_id
        || !payload.license_type) {
        return null;
    }
    return {
        headerPrefix: parts.slice(0, parts.length - 2).join('-'),
        payloadB64,
        signatureB64,
        payloadBytes,
        signatureBytes,
        payload
    };
}

// 绑定授权码：目标机激活未绑定码（machine_id 为空）时联网调用，
// 服务器校验该码确为本服务器签发且尚未被占用，回填机器码后重新签发一张绑定码。
// 业务拒绝统一返回 HTTP 200 + success:false，便于教师端把 error 码翻译成具体提示。
async function handleBindLicense(req, res, body) {
    try {
        const { code, machine_id } = body || {};
        const targetMachine = machine_id ? String(machine_id).trim() : '';
        if (!targetMachine) {
            return sendJSON(res, { success: false, error: 'MACHINE_ID_REQUIRED' });
        }
        if (!code || typeof code !== 'string') {
            return sendJSON(res, { success: false, error: 'CODE_REQUIRED' });
        }

        const parsed = splitSignedCode(code);
        if (!parsed) {
            return sendJSON(res, { success: false, error: 'CODE_FORMAT_INVALID' });
        }
        const { headerPrefix, payloadBytes, signatureBytes, payload } = parsed;

        let secretKey;
        try {
            secretKey = loadPrivateKey(payload.key_id);
        } catch (e) {
            return sendJSON(res, { success: false, error: e.message });
        }

        // 验签：确认该码确由本服务器签发（nacl secretKey 后 32 字节即公钥）
        const nacl = require('tweetnacl');
        const publicKey = secretKey.slice(32);
        if (!nacl.sign.detached.verify(payloadBytes, signatureBytes, publicKey)) {
            return sendJSON(res, { success: false, error: 'CODE_SIGNATURE_INVALID' });
        }

        if (payload.expiry_date && new Date(payload.expiry_date) < new Date()) {
            return sendJSON(res, { success: false, error: 'EXPIRED' });
        }

        // 已是绑定码：只允许绑定码所属机器复用，其它机器一律拒绝
        if (payload.machine_id) {
            if (payload.machine_id === targetMachine) {
                return sendJSON(res, { success: true, code, payload, signature_base64: parsed.signatureB64, already_bound: true });
            }
            return sendJSON(res, { success: false, error: 'ALREADY_BOUND', bound_machine_id: payload.machine_id });
        }

        // 未绑定码：查消耗记录，防止同一张码被不同机器重复绑定
        // （未绑定码本身的 payload 里没有机器码，服务器必须靠这份记录判断是否已被领用）
        const bindings = readData(licenseFiles.bindings);
        const consumed = bindings.find(b => b.code === code);
        if (consumed) {
            if (consumed.machine_id === targetMachine) {
                const again = splitSignedCode(consumed.bound_code);
                if (again) {
                    return sendJSON(res, {
                        success: true,
                        code: consumed.bound_code,
                        payload: again.payload,
                        signature_base64: again.signatureB64,
                        already_bound: true
                    });
                }
            }
            return sendJSON(res, { success: false, error: 'ALREADY_BOUND', bound_machine_id: consumed.machine_id });
        }

        // 覆盖 machine_id 后重签。对象展开保持原字段顺序（machine_id 在首位）
        const boundPayload = { ...payload, machine_id: targetMachine };
        const signatureBase64 = signPayload(boundPayload, secretKey);
        const boundCode = assembleSignedCode(headerPrefix, boundPayload, signatureBase64);

        bindings.push({
            code,
            machine_id: targetMachine,
            bound_code: boundCode,
            bound_at: new Date().toISOString()
        });
        saveData(licenseFiles.bindings, bindings);

        // 绑定时把激活页填写的用户名带进审计 → 控制台"学校"列自动同步
        logBindAudit(boundPayload, boundCode, code, {
            ...body,
            school_name: String(body.user_name || '').trim()
        });

        sendJSON(res, {
            success: true,
            code: boundCode,
            payload: boundPayload,
            signature_base64: signatureBase64
        });
    } catch (e) {
        sendJSON(res, { success: false, error: e.message });
    }
}

function logBindAudit(payload, boundCode, originCode, extra = {}) {
    try {
        const activations = readData(licenseFiles.activations);
        const clean = obj => Object.fromEntries(
            Object.entries(obj).filter(([k, v]) => v !== undefined && v !== null && v !== '' && k !== 'code')
        );
        activations.push({
            id: Date.now(),
            timestamp: new Date().toISOString(),
            operator: payload.machine_id || 'unknown-device',
            action: 'bind',
            result: 'success',
            license_type: payload.license_type,
            expiry_date: payload.expiry_date,
            max_devices: payload.max_devices,
            target_machine_id: payload.machine_id,
            key_id: payload.key_id,
            // 产品分类随绑定记录回传，控制台据此区分教师端/视频管理系统的码
            product: payload.product,
            code: boundCode,
            code_prefix: boundCode.substring(0, 12),
            // 绑定前的原始未绑定码，便于回溯是哪张码绑到了这台机器
            origin_code: originCode,
            origin_code_prefix: originCode.substring(0, 12),
            ...clean(extra)
        });
        saveData(licenseFiles.activations, activations);
    } catch (e) {
        console.error('绑定审计写入失败:', e.message);
    }
}

// 目标机激活结果回传：已绑定码可离线激活，联网时教师端把激活结果 POST 到这里，
// 写一条 action:'activate' 审计；激活页填写的用户名映射为学校名称，控制台"学校"列自动同步
// （用户名留空则不写 school_name，管理员之后可在控制台点"编辑"补充）
async function handleActivationReport(req, res, body) {
    try {
        const { code, machine_code, user_name } = body || {};
        if (!code || typeof code !== 'string') {
            return sendJSON(res, { success: false, error: 'CODE_REQUIRED' }, 400);
        }
        const parsed = splitSignedCode(code);
        if (!parsed) {
            return sendJSON(res, { success: false, error: 'CODE_FORMAT_INVALID' }, 400);
        }
        const { payloadBytes, signatureBytes, payload } = parsed;

        let secretKey;
        try {
            secretKey = loadPrivateKey(payload.key_id);
        } catch (e) {
            return sendJSON(res, { success: false, error: 'KEY_ID_UNKNOWN' }, 400);
        }

        // 验签：只记录确由本服务器签发的码，防止伪造回传污染审计
        const nacl = require('tweetnacl');
        if (!nacl.sign.detached.verify(payloadBytes, signatureBytes, secretKey.slice(32))) {
            return sendJSON(res, { success: false, error: 'CODE_SIGNATURE_INVALID' }, 403);
        }

        const codeText = code;
        const target = (machine_code ? String(machine_code).trim() : '') || payload.machine_id || '';
        const school = user_name ? String(user_name).trim() : '';
        const activations = readData(licenseFiles.activations);
        activations.push({
            id: Date.now(),
            timestamp: new Date().toISOString(),
            operator: target || 'unknown-device',
            action: 'activate',
            result: 'success',
            license_type: payload.license_type,
            expiry_date: payload.expiry_date,
            max_devices: payload.max_devices,
            target_machine_id: target,
            key_id: payload.key_id,
            product: payload.product,
            code: codeText,
            code_prefix: codeText.substring(0, 12),
            ...(school ? { school_name: school } : {})
        });
        saveData(licenseFiles.activations, activations);
        sendJSON(res, { success: true });
    } catch (e) {
        console.error('激活回传写入失败:', e);
        sendJSON(res, { success: false, error: 'REPORT_FAILED' }, 500);
    }
}

// 目标机（视频管理系统等）激活校验一站式接口：
// 验签 → 产品匹配 → 过期检查 → 未绑定码自动绑定本机 → 写审计。
// 与 /api/bind-license 的区别：bind 只处理"未绑定码→绑定"，本接口同时支持已绑定码的归属校验，
// 供 VMS 服务端（licenseLimit.js）在激活时一次调用完成。
// 每次激活在审计里只留一行：新绑定走 bind 审计（含学校名称），已绑定码走 activate 审计。
async function handleActivateLicense(req, res, body) {
    try {
        const { code, machine_id, user_name, product } = body || {};
        const targetMachine = machine_id ? String(machine_id).trim() : '';
        const reqProduct = product ? String(product).trim() : '';
        if (!targetMachine) {
            return sendJSON(res, { success: false, error: 'MACHINE_ID_REQUIRED' });
        }
        if (!code || typeof code !== 'string') {
            return sendJSON(res, { success: false, error: 'CODE_REQUIRED' }, 400);
        }
        const parsed = splitSignedCode(code);
        if (!parsed) {
            return sendJSON(res, { success: false, error: 'CODE_FORMAT_INVALID' }, 400);
        }
        const { headerPrefix, payloadBytes, signatureBytes, payload } = parsed;

        let secretKey;
        try {
            secretKey = loadPrivateKey(payload.key_id);
        } catch (e) {
            return sendJSON(res, { success: false, error: 'KEY_ID_UNKNOWN', message: e.message }, 400);
        }
        const nacl = require('tweetnacl');
        if (!nacl.sign.detached.verify(payloadBytes, signatureBytes, secretKey.slice(32))) {
            return sendJSON(res, { success: false, error: 'CODE_SIGNATURE_INVALID' }, 403);
        }

        // 产品隔离：码绑定了 product 时必须与请求方一致；存量不带 product 的通用码任何产品可用
        if (payload.product && reqProduct && payload.product !== reqProduct) {
            const name = payload.product === 'teacher' ? '教师端' : '视频管理系统';
            return sendJSON(res, {
                success: false,
                error: 'PRODUCT_MISMATCH',
                message: `该授权码仅限${name}使用`
            }, 403);
        }
        if (payload.expiry_date && new Date(payload.expiry_date) < new Date()) {
            return sendJSON(res, { success: false, error: 'EXPIRED', message: '授权码已过期，请续期或重新申请' });
        }

        const school = user_name ? String(user_name).trim() : '';
        let effectiveCode = code;
        let effectivePayload = payload;
        let signatureBase64 = parsed.signatureB64;
        let justBound = false;

        if (!payload.machine_id) {
            // 未绑定码：绑定本机（与 /api/bind-license 相同的消耗检查与重签逻辑）
            const bindings = readData(licenseFiles.bindings);
            const consumed = bindings.find(b => b.code === code);
            if (consumed) {
                if (consumed.machine_id !== targetMachine) {
                    return sendJSON(res, {
                        success: false,
                        error: 'ALREADY_BOUND',
                        bound_machine_id: consumed.machine_id,
                        message: '该授权码已绑定到其它设备，无法在本机激活'
                    });
                }
                const again = splitSignedCode(consumed.bound_code);
                if (!again) {
                    return sendJSON(res, { success: false, error: 'CODE_FORMAT_INVALID' }, 500);
                }
                effectiveCode = consumed.bound_code;
                effectivePayload = again.payload;
                signatureBase64 = again.signatureB64;
            } else {
                const boundPayload = { ...payload, machine_id: targetMachine };
                signatureBase64 = signPayload(boundPayload, secretKey);
                effectiveCode = assembleSignedCode(headerPrefix, boundPayload, signatureBase64);
                effectivePayload = boundPayload;
                bindings.push({
                    code,
                    machine_id: targetMachine,
                    bound_code: effectiveCode,
                    bound_at: new Date().toISOString()
                });
                saveData(licenseFiles.bindings, bindings);
                logBindAudit(boundPayload, effectiveCode, code, { school_name: school });
                justBound = true;
            }
        } else if (payload.machine_id !== targetMachine) {
            return sendJSON(res, {
                success: false,
                error: 'ALREADY_BOUND',
                bound_machine_id: payload.machine_id,
                message: '该授权码已绑定到其它设备，无法在本机激活'
            });
        }

        // 已绑定码的激活审计（刚绑定的那条已由 bind 审计记录，避免一次激活写两行）
        if (!justBound) {
            const activations = readData(licenseFiles.activations);
            activations.push({
                id: Date.now(),
                timestamp: new Date().toISOString(),
                operator: targetMachine,
                action: 'activate',
                result: 'success',
                license_type: effectivePayload.license_type,
                expiry_date: effectivePayload.expiry_date,
                max_devices: effectivePayload.max_devices,
                target_machine_id: targetMachine,
                key_id: effectivePayload.key_id,
                product: effectivePayload.product,
                code: effectiveCode,
                code_prefix: effectiveCode.substring(0, 12),
                ...(school ? { school_name: school } : {})
            });
            saveData(licenseFiles.activations, activations);
        }

        sendJSON(res, {
            success: true,
            code: effectiveCode,
            payload: effectivePayload,
            signature_base64: signatureBase64,
            license_type: effectivePayload.license_type,
            expiry_date: effectivePayload.expiry_date || null,
            activated_at: new Date().toISOString()
        });
    } catch (e) {
        console.error('激活校验失败:', e);
        sendJSON(res, { success: false, error: 'ACTIVATE_FAILED', message: e.message }, 500);
    }
}

// SN 短码在线激活：接收 {sn, machine_id, mac_address, product}，查 signed-codes.json，
// 校验未激活/已绑定本机/未过期/产品匹配，首次激活回填 activated_machine_id + activated_mac_address。
// 与 handleActivateLicense（长码验签）并存：长码走原接口，SN 走本接口。
async function handleActivateBySN(req, res, body) {
    try {
        const { sn, machine_id, mac_address, product } = body || {};
        const targetMachine = machine_id ? String(machine_id).trim() : '';
        const reqProduct = product ? String(product).trim() : '';
        const macAddr = mac_address ? String(mac_address).trim() : '';
        if (!targetMachine) {
            return sendJSON(res, { success: false, error: 'MACHINE_ID_REQUIRED' });
        }
        if (!sn || typeof sn !== 'string') {
            return sendJSON(res, { success: false, error: 'SN_REQUIRED' }, 400);
        }

        const signedCodes = readData(licenseFiles.signedCodes);
        const record = signedCodes.find(c => c.sn === sn);
        if (!record) {
            return sendJSON(res, { success: false, error: 'SN_NOT_FOUND', message: '授权码(SN)不存在' }, 404);
        }

        // 产品隔离：码绑定了 product 时必须与请求方一致；通用码任何产品可用
        if (record.product && reqProduct && record.product !== reqProduct) {
            const name = record.product === 'teacher' ? '教师端' : '视频管理系统';
            return sendJSON(res, {
                success: false,
                error: 'PRODUCT_MISMATCH',
                message: `该授权码仅限${name}使用`
            }, 403);
        }

        // 过期检查
        if (record.expiry_date && new Date(record.expiry_date) < new Date()) {
            return sendJSON(res, { success: false, error: 'EXPIRED', message: '授权码已过期，请续期或重新申请' });
        }

        // 已激活：只允许原机器复用，其它机器一律拒绝
        if (record.activated) {
            if (record.activated_machine_id === targetMachine) {
                return sendJSON(res, {
                    success: true,
                    license_type: record.license_type,
                    expiry_date: record.expiry_date || null,
                    product: record.product || '',
                    already_bound: true
                });
            }
            return sendJSON(res, {
                success: false,
                error: 'ALREADY_BOUND',
                bound_machine_id: record.activated_machine_id,
                message: '该授权码已绑定其他机器'
            });
        }

        // 首次激活：回填绑定信息
        record.activated = true;
        record.activated_machine_id = targetMachine;
        record.activated_mac_address = macAddr;
        record.activated_at = new Date().toISOString();
        saveData(licenseFiles.signedCodes, signedCodes);

        // 写激活审计：含 sn + mac_address，控制台签发记录可显示
        const activations = readData(licenseFiles.activations);
        activations.push({
            id: Date.now(),
            timestamp: new Date().toISOString(),
            operator: targetMachine,
            action: 'activate',
            result: 'success',
            license_type: record.license_type,
            expiry_date: record.expiry_date,
            target_machine_id: targetMachine,
            mac_address: macAddr,
            key_id: record.key_id,
            product: record.product,
            sn: record.sn,
            code: record.signed_code,
            code_prefix: record.signed_code.substring(0, 12)
        });
        saveData(licenseFiles.activations, activations);

        sendJSON(res, {
            success: true,
            license_type: record.license_type,
            expiry_date: record.expiry_date || null,
            product: record.product || '',
            activated_at: record.activated_at
        });
    } catch (e) {
        console.error('SN 激活失败:', e);
        sendJSON(res, { success: false, error: 'ACTIVATE_FAILED', message: e.message }, 500);
    }
}

// 确保数据目录存在
if (!fs.existsSync(CONFIG.licenseDataDir)) {
    fs.mkdirSync(CONFIG.licenseDataDir, { recursive: true });
}

// 初始化数据
function initData() {
    if (!fs.existsSync(licenseFiles.admins)) {
        const adminPassword = bcrypt.hashSync('admin123', 10);
        const admins = [{
            id: 1,
            username: 'admin',
            password: adminPassword,
            email: 'admin@system.com',
            createdAt: new Date().toISOString(),
            lastLogin: null
        }];
        fs.writeFileSync(licenseFiles.admins, JSON.stringify(admins, null, 2));
        console.log('✓ 默认管理员账户已创建: admin / admin123');
    }

    if (!fs.existsSync(licenseFiles.codes)) {
        fs.writeFileSync(licenseFiles.codes, JSON.stringify([], null, 2));
    }
    if (!fs.existsSync(licenseFiles.activations)) {
        fs.writeFileSync(licenseFiles.activations, JSON.stringify([], null, 2));
    }
    if (!fs.existsSync(licenseFiles.signedCodes)) {
        fs.writeFileSync(licenseFiles.signedCodes, JSON.stringify([], null, 2));
    }
}

// 读取数据
function readData(filename) {
    try {
        return JSON.parse(fs.readFileSync(filename, 'utf8'));
    } catch (error) {
        console.error('读取数据失败:', error);
        return [];
    }
}

// 保存数据
function saveData(filename, data) {
    fs.writeFileSync(filename, JSON.stringify(data, null, 2));
}

// 发送 JSON 响应
function sendJSON(res, data, statusCode = 200) {
    res.writeHead(statusCode, { 'Content-Type': 'application/json; charset=utf-8', 'Access-Control-Allow-Origin': '*' });
    res.end(JSON.stringify(data, null, 2));
}

// 生成注册码（不依赖机器码）
function generateLicenseCode(licenseType) {
    const prefix = 'TRNG'; // 教学系统前缀
    const typeCode = licenseType === 'permanent' ? 'PRO' : 'TRL';
    const timestamp = Date.now().toString(36).toUpperCase();
    const random1 = Math.random().toString(36).substring(2, 10).toUpperCase();
    const random2 = Math.random().toString(36).substring(2, 10).toUpperCase();
    const checksum = Math.floor(Math.random() * 9999).toString(16).toUpperCase().padStart(4, '0');
    return `${prefix}-${typeCode}-${timestamp}-${random1}-${checksum}`;
}

// 生成 16 位纯随机 SN（大写字母+数字，无前缀），在线激活时查 signed-codes.json 查表
function generateSN(existingSet) {
    const charset = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789';
    for (let attempt = 0; attempt < 100; attempt++) {
        let sn = '';
        const bytes = crypto.randomBytes(16);
        for (let i = 0; i < 16; i++) {
            sn += charset[bytes[i] % charset.length];
        }
        if (!existingSet || !existingSet.has(sn)) return sn;
    }
    return null;
}

// 记录激活日志
function logActivation(codeId, machineCode, registrationCode, action, result, additionalInfo = {}) {
    const activations = readData(licenseFiles.activations);
    activations.push({
        id: Date.now(),
        timestamp: new Date().toISOString(),
        codeId,
        machineCode,
        registrationCode,
        action,
        result,
        ...additionalInfo
    });
    saveData(licenseFiles.activations, activations);
}

// 管理员登录
async function handleAdminLogin(req, res, body) {
    try {
        const { username, password } = body;

        if (!username || !password) {
            return sendJSON(res, { success: false, message: '用户名和密码不能为空' }, 400);
        }

        const admins = readData(licenseFiles.admins);
        const admin = admins.find(a => a.username === username);

        if (!admin) {
            return sendJSON(res, { success: false, message: '用户名或密码错误' }, 401);
        }

        if (!bcrypt.compareSync(password, admin.password)) {
            return sendJSON(res, { success: false, message: '用户名或密码错误' }, 401);
        }

        admin.lastLogin = new Date().toISOString();
        saveData(licenseFiles.admins, admins);

        sendJSON(res, {
            success: true,
            message: '登录成功',
            admin: {
                id: admin.id,
                username: admin.username,
                email: admin.email
            }
        });

        console.log(`管理员登录成功: ${username}`);
    } catch (error) {
        console.error('登录错误:', error);
        sendJSON(res, { success: false, message: '服务器错误' }, 500);
    }
}

// 获取统计数据
function handleAdminStats(req, res) {
    try {
        const codes = readData(licenseFiles.codes);
        const activations = readData(licenseFiles.activations);

        // 按产品分类统计注册码（teacher=教师端 / vms=视频管理系统 / 通用=未绑定产品）
        const byProduct = {};
        for (const c of codes) {
            const key = c.product || '通用';
            if (!byProduct[key]) byProduct[key] = { total: 0, active: 0, used: 0 };
            byProduct[key].total++;
            if (c.status === 'active') byProduct[key].active++;
            else if (c.status === 'used') byProduct[key].used++;
        }

        const codesMap = new Map(codes.map(c => [c.code, c.product || null]));
        const enrichedActs = activations.slice(-20).reverse().map(a => {
            const codeStr = a.registrationCode || (a.details && a.details.registrationCode) || null;
            // 签名码的 product 记在审计本身；旧短码体系才需要按码反查 codes.json
            return { ...a, product: a.product || (codeStr ? (codesMap.get(codeStr) ?? null) : null) };
        });

        const stats = {
            total: codes.length,
            active: codes.filter(c => c.status === 'active').length,
            used: codes.filter(c => c.status === 'used').length,
            expired: codes.filter(c => c.status === 'expired').length,
            byProduct,
            activations: enrichedActs
        };

        sendJSON(res, { success: true, data: stats });
    } catch (error) {
        console.error('获取统计错误:', error);
        sendJSON(res, { success: false, message: '获取统计失败' }, 500);
    }
}

// 获取注册码列表
function handleAdminCodes(req, res) {
    try {
        const urlObj = url.parse(req.url, true);
        const search = urlObj.query || {};
        const page = parseInt(search.page) || 1;
        const limit = parseInt(search.limit) || 20;
        const status = search.status;
        const type = search.type;

        let codes = readData(licenseFiles.codes);

        if (status) codes = codes.filter(c => c.status === status);
        if (type) codes = codes.filter(c => c.licenseType === type);

        const start = (page - 1) * limit;
        const end = start + limit;
        const paginatedCodes = codes.slice(start, end);

        sendJSON(res, {
            success: true,
            data: paginatedCodes,
            pagination: {
                page,
                limit,
                total: codes.length,
                pages: Math.ceil(codes.length / limit)
            }
        });
    } catch (error) {
        console.error('获取注册码错误:', error);
        sendJSON(res, { success: false, message: '获取注册码失败' }, 500);
    }
}

// 生成注册码
async function handleGenerateCodes(req, res, body) {
    try {
        const { count, licenseType, trialMonths, userName, product } = body;

        // 产品分类：teacher=教师端，vms=视频管理系统；缺省视为通用（不限制产品）
        if (product !== undefined && product !== null && product !== '' && !PRODUCTS.includes(product)) {
            return sendJSON(res, { success: false, message: `产品分类不合法，可选值：${PRODUCTS.join(' / ')}` }, 400);
        }
        const effectiveProduct = product || null;

        if (!count || count < 1 || count > 100) {
            return sendJSON(res, { success: false, message: '生成数量必须在1-100之间' }, 400);
        }

        const codes = readData(licenseFiles.codes);
        const generatedCodes = [];

        for (let i = 0; i < count; i++) {
            const code = generateLicenseCode(licenseType);

            let expiresAt = null;
            if (licenseType === 'trial' && trialMonths > 0) {
                const date = new Date();
                date.setMonth(date.getMonth() + trialMonths);
                expiresAt = date.toISOString();
            }

            const newCode = {
                id: Date.now() + i,
                code,
                product: effectiveProduct,
                licenseType,
                trialMonths: licenseType === 'trial' ? (trialMonths || 3) : 0,
                userName: userName || null,
                status: 'active',
                createdAt: new Date().toISOString(),
                expiresAt,
                boundMachineCode: null,
                activatedAt: null,
                activationCount: 0
            };

            codes.push(newCode);
            generatedCodes.push(newCode);
        }

        saveData(licenseFiles.codes, codes);

        sendJSON(res, {
            success: true,
            message: `成功生成 ${count} 个注册码`,
            codes: generatedCodes,
            note: '注册码不绑定机器码，激活时将绑定当前设备'
        });

        console.log(`生成了 ${count} 个注册码`);
    } catch (error) {
        console.error('生成注册码错误:', error);
        sendJSON(res, { success: false, message: '生成注册码失败' }, 500);
    }
}

// 获取激活记录
function handleAdminActivations(req, res) {
    try {
        const urlObj = url.parse(req.url, true);
        const search = urlObj.query || {};
        const page = parseInt(search.page) || 1;
        const limit = parseInt(search.limit) || 20;
        const result = search.result;

        let activations = readData(licenseFiles.activations);
        activations.reverse();

        if (result) activations = activations.filter(a => a.result === result);

        // 关联注册码的产品分类（用于管理界面展示）
        const codesMap = new Map(readData(licenseFiles.codes).map(c => [c.code, c.product || null]));
        const enriched = activations.map(a => {
            const codeStr = a.registrationCode || (a.details && a.details.registrationCode) || null;
            // 签名码的 product 记在审计本身；旧短码体系才需要按码反查 codes.json
            return { ...a, product: a.product || (codeStr ? (codesMap.get(codeStr) ?? null) : null) };
        });

        const start = (page - 1) * limit;
        const end = start + limit;
        const paginatedActivations = enriched.slice(start, end);

        sendJSON(res, {
            success: true,
            data: paginatedActivations,
            pagination: {
                page,
                limit,
                total: activations.length,
                pages: Math.ceil(activations.length / limit)
            }
        });
    } catch (error) {
        console.error('获取激活记录错误:', error);
        sendJSON(res, { success: false, message: '获取激活记录失败' }, 500);
    }
}

// 更新签发/绑定记录的业务信息（目标机注册后补充学校名称、备注等）
// 只改审计记录的附加字段，不改动授权码本身与签名
function handleUpdateActivation(req, res, body) {
    try {
        const { id, school_name, remark } = body || {};
        if (id === undefined || id === null || id === '') {
            return sendJSON(res, { success: false, message: '缺少记录 id' }, 400);
        }
        const activations = readData(licenseFiles.activations);
        const item = activations.find(a => String(a.id) === String(id));
        if (!item) {
            return sendJSON(res, { success: false, message: '签发记录不存在' }, 404);
        }
        const setField = (key, value) => {
            if (value === undefined) return;
            const v = String(value === null ? '' : value).trim();
            if (v) item[key] = v;
            else delete item[key];
        };
        setField('school_name', school_name);
        setField('remark', remark);
        saveData(licenseFiles.activations, activations);
        sendJSON(res, { success: true, data: item });
    } catch (error) {
        console.error('更新签发记录错误:', error);
        sendJSON(res, { success: false, message: '更新签发记录失败' }, 500);
    }
}

// 删除签发记录：清理过期记录或机器码变更的旧记录
// 联动清理 signed-codes.json 中对应 SN 记录与 bindings.json 中对应绑定，释放该授权码
function handleDeleteActivation(req, res, body) {
    try {
        const { id } = body || {};
        if (id === undefined || id === null || id === '') {
            return sendJSON(res, { success: false, message: '缺少记录 id' }, 400);
        }
        const activations = readData(licenseFiles.activations);
        const item = activations.find(a => String(a.id) === String(id));
        if (!item) {
            return sendJSON(res, { success: false, message: '签发记录不存在' }, 404);
        }

        // 收集要清理的码（审计记录里的 code 与 origin_code 都可能是绑定记录的 key）
        const codesToClean = [item.code, item.origin_code].filter(Boolean);
        const snToClean = item.sn || '';

        // 1. 删除审计记录
        const remaining = activations.filter(a => String(a.id) !== String(id));
        saveData(licenseFiles.activations, remaining);

        // 2. 删除 signed-codes.json 中对应 SN 记录（释放 SN，可重新签发）
        if (snToClean) {
            const signedCodes = readData(licenseFiles.signedCodes);
            const filtered = signedCodes.filter(c => c.sn !== snToClean);
            saveData(licenseFiles.signedCodes, filtered);
        }

        // 3. 删除 bindings.json 中对应绑定记录（释放未绑定码的占用）
        if (codesToClean.length) {
            const bindings = readData(licenseFiles.bindings);
            const filtered = bindings.filter(b => !codesToClean.includes(b.code) && !codesToClean.includes(b.bound_code));
            saveData(licenseFiles.bindings, filtered);
        }

        sendJSON(res, { success: true, message: '记录已删除' });
    } catch (error) {
        console.error('删除签发记录错误:', error);
        sendJSON(res, { success: false, message: '删除签发记录失败' }, 500);
    }
}

// 验证注册码
async function handleVerifyCode(req, res, body) {
    try {
        const { registrationCode, product } = body;
        // product：请求方产品分类（teacher=教师端 / vms=视频管理系统），用于校验该码是否允许本产品使用
        if (!registrationCode) {
            return sendJSON(res, { success: false, message: '缺少必要参数' }, 400);
        }

        // 验证格式（更宽松的正则，支持各种格式）
        const parts = registrationCode.split('-');
        if (parts.length !== 5) {
            return sendJSON(res, { success: false, message: '注册码格式不正确：需要5个部分（用-分隔）' }, 400);
        }

        const prefix = parts[0];
        const typeCode = parts[1];
        const random1 = parts[2];
        const random2 = parts[3];
        const checksum = parts[4];

        // 验证各部分格式
        if (prefix.length !== 4 || !/^[A-Z0-9]{4}$/.test(prefix)) {
            return sendJSON(res, { success: false, message: '注册码前缀必须是4位字母数字' }, 400);
        }

        if (typeCode !== 'PRO' && typeCode !== 'TRL') {
            return sendJSON(res, { success: false, message: '注册码类型必须是PRO或TRL' }, 400);
        }

        if (random1.length !== 8 || !/^[A-Z0-9-]{8}$/.test(random1)) {
            return sendJSON(res, { success: false, message: '注册码第3部分必须是8位字母数字' }, 400);
        }

        if (random2.length !== 8 || !/^[A-Z0-9-]{8}$/.test(random2)) {
            return sendJSON(res, { success: false, message: '注册码第4部分必须是8位字母数字' }, 400);
        }

        if (checksum.length !== 4 || !/^[A-Z0-9]{4}$/.test(checksum)) {
            return sendJSON(res, { success: false, message: '注册码校验和必须是4位字母数字' }, 400);
        }

        const codes = readData(licenseFiles.codes);
        const record = codes.find(c => c.code === registrationCode);

        if (!record) {
            return sendJSON(res, { success: false, message: '注册码无效，请检查是否正确' }, 400);
        }

        // 产品分类匹配校验：注册码绑定了产品时，请求方产品必须一致
        if (record.product) {
            const reqProduct = (product || '').trim();
            if (reqProduct !== record.product) {
                const productName = record.product === 'teacher' ? '教师端' : '视频管理系统';
                return sendJSON(res, { success: false, message: `该注册码仅限${productName}使用，请使用对应产品校验` }, 403);
            }
        }

        if (record.status !== 'active') {
            if (record.status === 'used') {
                return sendJSON(res, { success: false, message: '注册码已被使用' }, 400);
            }
            if (record.status === 'expired') {
                return sendJSON(res, { success: false, message: '注册码已过期' }, 400);
            }
            return sendJSON(res, { success: false, message: '注册码状态异常' }, 400);
        }

        if (record.expiresAt && new Date(record.expiresAt) < new Date()) {
            record.status = 'expired';
            saveData(licenseFiles.codes, codes);
            return sendJSON(res, { success: false, message: '注册码已过期' }, 400);
        }

        sendJSON(res, {
            success: true,
            product: record.product || null,
            licenseType: record.licenseType,
            trialMonths: record.trialMonths,
            userName: record.userName,
            expiresAt: record.expiresAt,
            message: '注册码有效，可以激活'
        });

    } catch (error) {
        console.error('验证注册码错误:', error);
        sendJSON(res, { success: false, message: '验证失败' }, 500);
    }
}

// 激活注册码（绑定机器码）
async function handleActivateCode(req, res, body) {
    try {
        const { registrationCode, machineCode, userName, deviceInfo, product } = body;
        // 移除机器码前缀验证，支持新格式
        // 新系统不要求注册码前缀匹配机器码，激活时才绑定设备
        // product：激活方产品分类（teacher=教师端 / vms=视频管理系统）；注册码绑定产品时须匹配，
        // 未绑定产品（存量码，product 为空）则任何产品均可激活

        const codes = readData(licenseFiles.codes);
        const codeIndex = codes.findIndex(c => c.code === registrationCode);

        if (codeIndex === -1) {
            logActivation(null, machineCode, registrationCode, 'activate', 'failed', '注册码无效');
            return sendJSON(res, { success: false, message: '注册码无效，请检查是否正确' }, 400);
        }

        const record = codes[codeIndex];

        // 产品分类匹配校验：注册码绑定了产品时，请求方产品必须一致
        if (record.product) {
            const reqProduct = (product || '').trim();
            if (reqProduct !== record.product) {
                const productName = record.product === 'teacher' ? '教师端' : '视频管理系统';
                logActivation(record.id, machineCode, registrationCode, 'activate', 'failed', `产品不匹配：该码仅限${productName}使用`);
                return sendJSON(res, { success: false, message: `该注册码仅限${productName}使用，请使用对应产品激活` }, 403);
            }
        }

        if (record.status !== 'active') {
            if (record.status === 'used') {
                logActivation(record.id, machineCode, registrationCode, 'activate', 'failed', '注册码已被使用');
                return sendJSON(res, { success: false, message: '注册码已被使用' }, 400);
            }
            if (record.status === 'expired') {
                logActivation(record.id, machineCode, registrationCode, 'activate', 'expired', '注册码已过期');
                return sendJSON(res, { success: false, message: '注册码已过期' }, 400);
            }
        }

        if (record.expiresAt && new Date(record.expiresAt) < new Date()) {
            record.status = 'expired';
            saveData(licenseFiles.codes, codes);
            logActivation(record.id, machineCode, registrationCode, 'activate', 'expired', '注册码已过期');
            return sendJSON(res, { success: false, message: '注册码已过期' }, 400);
        }

        // 新系统允许同一设备使用不同注册码（更灵活）
        // 移除设备重复绑定检查，支持灵活的授权管理

        // 激活注册码并绑定机器码
        let expiresAt = null;
        if (record.licenseType !== 'permanent') {
            const date = new Date();
            date.setMonth(date.getMonth() + (record.trialMonths || 3));
            expiresAt = date.toISOString();
        }

        codes[codeIndex] = {
            ...record,
            status: 'used',
            boundMachineCode: machineCode,
            activatedAt: new Date().toISOString(),
            activatedDevice: deviceInfo || machineCode,
            userName: userName || record.userName,
            expiresAt,
            activationCount: (record.activationCount || 0) + 1
        };

        saveData(licenseFiles.codes, codes);

        logActivation(record.id, machineCode, registrationCode, 'activate', 'success', {
            userName,
            deviceInfo
        });

        sendJSON(res, {
            success: true,
            product: record.product || null,
            licenseType: record.licenseType,
            trialMonths: record.trialMonths,
            userName: userName || record.userName,
            expiresAt,
            machineCode: machineCode,
            message: '激活成功！'
        });

        console.log(`注册码 ${registrationCode} 已激活，绑定机器码: ${machineCode}`);
    } catch (error) {
        console.error('激活注册码错误:', error);
        sendJSON(res, { success: false, message: '激活失败' }, 500);
    }
}

// 解析请求体
function parseBody(req) {
    return new Promise((resolve) => {
        let body = '';
        req.on('data', chunk => {
            body += chunk.toString();
        });
        req.on('end', () => {
            try {
                resolve(JSON.parse(body || '{}'));
            } catch (error) {
                resolve({});
            }
        });
    });
}

// 静态文件服务
function serveStaticFile(res, filePath) {
    fs.readFile(filePath, (err, data) => {
        if (err) {
            console.error('文件不存在:', filePath);
            res.writeHead(404, { 'Content-Type': 'text/html; charset=utf-8' });
            res.end('<h1>404 - 文件不存在</h1>');
            return;
        }

        const ext = path.extname(filePath);
        const contentTypes = {
            '.html': 'text/html; charset=utf-8',
            '.css': 'text/css; charset=utf-8',
            '.js': 'application/javascript; charset=utf-8',
            '.json': 'application/json; charset=utf-8'
        };

        const contentType = contentTypes[ext] || 'application/octet-stream';
        res.writeHead(200, { 'Content-Type': contentType });
        res.end(data);
    });
}

// 启动服务器
function startServer() {
    console.log('==========================================');
    console.log('  🔐 注册码授权管理服务器 v3.0');
    console.log('    （仅注册码激活/校验/管理，唯一授权服务）');
    console.log('==========================================');
    console.log();
    console.log('✨ 功能:');
    console.log('  - 注册码生成不依赖机器码');
    console.log('  - 激活时自动绑定当前设备');
    console.log('  - 支持多设备授权管理');
    console.log('  - 完整的激活审计日志');
    console.log();

    initData();

    const server = http.createServer(async (req, res) => {
        res.setHeader('Access-Control-Allow-Origin', '*');
        res.setHeader('Access-Control-Allow-Methods', 'GET, POST, DELETE, OPTIONS');
        res.setHeader('Access-Control-Allow-Headers', 'Content-Type, Authorization, X-Request-Signature, X-Request-Timestamp');

        if (req.method === 'OPTIONS') {
            res.writeHead(200);
            res.end();
            return;
        }

        const urlObj = url.parse(req.url, true);
        const pathname = urlObj.pathname;

        // 健康检查端点
        if (pathname === '/health') {
            sendJSON(res, {
                status: 'healthy',
                service: 'license-management-server',
                timestamp: new Date().toISOString(),
                uptime: process.uptime(),
                version: '2.0.0',
                checks: {
                    http: 'running',
                    database: 'connected'
                }
            });
        }
        else if (pathname === '/license-manager') {
            serveStaticFile(res, path.join(__dirname, 'license-manager.html'));
        } else if (pathname === '/admin' || pathname === '/') {
            serveStaticFile(res, path.join(__dirname, 'admin.html'));
        } else if (pathname === '/api/admin/login' && req.method === 'POST') {
            const body = await parseBody(req);
            handleAdminLogin(req, res, body);
        } else if (pathname === '/api/admin/stats' && req.method === 'GET') {
            handleAdminStats(req, res);
        } else if (pathname === '/api/admin/codes' && req.method === 'GET') {
            handleAdminCodes(req, res);
        } else if (pathname === '/api/admin/generate-codes' && req.method === 'POST') {
            const body = await parseBody(req);
            handleGenerateCodes(req, res, body);
        } else if (pathname === '/api/admin/issue-signed' && req.method === 'POST') {
            const body = await parseBody(req);
            handleIssueSigned(req, res, body);
        } else if (pathname === '/api/admin/activations' && req.method === 'GET') {
            handleAdminActivations(req, res);
        } else if (pathname === '/api/admin/activation-update' && req.method === 'POST') {
            const body = await parseBody(req);
            handleUpdateActivation(req, res, body);
        } else if (pathname === '/api/admin/activation-delete' && req.method === 'POST') {
            const body = await parseBody(req);
            handleDeleteActivation(req, res, body);
        } else if (pathname === '/api/bind-license' && req.method === 'POST') {
            const body = await parseBody(req);
            handleBindLicense(req, res, body);
        } else if (pathname === '/api/activation-report' && req.method === 'POST') {
            const body = await parseBody(req);
            handleActivationReport(req, res, body);
        } else if (pathname === '/api/activate-license' && req.method === 'POST') {
            const body = await parseBody(req);
            handleActivateLicense(req, res, body);
        } else if (pathname === '/api/activate-by-sn' && req.method === 'POST') {
            const body = await parseBody(req);
            handleActivateBySN(req, res, body);
        } else if (pathname === '/api/verify-code' && req.method === 'POST') {
            const body = await parseBody(req);
            handleVerifyCode(req, res, body);
        } else if (pathname === '/api/activate-code' && req.method === 'POST') {
            const body = await parseBody(req);
            handleActivateCode(req, res, body);
        } else if (pathname === '/api' && req.method === 'GET') {
            sendJSON(res, {
                status: 'ok',
                version: '2.0.0',
                timestamp: new Date().toISOString(),
                message: '授权管理服务器运行正常',
                features: [
                    '注册码不依赖机器码',
                    '激活时绑定设备',
                    '支持多设备管理',
                    '完整激活日志'
                ]
            });
        } else {
            sendJSON(res, { error: 'Not Found' }, 404);
        }
    });

    server.listen(CONFIG.httpPort, '::', () => {
        const localIP = CONFIG.publicHost || getLocalIP();
        const hostDisplay = CONFIG.httpPort === 80 ? localIP : `${localIP}:${CONFIG.httpPort}`;
        console.log(`✓ 服务器运行在 http://${hostDisplay}`);
        console.log(`✓ 授权管理页面: http://${hostDisplay}/license-manager`);
        console.log(`✓ 注册码管理界面: http://${hostDisplay}/admin`);
        console.log(`✓ API 状态: http://${hostDisplay}/api`);
        console.log(`✓ 激活接口: /api/activate-code | 校验接口: /api/verify-code`);
        console.log();
        console.log('默认管理员账户:');
        console.log('  注册码管理: admin / admin123');
        console.log();
        console.log('按 Ctrl+C 停止服务器');
        console.log('==========================================');
    });

    server.on('error', (error) => {
        if (error.code === 'EADDRINUSE') {
            console.error(`❌ 错误: 端口 ${CONFIG.httpPort} 已被占用`);
            console.log('请尝试以下操作:');
            console.log('1. 停止占用该端口的程序');
            console.log('2. 修改配置中的端口号');
        } else {
            console.error('服务器错误:', error);
        }
    });
}

startServer();
