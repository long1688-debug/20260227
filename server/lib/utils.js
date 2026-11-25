const http = require('http');
const https = require('https');
const fs = require('fs');
const path = require('path');
const os = require('os');
const crypto = require('crypto');
const { CONFIG } = require('./state');

const OPENSSL_PATH = (function findOpenSSL() {
  try {
    const { execSync } = require('child_process');
    const result = execSync('where openssl 2>nul', { encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] }).trim();
    if (result) return result.split(/\r?\n/)[0].trim();
  } catch (e) {
    const pathEnv = process.env.PATH || '';
    const pathDirs = pathEnv.split(path.delimiter);
    for (const dir of pathDirs) {
      if (dir.toLowerCase().includes('mingw64') || dir.toLowerCase().includes('git')) {
        const candidate = path.join(dir, 'openssl.exe');
        if (fs.existsSync(candidate)) {
          return candidate;
        }
      }
    }
    const commonPaths = [
      path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Git', 'mingw64', 'bin', 'openssl.exe'),
      'C:\\Program Files\\Git\\mingw64\\bin\\openssl.exe',
      'C:\\Program Files (x86)\\Git\\mingw64\\bin\\openssl.exe',
      'C:\\msys64\\mingw64\\bin\\openssl.exe',
      'C:\\Users\\15719\\AppData\\Roaming\\qianfan-desktop-app\\lightsandbox\\git\\mingw64\\bin\\openssl.exe',
    ];
    for (const p of commonPaths) {
      if (fs.existsSync(p)) return p;
    }
  }
  return 'openssl';
})();
console.log(`[证书] OpenSSL 路径: ${OPENSSL_PATH}`);

function getLocalIP() {
  const interfaces = os.networkInterfaces();
  const wirelessKeywords = ['wi-fi', 'wifi', 'wireless', 'wlan', '802.11'];
  const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'];
  const skipSubnets = ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'];
  const candidates = [];

  console.log('[网络] 网卡扫描开始:');
  for (const name of Object.keys(interfaces)) {
    const lowerName = name.toLowerCase();
    const isVirtual = virtualKeywords.some(k => lowerName.includes(k));

    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
        const isSkipSubnet = skipSubnets.some(s => iface.address.startsWith(s));
        const isWireless = wirelessKeywords.some(k => lowerName.includes(k));

        let reason = '候选';
        if (isVirtual) reason = '虚拟网卡过滤';
        else if (isSkipSubnet) reason = '子网过滤';

        console.log(`[网络]   ${name}: ${iface.address} - ${reason} ${isWireless ? '(无线)' : ''}`);

        if (!isVirtual && !isSkipSubnet) {
          candidates.push({
            name,
            address: iface.address,
            isWireless,
            priority: isWireless ? 100 : 50
          });
        }
      }
    }
  }

  candidates.sort((a, b) => b.priority - a.priority);
  if (candidates.length > 0) {
    console.log(`[网络] 选择局域网IP: ${candidates[0].address} (网卡: ${candidates[0].name})`);
    return candidates[0].address;
  }

  for (const name of Object.keys(interfaces)) {
    const lowerName = name.toLowerCase();
    if (virtualKeywords.some(k => lowerName.includes(k))) continue;

    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
        const isSkipSubnet = skipSubnets.some(s => iface.address.startsWith(s));
        if (isSkipSubnet) continue;
        console.log(`[网络] 兜底选择IP: ${iface.address} (网卡: ${name})`);
        return iface.address;
      }
    }
  }
  return 'localhost';
}

function getLocalIPAddresses() {
  const ips = [];
  const interfaces = os.networkInterfaces();
  const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'];
  const skipSubnets = ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'];
  for (const [name, addrs] of Object.entries(interfaces)) {
    const lowerName = name.toLowerCase();
    const isVirtual = virtualKeywords.some(k => lowerName.includes(k));
    if (isVirtual) continue;
    for (const addr of addrs) {
      if (addr.family === 'IPv4' && !addr.internal) {
        const isSkipSubnet = skipSubnets.some(s => addr.address.startsWith(s));
        if (isSkipSubnet) continue;
        ips.push(addr.address);
      }
    }
  }
  return ips;
}

