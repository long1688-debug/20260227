const path = require('path');
const crypto = require('crypto');
const netConfigLoader = require('../utils/config-loader');

const NET_CONFIG = netConfigLoader.loadConfig();
const PUBLIC_HOST = NET_CONFIG.server.public_host || NET_CONFIG.host_ip;

const CONFIG = {
  httpPort: process.env.HTTP_PORT || NET_CONFIG.server.http_port || 8080,
  httpsPort: process.env.HTTPS_PORT || NET_CONFIG.server.https_port || 8443,
  wsPort: process.env.WS_PORT || NET_CONFIG.server.ws_port || 8082,
  publicHost: PUBLIC_HOST,
  dataDir: process.env.DATA_DIR || path.join(__dirname, '..', 'data'),
  secretKey: process.env.SECRET_KEY || 'your-secret-key-2024',
  sessionTimeout: 24 * 60 * 60 * 1000,
  zlmHost: process.env.ZLM_HOST || NET_CONFIG.zlmediakit.host || '127.0.0.1',
  zlmHttpPort: parseInt(process.env.ZLM_HTTP_PORT || NET_CONFIG.zlmediakit.http_port || '801'),
  zlmSecret: process.env.ZLM_SECRET || NET_CONFIG.zlmediakit.api_secret || '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3',
  sslCert: process.env.SSL_CERT || path.join(__dirname, '..', 'certs', 'cert.pem'),
  sslKey: process.env.SSL_KEY || path.join(__dirname, '..', 'certs', 'key.pem'),
};

let currentLiveBroadcast = null;
let currentLiveStream = null;

let examSession = {
  loginAllowed: false,
  running: false,
  title: '',
  subject: '',
  durationMinutes: 0,
  maxParticipants: 0,
  sop: null,
  enrolledStudents: [],
  loggedIn: new Map()
};

const castSessions = new Map();
const castStreams = new Map();
const webrtcClients = new Map();
const webrtcMeetings = new Map();

let _wsServer = null;
let _httpsServer = null;

function setWsServer(s) { _wsServer = s; }
function getWsServer() { return _wsServer; }
function setHttpsServer(s) { _httpsServer = s; }
function getHttpsServer() { return _httpsServer; }

function examPublicSnapshot() {
  const participants = Array.from(examSession.loggedIn.values()).map((p) => ({
    studentNo: p.studentNo,
    name: p.name,
    gender: p.gender,
    className: p.className,
    loggedInAt: p.loggedInAt,
    submitted: p.submitted,
    score: p.score
  }));
  return {
    loginAllowed: examSession.loginAllowed,
    running: examSession.running,
    title: examSession.title,
    subject: examSession.subject,
    durationMinutes: examSession.durationMinutes,
    maxParticipants: examSession.maxParticipants,
    enrolledCount: examSession.enrolledStudents.length,
    participants,
    sop: examSession.sop
  };
}

function broadcastExamEvent(type, extra = {}) {
  if (_wsServer && typeof _wsServer.broadcast === 'function') {
    _wsServer.broadcast({ type, ...extra, timestamp: Date.now() });
  }
}

function broadcastCastEvent(eventType, data) {
  if (!_wsServer) return;
  _wsServer.broadcast({ type: eventType, ...data, timestamp: Date.now() });
}

module.exports = {
  CONFIG,
  currentLiveBroadcast,
  setCurrentLiveBroadcast: (v) => { currentLiveBroadcast = v; },
  getCurrentLiveBroadcast: () => currentLiveBroadcast,
  currentLiveStream,
  setCurrentLiveStream: (v) => { currentLiveStream = v; },
  getCurrentLiveStream: () => currentLiveStream,
  examSession,
  castSessions,
  castStreams,
  webrtcClients,
  webrtcMeetings,
  setWsServer,
  getWsServer,
  setHttpsServer,
  getHttpsServer,
  examPublicSnapshot,
  broadcastExamEvent,
  broadcastCastEvent,
};