function fixIceCandidateLines(sdp, options = { filterTcpCandidates: false }) {
  const filterTcp = options && options.filterTcpCandidates === true;
  let normalized = sdp.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  normalized = normalized.replace(/(\S)(?=a=candidate:)/g, '$1\n');
  const lines = normalized.split('\n');

  let tcpFiltered = 0;
  let dropped = 0;
  let fixed = 0;

  const results = lines.map(line => {
    if (!line.startsWith('a=candidate:')) {
      return line;
    }

    let rest = line.substring('a=candidate:'.length).trim();
    while (/^candidate[:\s]*/i.test(rest)) {
      rest = rest.replace(/^candidate[:\s]*/i, '').trim();
    }
    rest = rest.replace(/tcptype\s*([^"]+)/gi, 'tcptype $1');
    rest = rest.replace(/^(\d+)\.(\d+)\s+/i, '$1 $2 ');

    const candidateRe = /^(?<foundation>\S+)\s+(?<component>\d+)\s+(?<transport>\S+)\s+(?<priority>\d+)\s+(?<addr>\S+)\s+(?<port>\d+)\s+typ\s+(?<type>\S+)(?<extras>.*)$/i;
    const match = rest.match(candidateRe);
    if (!match) {
      console.warn(`[ICE修复] 丢弃格式错误的候选项: ${line}`);
      dropped++;
      return '';
    }

    let foundation = match.groups.foundation;
    const componentId = match.groups.component;
    let transport = match.groups.transport;
    let priority = match.groups.priority;
    const addr = match.groups.addr;
    const port = match.groups.port;
    const typ = match.groups.type.toLowerCase();
    const extras = (match.groups.extras || '').trim();

    while (/^candidate[:\s]*/i.test(foundation)) {
      foundation = foundation.replace(/^candidate[:\s]*/i, '').trim();
    }
    foundation = foundation.replace(/^tcp$/i, '1');
    if (!foundation || !/^\d+$/.test(foundation)) {
      foundation = '1';
    }

    if (parseInt(priority, 10) < 1000) {
      const typePref = typ === 'host' ? 126 : (typ === 'srflx' ? 100 : 110);
      priority = String((typePref << 24) | (componentId === '1' ? 0 : 1));
    }

    const transportMatch = transport.match(/^(tcp|udp)(\d+)$/i);
    if (transportMatch) {
      transport = transportMatch[1].toLowerCase();
    } else {
      transport = transport.replace(/\d+$/i, '').toLowerCase();
    }

    if (filterTcp && transport === 'tcp') {
      tcpFiltered++;
      console.log(`[ICE修复] 过滤 TCP 候选: ${line}`);
      return '';
    }

    fixed++;
    const fixedParts = ['a=candidate:' + foundation, componentId, transport, priority, addr, port, 'typ', typ];
    if (extras) {
      fixedParts.push(extras);
    }
    return fixedParts.join(' ');
  });

  const filtered = results.filter(line => line && line.length > 0);
  if (tcpFiltered > 0 || dropped > 0 || fixed > 0) {
    console.log(`[ICE修复] 规整结果: tcpFiltered=${tcpFiltered}, dropped=${dropped}, fixed=${fixed}`);
  }
  return filtered.join('\r\n');
}

function checkZlmAvailable(callback) {
  const zlmHost = CONFIG.zlmHost || '127.0.0.1';
  const zlmPort = CONFIG.zlmHttpPort || 801;

  const socket = require('net').Socket();
  socket.setTimeout(1000);

  socket.on('connect', () => {
    socket.destroy();
    callback(true);
  });

  socket.on('timeout', () => {
    socket.destroy();
    callback(false);
  });

  socket.on('error', () => {
    socket.destroy();
    callback(false);
  });

  socket.connect(zlmPort, zlmHost);
}

function findFfmpegPath() {
  const bundledPaths = [
    process.env.FFMPEG_DIR ? path.join(process.env.FFMPEG_DIR, 'ffmpeg.exe') : null,
    path.join(__dirname, '..', 'bin', 'ffmpeg.exe'),
  ];

  const commonPaths = [
    'C:\\ffmpeg\\bin\\ffmpeg.exe',
    'C:\\Program Files\\ffmpeg\\bin\\ffmpeg.exe',
    'C:\\ProgramData\\ffmpeg\\bin\\ffmpeg.exe',
    path.join(process.env.LOCALAPPDATA || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
    path.join(process.env.ProgramFiles || '', 'ffmpeg', 'bin', 'ffmpeg.exe'),
  ];

  for (const p of bundledPaths) {
    if (!p) continue;
    try {
      if (fs.existsSync(p)) {
        console.log('[系统检测] 找到随包 FFmpeg:', p);
        return p;
      }
    } catch (e) { }
  }

  for (const p of commonPaths) {
    try {
      if (fs.existsSync(p)) {
        console.log('[系统检测] 找到 FFmpeg:', p);
        return p;
      }
    } catch (e) { }
  }
  return null;
}

function ensureFfmpegInPath() {
  const currentPath = process.env.Path || process.env.PATH || '';
  const pathSep = process.platform === 'win32' ? ';' : ':';
  const pathDirs = currentPath.split(pathSep);

  const bundledDirs = [];
  if (process.env.FFMPEG_DIR) bundledDirs.push(process.env.FFMPEG_DIR);
  const ffmpegDirs = ['C:\\ffmpeg\\bin'];

  for (const dir of [...bundledDirs, ...ffmpegDirs]) {
    if (!pathDirs.includes(dir)) {
      try {
        if (fs.existsSync(dir)) {
          process.env.Path = dir + pathSep + process.env.Path;
          console.log('[系统检测] 已将 FFmpeg 目录添加到 PATH:', dir);
          return true;
        }
      } catch (e) { }
    } else {
      return true;
    }
  }
  return false;
}

async function checkFfmpegAvailable() {
  const { exec } = require('child_process');
  const util = require('util');
  const execPromise = util.promisify(exec);

  try {
    await execPromise('ffmpeg -version');
    return true;
  } catch (error) {
    console.warn('[系统检测] FFmpeg 不在 PATH 中，尝试自动查找...');
  }

  ensureFfmpegInPath();

  try {
    await execPromise('ffmpeg -version');
    console.log('[系统检测] FFmpeg 已可用');
    return true;
  } catch (error) {
    const ffmpegPath = findFfmpegPath();
    if (ffmpegPath) {
      const ffmpegDir = path.dirname(ffmpegPath);
      process.env.Path = ffmpegDir + ';' + process.env.Path;
      console.log('[系统检测] 已通过完整路径添加 FFmpeg:', ffmpegDir);
      try {
        await execPromise('ffmpeg -version');
        return true;
      } catch (e) { }
    }
    console.warn('[系统检测] FFmpeg 不可用:', error.message);
    console.warn('[系统检测] 请安装 FFmpeg 并添加到 PATH，或将其放在 C:\\ffmpeg\\bin\\ 目录下');
    return false;
  }
}

let forgePki = null;
function getForgePki() {
  if (forgePki) return forgePki;
  try {
    const forge = require('node-forge');
    forgePki = forge.pki;
    return forgePki;
  } catch (e) {
    console.warn('[证书] node-forge 加载失败，将无法在无 OpenSSL 环境下生成证书:', e.message);
    return null;
  }
}

function isOpenSSLAvailable() {
  if (OPENSSL_PATH && OPENSSL_PATH !== 'openssl') {
    return fs.existsSync(OPENSSL_PATH);
  }
  try {
    require('child_process').execSync('openssl version', { stdio: 'pipe', timeout: 3000 });
    return true;
  } catch (e) {
    return false;
  }
}

function parseCertificateIPs(certPath) {
  try {
    if (!fs.existsSync(certPath)) return [];
    if (isOpenSSLAvailable()) {
      const output = require('child_process').execSync(
        `${OPENSSL_PATH} x509 -in "${certPath}" -noout -text`,
        { encoding: 'utf8', timeout: 5000, stdio: ['pipe', 'pipe', 'pipe'] }
      );
      const sanMatch = output.match(/X509v3 Subject Alternative Name:\s*\n\s*(.+)/);
      if (!sanMatch) return [];
      const sanLine = sanMatch[1];
      const ips = [];
      const ipMatches = sanLine.matchAll(/IP Address:([^,\s]+)/g);
      for (const m of ipMatches) {
        if (m[1] && m[1] !== '127.0.0.1') ips.push(m[1]);
      }
      return ips;
    }
    const pki = getForgePki();
    if (pki) {
      const cert = pki.certificateFromPem(fs.readFileSync(certPath, 'utf8'));
      const ext = cert.getExtension('subjectAltName');
      if (ext && Array.isArray(ext.altNames)) {
        return ext.altNames
          .filter(n => n.type === 7 && n.ip && n.ip !== '127.0.0.1')
          .map(n => n.ip);
      }
    }
    return [];
  } catch (e) {
    console.warn('[证书] 解析证书失败:', e.message);
    return [];
  }
}

function generateCertWithForge(certPath, keyPath) {
  const pki = getForgePki();
  if (!pki) return false;
  try {
    const currentIPs = getLocalIPAddresses();
    if (currentIPs.length === 0) currentIPs.push('127.0.0.1');
    const allIPs = [...new Set([...currentIPs, '127.0.0.1'])];
    const primaryIP = currentIPs[0];

    const keys = pki.rsa.generateKeyPair(2048);
    const cert = pki.createCertificate();
    cert.publicKey = keys.publicKey;
    cert.serialNumber = '01' + Date.now().toString(16);

    const now = new Date();
    cert.validity.notBefore = now;
    const notAfter = new Date(now);
    notAfter.setFullYear(notAfter.getFullYear() + 10);
    cert.validity.notAfter = notAfter;

    const attrs = [
      { name: 'commonName', value: primaryIP },
      { name: 'organizationName', value: 'TrainingSystem' },
      { name: 'countryName', value: 'CN' }
    ];
    cert.setSubject(attrs);
    cert.setIssuer(attrs);

    cert.setExtensions([
      { name: 'basicConstraints', cA: true },
      { name: 'keyUsage', keyCertSign: true, digitalSignature: true, keyEncipherment: true },
      { name: 'extKeyUsage', serverAuth: true },
      {
        name: 'subjectAltName',
        altNames: [
          ...allIPs.map(ip => ({ type: 7, ip })),
          { type: 2, value: 'localhost' }
        ]
      }
    ]);

    cert.sign(keys.privateKey, require('node-forge').md.sha256.create());

    fs.writeFileSync(certPath, pki.certificateToPem(cert));
    fs.writeFileSync(keyPath, pki.privateKeyToPem(keys.privateKey));
    console.log('[证书] ✅ 已通过 node-forge 生成新证书（不依赖 OpenSSL）:', certPath);
    return true;
  } catch (e) {
    console.error('[证书] node-forge 生成证书失败:', e.message);
    return false;
  }
}

function ensureCertificate() {
  const certPath = CONFIG.sslCert;
  const keyPath = CONFIG.sslKey;
  const certDir = path.dirname(certPath);

  const currentIPs = getLocalIPAddresses();
  if (currentIPs.length === 0) {
    console.warn('[证书] 未找到局域网IP，使用默认回退');
    currentIPs.push('127.0.0.1');
  }

  let needRegenerate = false;
  if (!fs.existsSync(certPath) || !fs.existsSync(keyPath)) {
    console.log('[证书] 证书文件不存在，需要生成');
    needRegenerate = true;
  } else {
    const certIPs = parseCertificateIPs(certPath);
    console.log('[证书] 当前证书IP:', certIPs.join(', ') || '(无)');
    console.log('[证书] 本机实际IP:', currentIPs.join(', '));

    const missingIPs = currentIPs.filter(ip => !certIPs.includes(ip));
    if (missingIPs.length > 0) {
      console.log('[证书] 以下IP未包含在证书中:', missingIPs.join(', '));
      needRegenerate = true;
    }
  }

  if (!needRegenerate) {
    console.log('[证书] 证书与当前网络环境匹配，无需更新');
    return true;
  }

  try {
    if (!fs.existsSync(certDir)) {
      fs.mkdirSync(certDir, { recursive: true });
    }

    const primaryIP = currentIPs[0];
    const allIPs = [...new Set([...currentIPs, '127.0.0.1'])];

    const sanEntries = [
      ...allIPs.map(ip => `IP:${ip}`),
      'DNS:localhost'
    ];
    const sanString = sanEntries.join(',');

    console.log('[证书] 正在生成新证书...');
    console.log('[证书] 包含IP:', allIPs.join(', '));

    if (!isOpenSSLAvailable()) {
      console.log('[证书] OpenSSL 不可用，使用 node-forge 生成证书...');
      return generateCertWithForge(certPath, keyPath);
    }

    const cmd = `"${OPENSSL_PATH}" req -x509 -newkey rsa:2048 -keyout "${keyPath}" -out "${certPath}" -days 3650 -nodes -subj "/CN=${primaryIP}/O=TrainingSystem/C=CN" -addext "subjectAltName=${sanString}"`;

    try {
      require('child_process').execSync(cmd, {
        stdio: 'pipe',
        timeout: 30000,
        env: { ...process.env, MSYS_NO_PATHCONV: '1' }
      });
    } catch (e) {
      console.error('[证书] OpenSSL 生成证书失败:', e.message);
      console.log('[证书] 回退使用 node-forge 生成证书...');
      return generateCertWithForge(certPath, keyPath);
    }

    console.log('[证书] 新证书已生成:', certPath);
    return true;
  } catch (e) {
    console.error('[证书] 生成证书失败:', e.message);
    console.error(`  "${OPENSSL_PATH}" req -x509 -newkey rsa:2048 -keyout "${keyPath}" -out "${certPath}" -days 3650 -nodes -subj "/CN=${currentIPs[0]}/O=TrainingSystem/C=CN" -addext "subjectAltName=IP:${currentIPs[0]},IP:127.0.0.1,DNS:localhost"`);
    return false;
  }
}

const subtitlesFile = path.join(CONFIG.dataDir, 'subtitles.json');
const trainingsFile = path.join(CONFIG.dataDir, 'trainings.json');

function readSubtitles() {
  try {
    if (!fs.existsSync(subtitlesFile)) {
      fs.writeFileSync(subtitlesFile, JSON.stringify({}, null, 2));
      return {};
    }
    return JSON.parse(fs.readFileSync(subtitlesFile, 'utf8'));
  } catch (error) {
    console.error('[字幕] 读取字幕数据失败:', error.message);
    return {};
  }
}

function writeSubtitles(data) {
  const dir = path.dirname(subtitlesFile);
  if (!fs.existsSync(dir)) {
    fs.mkdirSync(dir, { recursive: true });
  }
  fs.writeFileSync(subtitlesFile, JSON.stringify(data, null, 2));
}

function readTrainings() {
  try {
    if (!fs.existsSync(trainingsFile)) {
      return [];
    }
    return JSON.parse(fs.readFileSync(trainingsFile, 'utf8'));
  } catch (error) {
    console.error('[训练] 读取训练数据失败:', error.message);
    return [];
  }
}

function formatSubtitleTime(seconds, isSRT = true) {
  const total = Math.max(0, Number(seconds) || 0);
  const hrs = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = Math.floor(total % 60);
  const ms = Math.floor((total - Math.floor(total)) * 1000);
  const sep = isSRT ? ',' : '.';
  return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}${sep}${String(ms).padStart(3, '0')}`;
}

function sendJSON(res, data, statusCode = 200) {
  res.writeHead(statusCode, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify(data, null, 2));
}

function parseBody(req) {
  return new Promise((resolve, reject) => {
    let body = '';
    req.on('data', chunk => { body += chunk; });
    req.on('end', () => {
      try {
        resolve(JSON.parse(body));
      } catch (error) {
        reject(error);
      }
    });
    req.on('error', reject);
  });
}

function parseBinaryBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on('data', (chunk) => { chunks.push(chunk); });
    req.on('end', () => { resolve(Buffer.concat(chunks)); });
    req.on('error', reject);
  });
}

function serveStaticFile(res, filePath) {
  const ext = path.extname(filePath);
  const contentTypes = {
    '.html': 'text/html; charset=utf-8',
    '.css': 'text/css',
    '.js': 'application/javascript',
    '.json': 'application/json',
    '.png': 'image/png',
    '.jpg': 'image/jpeg',
    '.jpeg': 'image/jpeg',
    '.gif': 'image/gif',
    '.svg': 'image/svg+xml',
    '.ico': 'image/x-icon',
    '.woff': 'font/woff',
    '.woff2': 'font/woff2',
    '.ttf': 'font/ttf',
    '.eot': 'application/vnd.ms-fontobject',
    '.txt': 'text/plain',
    '.xml': 'application/xml'
  };

  if (fs.existsSync(filePath) && fs.statSync(filePath).isDirectory()) {
    const indexFile = path.join(filePath, 'index.html');
    if (fs.existsSync(indexFile)) {
      filePath = indexFile;
    }
  }

  fs.readFile(filePath, (err, data) => {
    if (err) {
      console.error(`文件不存在：${filePath}`);
      res.writeHead(404, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end('<h1>404 - 文件不存在</h1>');
      return;
    }

    const contentType = contentTypes[ext] || 'application/octet-stream';
    const headers = {
      'Content-Type': contentType,
      'Cache-Control': 'no-store, no-cache, must-revalidate, proxy-revalidate',
      'Pragma': 'no-cache',
      'Expires': '0',
      'Surrogate-Control': 'no-store'
    };
    res.writeHead(200, headers);
    res.end(data);
  });
}

module.exports = {
  OPENSSL_PATH,
  getLocalIP,
  getLocalIPAddresses,
  fixIceCandidateLines,
  checkZlmAvailable,
  findFfmpegPath,
  ensureFfmpegInPath,
  checkFfmpegAvailable,
  getForgePki,
  isOpenSSLAvailable,
  parseCertificateIPs,
  generateCertWithForge,
  ensureCertificate,
  readSubtitles,
  writeSubtitles,
  readTrainings,
  formatSubtitleTime,
  sendJSON,
  parseBody,
  parseBinaryBody,
  serveStaticFile,
};
