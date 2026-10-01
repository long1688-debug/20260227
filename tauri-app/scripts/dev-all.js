/**
 * dev-all.js - 按需启动全栈开发环境（ZLMediaKit + Server + License + Vite + Tauri）
 *
 * 流程：
 * 1. 交互式选择要启动的 Tauri 窗口（教师端/学生端/服务端/授权管理/接收端）
 *    也支持命令行参数 --windows 1,3 跳过交互
 * 2. 启动 ZLMediaKit 流媒体服务 (port 801)
 * 3. 启动后端 Server（port 8080）
 * 4. 启动许可证管理服务（port 8083）
 * 5. 启动前端 Vite dev server（port 5182）
 * 6. 等待 Vite dev server 就绪
 * 7. 编译启动选中的 Tauri 窗口
 *
 * Ctrl+C 统一退出所有进程
 */

import { spawn, execSync } from 'node:child_process'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import http from 'node:http'
import readline from 'node:readline'
import net from 'node:net'
import { createWriteStream, mkdirSync } from 'node:fs'
import { networkInterfaces } from 'node:os'
import { createRequire } from 'node:module'

const __dirname = dirname(fileURLToPath(import.meta.url))

// ── 从全局 INI 加载网络配置 ──────────────────────────
// 优先级：环境变量 > config/network.ini > 硬编码默认值
// 修改 INI 后重启 dev-all 即可生效，无需改脚本
const require = createRequire(import.meta.url)
const netConfig = require('../../server/utils/config-loader')
const NET_CFG = netConfig.loadConfig()

// ── 日志配置：将所有子进程 stdout/stderr 持久化到文件 ──
const LOG_DIR = resolve(
  process.env.LOCALAPPDATA || resolve(__dirname, '..', 'logs'),
  'training-teaching-system',
  'logs'
)
mkdirSync(LOG_DIR, { recursive: true })
const LOG_TIMESTAMP = new Date().toISOString().replace(/[:T]/g, '-').slice(0, 19)
const LOG_FILE = resolve(LOG_DIR, `dev-all-${LOG_TIMESTAMP}.log`)
const logStream = createWriteStream(LOG_FILE, { flags: 'a' })

function writeLog(label, stream, text) {
  const ts = new Date().toISOString().replace('T', ' ').slice(0, 19)
  text.toString().split(/\r?\n/).forEach(line => {
    if (line.trim()) {
      logStream.write(`[${ts}] [${stream}] [${label}] ${line}\n`)
    }
  })
}

// ── 配置（从全局 INI 读取，环境变量可覆盖）─────────────────────────
const VITE_PORT = Number(process.env.VITE_PORT || NET_CFG.frontend.vite_port || 5182)
const VITE_HOST = NET_CFG.frontend.vite_host || '127.0.0.1'
const VITE_READY_TIMEOUT = 300000  // 等待 Vite 就绪的超时（毫秒）— 冷启动预构建大依赖可能需要数分钟
const SERVER_PORT = Number(process.env.HTTP_PORT || NET_CFG.server.http_port || 8080)           // 后端服务器 HTTP 端口
const SERVER_HTTPS_PORT = Number(process.env.HTTPS_PORT || NET_CFG.server.https_port || 8443) // 后端服务器 HTTPS 端口（手机投屏 WebSocket）
const LICENSE_PORT = Number(process.env.LICENSE_PORT || NET_CFG.license.port || 8083)          // 许可证管理服务器端口

// 获取本机局域网 IPv4 地址（优先 INI 配置，其次自动探测）
const LOCAL_IP = netConfig.getPublicHost() || netConfig.getLocalIP() || '127.0.0.1'

// ZLMediaKit 配置
const ZLM_PORT = Number(process.env.ZLM_HTTP_PORT || NET_CFG.zlmediakit.http_port || 801)
const ZLM_DIR = resolve(__dirname, '..', '..', 'ZLMediaKit-master', 'release', 'windows', 'Debug')
const ZLM_EXE = resolve(ZLM_DIR, 'MediaServer_new.exe')
const ZLM_READY_TIMEOUT = 20000  // 等待 ZLMediaKit 就绪的超时（20秒）
const ZLM_SECRET = NET_CFG.zlmediakit.api_secret || '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3'

// GStreamer 路径（bin + lib/libproxy，确保 pxbackend-1.0.dll 等传递依赖能被找到）
const GST_BIN = 'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin'
const GST_LIBPROXY = 'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\libproxy'
const GST_PATH = `${GST_BIN};${GST_LIBPROXY}`

// 需要加入 PATH 的额外目录（确保 openssl 等 MSYS 工具在 cmd 环境下可用）
const EXTRA_PATH_DIRS = [
  'C:\\Users\\15719\\AppData\\Roaming\\qianfan-desktop-app\\lightsandbox\\git\\mingw64\\bin',
].filter(Boolean)
const EXTRA_PATH = EXTRA_PATH_DIRS.join(';')

// 组合最终 PATH 前缀：GStreamer + 额外目录
const PATH_PREFIX = `${GST_PATH};${EXTRA_PATH}`

// dev 模式下所有窗口共享同一个 mainBinaryName，只编译一次 Rust 二进制
// 通过 main.rs 的命令行参数区分窗口路由（--student / --server / --license）
const TEACHER_CONFIG_REL = 'src-tauri\\tauri.teacher.dev.conf.json'
const STUDENT_CONFIG_REL = 'src-tauri\\tauri.student.dev.conf.json'
const SERVER_CONFIG_REL = 'src-tauri\\tauri.server.dev.conf.json'
const LICENSE_CONFIG_REL = 'src-tauri\\tauri.license.dev.conf.json'
const RECEIVER_CONFIG_REL = 'src-tauri\\tauri.receiver.dev.conf.json'

// ── Tauri 窗口定义 ──
// dev 模式下所有窗口共用 mainBinaryName = training-teaching-system
// 区分窗口靠 main.rs 解析命令行参数（--student / --server / --license / --receiver）
const TAURI_APPS = [
  {
    name: 'Teacher',
    label: '教师端',
    config: TEACHER_CONFIG_REL,
    colorCode: '32',  // green
    // 教师端是默认模式，不需要额外参数
    args: '',
    extraEnv: {},
  },
  {
    name: 'Student',
    label: '学生端',
    config: STUDENT_CONFIG_REL,
    colorCode: '36',  // cyan
    // Windows 下命令行参数传递有坑，改用环境变量 TAURI_APP_MODE 区分窗口
    args: '',
    extraEnv: { TAURI_APP_MODE: 'student' },
  },
  {
    name: 'ServerUI',
    label: '服务端',
    config: SERVER_CONFIG_REL,
    colorCode: '34',  // blue
    args: '',
    extraEnv: { TAURI_APP_MODE: 'server' },
  },
  {
    name: 'License',
    label: '授权管理',
    config: LICENSE_CONFIG_REL,
    colorCode: '35',  // magenta
    args: '',
    extraEnv: { TAURI_APP_MODE: 'license' },
  },
  {
    name: 'Receiver',
    label: '接收端',
    config: RECEIVER_CONFIG_REL,
    colorCode: '33',  // yellow
    args: '',  // 使用环境变量 TAURI_APP_MODE 区分模式，避免 Windows 命令行参数传递问题
    extraEnv: { TAURI_APP_MODE: 'receiver' },
  },
]

// ── 视频管理系统配置 ──
const VIDEO_MGMT_DIR = resolve(__dirname, '..', '..', 'video-management-system')
const VIDEO_MGMT_CLIENT_DIR = resolve(VIDEO_MGMT_DIR, 'client')
const VIDEO_MGMT_SERVER_DIR = resolve(VIDEO_MGMT_DIR, 'server')
const VIDEO_MGMT_SERVER_PORT = 3000

// ── 辅助函数 ──────────────────────────────────────────

/** 检测端口是否被占用（用 TCP 探测；Windows 上 listen 探测因 SO_REUSEADDR 会误判"空闲"） */
function isPortInUse(port) {
  return tcpProbe(port)
}

/** 使用 netstat 获取占用指定端口的所有 PID（LISTENING + ESTABLISHED 等） */
async function getPortPids(port) {
  return new Promise(resolve => {
    const proc = spawn('cmd', ['/c', `netstat -ano | findstr :${port}`], {
      stdio: 'pipe',
      windowsHide: true,
    })
    let output = ''
    proc.stdout.on('data', d => { output += d.toString() })
    proc.on('exit', () => {
      const pids = new Set()
      const want = String(port)
      const lines = output.split(/\r?\n/)
      for (const line of lines) {
        // findstr 是子串匹配，:801 会连 :8010、:1801 甚至临时端口一起命中。
        // 必须按列解析 netstat（proto 本地地址 外部地址 状态 PID），
        // 只认「状态为 LISTENING 且本地端口恰好等于目标端口」的行。
        // 否则会误杀无关进程（实测误杀到 svchost，甚至连带杀掉本脚本自己）。
        const trimmed = line.trim()
        if (!trimmed) continue
        const parts = trimmed.split(/\s+/)
        if (parts.length < 5) continue
        const localPort = parts[1].split(':').pop()
        const state = parts[3]
        const pid = parts[parts.length - 1]
        if (localPort !== want) continue
        if (!/^LISTENING$/i.test(state)) continue
        if (pid && /^\d+$/.test(pid) && pid !== '0') {
          pids.add(pid)
        }
      }
      resolve([...pids])
    })
    proc.on('error', () => resolve([]))
  })
}

/** 杀掉指定 PID 及其整个进程树（/T = 级联杀子进程） */
function killPid(pid) {
  return new Promise(resolve => {
    const proc = spawn('taskkill', ['/PID', pid, '/T', '/F'], {
      stdio: 'pipe',
      windowsHide: true,
    })
    proc.on('exit', () => resolve())
    proc.on('error', () => resolve())
  })
}

/** 在 Windows 上强制释放指定端口 */
async function killPortProcess(port) {
  const pids = await getPortPids(port)
  if (pids.length === 0) return
  console.log(`[dev-all] 发现端口 ${port} 被以下进程占用: ${pids.join(', ')}，正在终止进程树...`)
  for (const pid of pids) {
    await killPid(pid)
  }
  // 等待系统释放端口（进程树终止需要更长时间）
  await new Promise(r => setTimeout(r, 2500))
}

/**
 * 确保端口可用，最多重试 maxRetries 次
 * 返回 true 表示端口已释放，false 表示无法释放
 */
async function ensurePortFree(port, maxRetries = 5) {
  for (let i = 0; i < maxRetries; i++) {
    if (!(await isPortInUse(port))) {
      return true
    }
    console.log(`[dev-all] 端口 ${port} 被占用 (第${i + 1}次尝试释放)...`)
    await killPortProcess(port)
  }
  return !(await isPortInUse(port))
}

/** TCP socket 探测（比 HTTP 更快更可靠，不受 Windows loopback 防火墙影响） */
function tcpProbe(port, hostname = '127.0.0.1') {
  return new Promise(resolve => {
    const sock = new net.Socket()
    sock.setTimeout(3000)
    sock.on('connect', () => { sock.destroy(); resolve(true) })
    sock.on('error', () => resolve(false))
    sock.on('timeout', () => { sock.destroy(); resolve(false) })
    sock.connect(port, hostname)
  })
}

/** 检测 Vite dev server 是否已就绪（HTTP + TCP 三重探测）
 *  @param {number} [port=VITE_PORT] - 探测端口（Vite 可能因 strictPort:false 换端口）
 *  同时尝试 HTTP 127.0.0.1、HTTP localhost、TCP 127.0.0.1，任一成功即视为就绪
 *  @returns {Promise<{ready: boolean, port: number}>} - 返回就绪状态和实际端口
 */
function isViteReady(port = VITE_PORT) {
  const probePort = async (targetPort) => {
    const httpProbe = (hostname) => new Promise(resolve => {
      const req = http.request(
        { hostname, port: targetPort, path: '/', method: 'GET', timeout: 3000 },
        res => {
          res.resume()
          resolve(res.statusCode === 200 || res.statusCode === 304)
        }
      )
      req.on('error', () => resolve(false))
      req.on('timeout', () => { req.destroy(); resolve(false) })
      req.end()
    })
    const [httpLocalhost, http127, tcp] = await Promise.all([
      httpProbe('127.0.0.1'),
      httpProbe('localhost'),
      tcpProbe(targetPort)
    ])
    return httpLocalhost || http127 || tcp
  }

  if (port > 0) {
    return probePort(port).then(ready => ({ ready, port }))
  }

  const scanPorts = []
  for (let i = 0; i <= 10; i++) {
    scanPorts.push(VITE_PORT + i)
    if (VITE_PORT - i > 1000) scanPorts.push(VITE_PORT - i)
  }
  return Promise.any(scanPorts.map(async p => {
    const ready = await probePort(p)
    if (ready) return { ready: true, port: p }
    throw new Error(`port ${p} not ready`)
  })).catch(() => ({ ready: false, port: 0 }))
}

/**
 * 等待 ZLMediaKit 就绪（通过 HTTP API 探测）
 * @param {ChildProcess} zlmProc - ZLMediaKit 子进程
 * @returns {Promise<boolean>} - true 表示就绪，false 表示超时或失败
 */
async function waitForZlmReady(zlmProc) {
  const start = Date.now()
  process.stdout.write(`[dev-all] 等待 ZLMediaKit 就绪 (http://${LOCAL_IP}:${ZLM_PORT}) `)

  let lastElapsed = 0
  while (Date.now() - start < ZLM_READY_TIMEOUT) {
    // 检查进程是否异常退出
    if (zlmProc.exitCode !== null) {
      console.log('\n[dev-all] ZLMediaKit 进程异常退出 (code=' + zlmProc.exitCode + ')')
      return false
    }

    const apiUrl = `http://127.0.0.1:${ZLM_PORT}/index/api/version?secret=${ZLM_SECRET}`
    try {
      const apiOk = await new Promise((resolve, reject) => {
        const req = http.request(apiUrl, { timeout: 3000 }, res => {
          let data = ''
          res.on('data', d => { data += d.toString() })
          res.on('end', () => {
            try {
              const json = JSON.parse(data)
              resolve(json.code === 0)
            } catch { resolve(false) }
          })
        })
        req.on('error', () => resolve(false))
        req.on('timeout', () => { req.destroy(); resolve(false) })
        req.end()
      })
      if (apiOk) {
        const elapsed = ((Date.now() - start) / 1000).toFixed(1)
        console.log(` OK (${elapsed}s)`)
        return true
      }
    } catch { /* ignore */ }

    const elapsed = Math.floor((Date.now() - start) / 1000)
    if (elapsed - lastElapsed >= 4) {
      process.stdout.write(` [${elapsed}s]`)
      lastElapsed = elapsed
    } else {
      process.stdout.write('.')
    }
    await new Promise(r => setTimeout(r, 500))
  }

  console.log(` TIMEOUT (${ZLM_READY_TIMEOUT / 1000}s)`)
  return false
}

/**
 * 预热 Vite 依赖预构建缓存
 * 如果 node_modules/.vite/deps 目录不存在或为空，先执行一次 vite optimize
 * 避免在 Vite dev server 启动时才触发大依赖预构建导致超时
 */
async function warmViteCache() {
  const { existsSync, readdirSync } = await import('node:fs')
  const depsDir = resolve(__dirname, '..', 'node_modules', '.vite', 'deps')
  const needsWarm = !existsSync(depsDir) ||
    (existsSync(depsDir) && readdirSync(depsDir).filter(f => f.endsWith('.js')).length === 0)

  if (!needsWarm) return

  console.log('[dev-all] Vite 依赖缓存缺失，正在预热依赖...')
  return new Promise((resolve) => {
    const proc = spawnCmd('npx vite optimize', 'Vite-Preheat', '35')
    const timer = setTimeout(() => {
      console.log('[dev-all] 预热超时(120s)，继续启动（可能较慢）...')
      killProcessTree(proc, 'Vite-Preheat')
      resolve()
    }, 120000)
    proc.on('exit', code => {
      clearTimeout(timer)
      if (code === 0) {
        console.log('[dev-all] 依赖预热完成')
      } else {
        console.log(`[dev-all] 预热退出 (code=${code})，继续启动...`)
      }
      resolve()
    })
  })
}

/**
 * 等待 Vite dev server 就绪（双重检测：stdout 信号 + HTTP 验证）
 * @param {ChildProcess} viteProc - Vite 子进程，用于监听 stdout
 */
async function waitForVite(viteProc) {
  const start = Date.now()
  let viteSignaledReady = false
  let vitePort = VITE_PORT  // Vite 可能因 strictPort:false 而换端口
  let viteError = null

  // 记录 stdout 信号到达时间，用于宽限期判断
  let signalTime = null
  const HTTP_GRACE_PERIOD = 15000  // stdout 信号后给 HTTP 确认 15 秒宽限期

  // 监听 Vite stdout，捕获 "ready in" 信号和实际端口
  // Vite 输出形如: "Local:   http://localhost:5182/"  +  "ready in 1.23s"
  // 注意：stdout 数据可能被拆分成多个 chunk，需累积后再匹配
  let stdoutBuf = ''
  const onData = (d) => {
    stdoutBuf += d.toString()
    // 保留最近 2000 字符用于匹配（防止跨 chunk 丢失 "ready in" 信号）
    if (stdoutBuf.length > 2000) stdoutBuf = stdoutBuf.slice(-2000)
    // 检测端口占用切换：Vite 输出 "Port 5182 is in use, trying another one..."
    const inUseMatch = stdoutBuf.match(/Port (\d+) is in use/)
    if (inUseMatch) {
      const oldPort = parseInt(inUseMatch[1], 10)
      if (oldPort === vitePort) {
        console.log(`\n[dev-all] 端口 ${oldPort} 被占用，Vite 正在切换端口...`)
        vitePort = 0
      }
    }
    // 捕获 Vite 报告的端口（可能不同于配置的端口）
    const portMatch = stdoutBuf.match(/Local:\s+https?:\/\/[^:]+:(\d+)/)
    if (portMatch) {
      const detected = parseInt(portMatch[1], 10)
      if (detected !== vitePort) {
        console.log(`\n[dev-all] Vite 实际端口: ${detected}（配置为 ${VITE_PORT}）`)
        vitePort = detected
      }
    }
    // 捕获 "ready in Xs" 信号（或 "ready in X ms"）
    if (/ready in \d/.test(stdoutBuf)) {
      viteSignaledReady = true
      signalTime = signalTime || Date.now()
    }
    // 捕获致命错误，提前中止
    if (/EADDRINUSE|error.*port|Cannot find module|failed to start/i.test(stdoutBuf)) {
      viteError = stdoutBuf.trim()
    }
  }
  viteProc.stdout?.on('data', onData)
  viteProc.stderr?.on('data', onData)

  process.stdout.write(`[dev-all] 等待 Vite dev server 就绪 (http://${LOCAL_IP}:${VITE_PORT}) `)

  // 轮询检测
  let lastElapsed = 0
  while (Date.now() - start < VITE_READY_TIMEOUT) {
    // 提前中止：Vite 报告了致命错误
    if (viteError) {
      console.log(`\n[dev-all] Vite 报告错误: ${viteError}`)
      return false
    }

    // 主检测：stdout 信号（最快，Vite 打印 "ready" 时 HTTP 服务已可用）
    if (viteSignaledReady) {
      // 信号到达后，再做 HTTP 确认（使用实际端口，双地址探测）
      const probeResult = await isViteReady(vitePort)
      if (probeResult.ready) {
        if (probeResult.port !== vitePort && probeResult.port > 0) {
          vitePort = probeResult.port
          console.log(`\n[dev-all] Vite 实际端口: ${vitePort}（配置为 ${VITE_PORT}）`)
        }
        const elapsed = ((Date.now() - start) / 1000).toFixed(1)
        console.log(` OK (${elapsed}s)`)
        return true
      }
      // stdout 说 ready 但 HTTP 还连不上，给 15 秒宽限期
      // 宽限期过后仍连不上则信任 stdout 信号直接通过（Windows 上 loopback 可能被防火墙/杀软阻断）
      if (signalTime && Date.now() - signalTime > HTTP_GRACE_PERIOD) {
        const elapsed = ((Date.now() - start) / 1000).toFixed(1)
        console.log(` OK (${elapsed}s, trusted stdout — HTTP probe failed on ${vitePort})`)
        return true
      }
    }

    // 备用检测：纯 HTTP 轮询（兜底 stdout 被缓冲的情况）
    const httpProbeResult = await isViteReady(vitePort)
    if (!viteSignaledReady && httpProbeResult.ready) {
      if (httpProbeResult.port !== vitePort && httpProbeResult.port > 0) {
        vitePort = httpProbeResult.port
        console.log(`\n[dev-all] Vite 实际端口: ${vitePort}（配置为 ${VITE_PORT}）`)
      }
      const elapsed = ((Date.now() - start) / 1000).toFixed(1)
      console.log(` OK (${elapsed}s, HTTP)`)
      return true
    }

    // 每 10 秒打印一次已等待时间
    const elapsed = Math.floor((Date.now() - start) / 1000)
    if (elapsed - lastElapsed >= 10) {
      process.stdout.write(` [${elapsed}s]`)
      lastElapsed = elapsed
    } else {
      process.stdout.write('.')
    }
    await new Promise(r => setTimeout(r, 2000))
  }

  console.log(` TIMEOUT (${VITE_READY_TIMEOUT / 1000}s)`)
  console.log(`[dev-all] Vite 最后输出: ${stdoutBuf.trim()}`)
  return false
}

/**
 * 在 Windows 上 spawn 一个 cmd 子进程
 * GStreamer PATH 通过 env 选项注入，避免命令行引号嵌套问题
 * extraEnv 可追加额外的环境变量（如 CARGO_TARGET_DIR）
 */
function spawnCmd(command, label, colorCode, extraEnv = {}) {
  const proc = spawn('cmd', ['/c', command], {
    stdio: 'pipe',
    shell: false,
    windowsHide: false,
    env: {
      ...process.env,
      PATH: `${PATH_PREFIX};${process.env.PATH}`,
      // 抑制 GIO 代理模块加载警告（giolibproxy.dll 依赖 pxbackend-1.0.dll，后者在 lib/libproxy 下）
      GIO_EXTRA_MODULES: '',
      GIO_USE_VFS: 'local',
      ...extraEnv,
    },
  })

  const prefix = `\x1b[${colorCode}m[${label}]\x1b[0m `
  proc.stdout?.on('data', d => {
    process.stdout.write(`${prefix}${d}`)
    writeLog(label, 'stdout', d)
  })
  proc.stderr?.on('data', d => {
    process.stderr.write(`${prefix}${d}`)
    writeLog(label, 'stderr', d)
  })

  proc.on('exit', code => {
    const msg = `[dev-all] ${label} 进程退出 (code=${code})`
    console.log(`\n${msg}`)
    logStream.write(`[${new Date().toISOString().replace('T', ' ').slice(0, 19)}] [event] [${label}] ${msg}\n`)
  })

  return proc
}

/** Windows 上同步强制杀死进程树（确保退出时不留残留） */
function killProcessTreeSync(proc, name) {
  try {
    if (proc.pid && !proc.killed) {
      execSync(`taskkill /PID ${proc.pid} /T /F`, { stdio: 'ignore', windowsHide: true })
    }
  } catch {
    try { proc.kill() } catch { /* ignore */ }
  }
}

/** Windows 上异步强制杀死进程树 */
function killProcessTree(proc, name) {
  try {
    if (proc.pid && !proc.killed) {
      spawn('taskkill', ['/PID', String(proc.pid), '/T', '/F'], { stdio: 'ignore' })
    }
  } catch {
    try { proc.kill() } catch { /* ignore */ }
  }
}

// ── 交互式窗口选择 ──────────────────────────────────────

/**
 * 解析 --windows 命令行参数（如 --windows 1,3）
 * 返回选中的索引数组（1-based），未提供时返回 null
 */
function parseWindowsArg() {
  const args = process.argv.slice(2)
  const idx = args.indexOf('--windows')
  if (idx === -1) return null
  const val = args[idx + 1]
  if (!val) return null
  const nums = val.split(',').map(s => parseInt(s.trim(), 10)).filter(n => n >= 1 && n <= TAURI_APPS.length)
  return nums.length > 0 ? nums : null
}

/**
 * 交互式选择要启动的 Tauri 窗口
 * 返回选中的 app 对象数组
 */
async function promptWindowSelection() {
  // 优先检查命令行参数
  const cliSelection = parseWindowsArg()
  if (cliSelection) {
    const selected = cliSelection
      .map(i => TAURI_APPS[i - 1])
      .filter(Boolean)
    console.log(`[dev-all] 通过命令行参数选择启动: ${selected.map(a => a.label).join(', ')}`)
    return { tauriApps: selected, videoMgmt: false }
  }

  const rl = readline.createInterface({ input: process.stdin, output: process.stdout })

  const ask = () => new Promise(resolveAnswer => {
    console.log()
    console.log('  请选择要启动的窗口（多选逗号分隔，回车=全部）：')
    TAURI_APPS.forEach((app, i) => {
      console.log(`    ${i + 1}. ${app.label} (${app.name})`)
    })
    console.log(`    ${TAURI_APPS.length + 1}. 视频管理系统 (VideoMgmt)`)
    rl.question('  > ', answer => {
      resolveAnswer(answer.trim())
    })
  })

  try {
    while (true) {
      const answer = await ask()

      // 空输入 → 全部
      if (!answer) {
        console.log(`[dev-all] 启动全部 ${TAURI_APPS.length} 个窗口 + 视频管理系统`)
        return { tauriApps: [...TAURI_APPS], videoMgmt: true }
      }

      const nums = answer.split(/[,，\s]+/)
        .map(s => parseInt(s.trim(), 10))
        .filter(n => !isNaN(n))

      if (nums.length === 0) {
        console.log('  ⚠ 输入无效，请输入数字，如 1 或 1,3')
        continue
      }

      const invalid = nums.filter(n => n < 1 || n > TAURI_APPS.length + 1)
      if (invalid.length > 0) {
        console.log(`  ⚠ 无效选项: ${invalid.join(', ')}，请输入 1~${TAURI_APPS.length + 1}`)
        continue
      }

      // 去重
      const unique = [...new Set(nums)]

      // 检查是否选择了视频管理系统（选项 6）
      const videoMgmtSelected = unique.includes(TAURI_APPS.length + 1)

      // 过滤出 Tauri 应用选项（排除视频管理系统）
      const tauriNums = unique.filter(n => n <= TAURI_APPS.length)
      const selectedTauriApps = tauriNums.map(i => TAURI_APPS[i - 1])

      const labels = [
        ...selectedTauriApps.map(a => a.label),
        ...(videoMgmtSelected ? ['视频管理系统'] : [])
      ]
      console.log(`[dev-all] 已选择: ${labels.join(', ')}`)
      return { tauriApps: selectedTauriApps, videoMgmt: videoMgmtSelected }
    }
  } finally {
    rl.close()
  }
}

// 检测 ZLMediaKit 所需的 OpenSSL DLL 是否存在于 exe 同级目录，不存在则从已知系统位置复制
async function ensureZlmDependencies() {
  const { existsSync, copyFileSync } = await import('node:fs')
  const deps = ['libcrypto-1_1-x64.dll', 'libssl-1_1-x64.dll']
  const missing = deps.filter(d => !existsSync(resolve(ZLM_DIR, d)))
  if (missing.length === 0) return true

  console.log(`[dev-all] ZLMediaKit 缺少依赖: ${missing.join(', ')}，尝试自动复制...`)

  // 常见系统路径候选
  const candidates = [
    'C:\\Program Files\\Oray\\AweSun\\flutter',
    'C:\\Program Files\\Tencent\\QQNT\\versions',
    'C:\\Users\\15719\\AppData\\Local\\Programs\\Python\\Python311\\Lib\\site-packages\\PyQt5\\Qt5\\bin',
  ]
  let found = 0
  for (const dep of missing) {
    for (const dir of candidates) {
      const src = resolve(dir, dep)
      if (existsSync(src)) {
        try {
          copyFileSync(src, resolve(ZLM_DIR, dep))
          console.log(`[dev-all] 已复制 ${dep} 到 ${ZLM_DIR}`)
          found++
          break
        } catch (err) {
          console.error(`[dev-all] 复制 ${dep} 失败: ${err.message}`)
        }
      }
    }
  }

  const stillMissing = deps.filter(d => !existsSync(resolve(ZLM_DIR, d)))
  if (stillMissing.length > 0) {
    console.error(`[dev-all] 仍缺少依赖: ${stillMissing.join(', ')}`)
    console.error(`[dev-all] 请安装 OpenSSL 1.1.x 或手动复制以下文件到 ${ZLM_DIR}:`)
    console.error('        - libcrypto-1_1-x64.dll')
    console.error('        - libssl-1_1-x64.dll')
    return false
  }
  return true
}

// ── 主流程 ────────────────────────────────────────────

async function main() {
  console.log('========================================')
  console.log('  实训教学系统 - 全栈开发模式（按需启动）')
  console.log('  1. ZLMediaKit 流媒体 (port 801)')
  console.log('  2. 后端服务器 (port 8080)')
  console.log('  3. 许可证管理服务 (port 8083)')
  console.log('  4. Vite dev server (port 5182)')
  console.log('  5. 按需选择 Tauri 窗口编译启动')
  console.log('========================================')
  console.log()

  // ── Step 0: 清理所有残留端口占用（最先执行） ──
  console.log('[dev-all] 检查并清理残留端口占用...')
  const portsToCheck = [ZLM_PORT, VITE_PORT, SERVER_PORT, SERVER_HTTPS_PORT, LICENSE_PORT, VIDEO_MGMT_SERVER_PORT]
  for (const port of portsToCheck) {
    if (await isPortInUse(port)) {
      const freed = await ensurePortFree(port)
      if (!freed) {
        console.error(`[dev-all] 无法释放端口 ${port}，请手动关闭占用进程后重试`)
        process.exit(1)
      }
      console.log(`[dev-all] 端口 ${port} 已释放`)
    }
  }
  console.log('[dev-all] 端口检查完成，所有端口可用')
  console.log()

  // ── Step 1: 交互式选择要启动的窗口 ──
  const selection = await promptWindowSelection()
  const selectedApps = selection.tauriApps
  const videoMgmtEnabled = selection.videoMgmt
  console.log()

  // ── Step 1.5: 启动 ZLMediaKit（在 Server 之前启动，避免 Server 启动时 ZLM 未就绪） ──
  console.log('[dev-all] 启动 ZLMediaKit 流媒体服务...')

  // 确保 ZLMediaKit 依赖 DLL 存在
  const depsOk = await ensureZlmDependencies()
  if (!depsOk) {
    console.error('[dev-all] ZLMediaKit 依赖缺失，中止启动')
    process.exit(1)
  }

  // 检查 ZLMediaKit 是否已在运行
  const zlmAlreadyRunning = await tcpProbe(ZLM_PORT)
  let zlmProc = null
  if (zlmAlreadyRunning) {
    console.log(`[dev-all] ZLMediaKit 已在运行 (port ${ZLM_PORT})，跳过启动`)
  } else {
    // 检查 MediaServer_new.exe 是否存在
    const { existsSync } = await import('node:fs')
    if (!existsSync(ZLM_EXE)) {
      console.error(`[dev-all] ZLMediaKit 未找到: ${ZLM_EXE}`)
      console.error('[dev-all] 请确认 MediaServer_new.exe 已编译完成')
    } else {
      // 启动 MediaServer_new.exe，工作目录设为 exe 所在目录（便于读取 config.ini）
      zlmProc = spawn(ZLM_EXE, [], {
        cwd: ZLM_DIR,
        stdio: 'pipe',
        shell: false,
        windowsHide: false,
      })

      const zlmPrefix = '\x1b[33m[ZLM]\x1b[0m '
      zlmProc.stdout?.on('data', d => {
        process.stdout.write(`${zlmPrefix}${d}`)
        writeLog('ZLM', 'stdout', d)
      })
      zlmProc.stderr?.on('data', d => {
        process.stderr.write(`${zlmPrefix}${d}`)
        writeLog('ZLM', 'stderr', d)
      })
      zlmProc.on('exit', code => {
        const msg = `[dev-all] ZLM 进程退出 (code=${code})`
        console.log(`\n${msg}`)
        logStream.write(`[${new Date().toISOString().replace('T', ' ').slice(0, 19)}] [event] [ZLM] ${msg}\n`)
      })

      // 等待 ZLMediaKit 就绪
      const zlmReady = await waitForZlmReady(zlmProc)
      if (!zlmReady) {
        console.error('[dev-all] ZLMediaKit 启动超时，将尝试继续（投屏功能可能不可用）')
      }
    }
  }

  // ── Step 2: 启动后端服务器 ──
  // 先探测 8080 是否已在运行：若已有实例（如手动启动或残留），跳过启动避免端口冲突
  const serverAlreadyRunning = await tcpProbe(SERVER_PORT)
  let serverProc = null
  if (serverAlreadyRunning) {
    console.log(`[dev-all] 后端服务器已在运行 (port ${SERVER_PORT})，跳过启动`)
  } else {
    console.log('[dev-all] 启动后端服务器...')
    serverProc = spawnCmd(
      'cd ..\\server && npm run dev',
      'Server',
      '33' // yellow
    )
  }

  // ── Step 2.2: 启动许可证管理服务器 ──
  console.log('[dev-all] 启动许可证管理服务...')
  const licenseAlreadyRunning = await tcpProbe(LICENSE_PORT)
  let licenseProc = null
  if (licenseAlreadyRunning) {
    console.log(`[dev-all] 许可证服务已在运行 (port ${LICENSE_PORT})，跳过启动`)
  } else {
    licenseProc = spawn('cmd', ['/c', `cd ..\\server && npx nodemon license-final-server.js`], {
      stdio: 'pipe',
      shell: false,
      windowsHide: false,
      env: {
        ...process.env,
        PATH: `${PATH_PREFIX};${process.env.PATH}`,
      },
    })
    const licPrefix = '\x1b[36m[License]\x1b[0m '
    licenseProc.stdout?.on('data', d => {
      process.stdout.write(`${licPrefix}${d}`)
      writeLog('License', 'stdout', d)
    })
    licenseProc.stderr?.on('data', d => {
      process.stderr.write(`${licPrefix}${d}`)
      writeLog('License', 'stderr', d)
    })
    licenseProc.on('exit', code => {
      const msg = `[dev-all] 许可证服务进程退出 (code=${code})`
      console.log(`\n${msg}`)
      logStream.write(`[${new Date().toISOString().replace('T', ' ').slice(0, 19)}] [event] [License] ${msg}\n`)
    })

    // 等待许可证服务就绪（最多 15 秒）
    process.stdout.write(`[dev-all] 等待许可证服务就绪 (http://${LOCAL_IP}:${LICENSE_PORT}/api) `)
    const licStart = Date.now()
    let licReady = false
    while (Date.now() - licStart < 15000) {
      if (licenseProc.exitCode !== null) {
        console.log(`\n[dev-all] 许可证服务异常退出 (code=${licenseProc.exitCode})`)
        break
      }
      const ok = await tcpProbe(LICENSE_PORT)
      if (ok) { licReady = true; break }
      process.stdout.write('.')
      await new Promise(r => setTimeout(r, 500))
    }
    if (licReady) {
      console.log(` OK (${((Date.now() - licStart) / 1000).toFixed(1)}s)`)
    } else {
      console.log(` TIMEOUT`)
      console.error('[dev-all] 许可证服务启动超时，将尝试继续（授权功能可能不可用）')
    }
  }

  // ── Step 2.5: 预热 Vite 依赖缓存（仅缓存缺失时执行）──
  await warmViteCache()

  // ── Step 3: 启动 Vite dev server ──
  console.log('[dev-all] 启动 Vite dev server...')
  const viteProc = spawnCmd(
    'npx vite --host 0.0.0.0 --port 5182',
    'Vite',
    '35' // magenta
  )

  // ── Step 4: 等待 Vite 就绪（监听 stdout + HTTP 双保险）──
  const viteReady = await waitForVite(viteProc)
  if (!viteReady) {
    console.error('[dev-all] Vite dev server 未就绪，中止启动')
    // 此时 cleanup 尚未注册（定义在 Vite 就绪之后），必须显式清理已启动的子进程，
    // 否则 Vite/Server/ZLM/License 子进程会变成孤儿进程，持续占用端口导致下次启动再次失败
    const earlyProcs = [
      { name: 'Vite', proc: viteProc },
      ...(serverProc ? [{ name: 'Server', proc: serverProc }] : []),
      ...(zlmProc ? [{ name: 'ZLM', proc: zlmProc }] : []),
      ...(licenseProc ? [{ name: 'License', proc: licenseProc }] : []),
    ]
    earlyProcs.forEach(({ name, proc }) => killProcessTreeSync(proc, name))
    // 再次确保关键端口释放，避免僵尸子进程残留
    for (const port of [VITE_PORT, SERVER_PORT, SERVER_HTTPS_PORT, LICENSE_PORT, ZLM_PORT, VIDEO_MGMT_SERVER_PORT]) {
      try {
        const result = execSync(`netstat -ano | findstr :${port} | findstr LISTENING`, {
          encoding: 'utf-8', stdio: 'pipe', windowsHide: true,
        })
        const pids = result.trim().split(/\r?\n/).filter(Boolean)
          .map(l => l.trim().split(/\s+/).pop()).filter(p => /^\d+$/.test(p))
        for (const pid of pids) {
          try { execSync(`taskkill /PID ${pid} /T /F`, { stdio: 'ignore' }) } catch { /* ignore */ }
        }
      } catch { /* netstat 无输出表示端口已释放 */ }
    }
    process.exit(1)
  }

  // ── Step 5: 启动选中的 Tauri 窗口 ──
  // dev 模式下所有窗口共享同一个 mainBinaryName = training-teaching-system，Rust 只编译一次。
  // 策略：先启动第一个窗口触发编译，监听其 stdout 等待 "Running" 信号（编译完成+app 启动），
  //       然后直接用已编译好的 exe 启动剩余窗口——无需再走 tauri dev / cargo run。
  //       因为 dev 模式下前端都连同一个 Vite dev server，后端二进制也相同，只靠 TAURI_APP_MODE 环境变量区分窗口。
  console.log(`[dev-all] Vite 已就绪，开始启动 ${selectedApps.length} 个 Tauri 窗口: ${selectedApps.length > 0 ? selectedApps.map(a => a.label).join(', ') : '(未选择 Tauri 窗口)'}`)
  console.log()

  const tauriProcs = []
  const EXE_PATH = resolve(__dirname, '..', 'src-tauri', 'target', 'debug', 'training-teaching-system.exe')

  // 辅助：监听 Tauri 进程 stdout，检测编译完成信号
  // Tauri dev 输出 "Compiling training-teaching-system ..." 然后 "    Finished ..." 然后 "Running ..."
  // 当看到 "Running" 时说明二进制已编译完成并启动
  function waitForTauriCompiled(proc, label) {
    return new Promise(resolve => {
      let buf = ''
      const onData = d => {
        buf += d.toString()
        // 检测 "Running" 信号（编译完成，二进制已启动）
        // Tauri 输出格式: "    Running `target\debug\training-teaching-system.exe`"
        if (/Running\s/.test(buf)) {
          proc.stdout?.off('data', onData)
          proc.stderr?.off('data', onData)
          resolve('running')
          return
        }
        // 检测编译错误
        if (/error\[E\d+\]|error:|could not compile/.test(buf)) {
          proc.stdout?.off('data', onData)
          proc.stderr?.off('data', onData)
          resolve('error')
          return
        }
        // 防止 buf 无限增长
        if (buf.length > 5000) buf = buf.slice(-3000)
      }
      proc.stdout?.on('data', onData)
      proc.stderr?.on('data', onData)

      // 超时兜底（3 分钟）
      setTimeout(() => {
        proc.stdout?.off('data', onData)
        proc.stderr?.off('data', onData)
        resolve('timeout')
      }, 180000)
    })
  }

  // dev 模式下所有窗口都编译同一个 teacher 二进制（mainBinaryName=training-teaching-system），
  // 其 required-features 为 role-teacher，必须显式启用，否则 tauri dev 会报
  // "target training-teaching-system requires the features: role-teacher"
  // 由于 Cargo.toml 不再声明 default-run（避免非 teacher 角色 tauri build 时
  // 把不存在的 system.exe 当作 rename 源），tauri dev 内部 cargo run 无法确定
  // 运行哪个 bin，必须通过 "-- --bin training-teaching-system" 显式指定。
  const DEV_FEATURES = ' --features role-teacher -- --bin training-teaching-system'

  if (selectedApps.length === 0) {
    // 未选择任何 Tauri 窗口（例如仅选择了视频管理系统），跳过窗口启动
    // 避免访问 selectedApps[0] 触发 "Cannot read properties of undefined"
    console.log('[dev-all] 未选择 Tauri 窗口，跳过窗口编译启动（仅启动基础服务/视频管理系统）')
    console.log()

  } else if (selectedApps.length === 1) {
    // 只启动一个窗口，直接用 tauri dev
    const app = selectedApps[0]
    const cmd = `npx tauri dev -c ${app.config}${DEV_FEATURES}${app.args ? ' ' + app.args : ''}`
    console.log(`[dev-all] 启动 ${app.label} → ${app.name}`)
    const proc = spawnCmd(cmd, app.name, app.colorCode, app.extraEnv)
    tauriProcs.push({ name: app.name, label: app.label, proc })

  } else {
    // 多窗口模式：先用 tauri dev 启动第一个窗口触发编译
    const firstApp = selectedApps[0]
    const firstCmd = `npx tauri dev -c ${firstApp.config}${DEV_FEATURES}${firstApp.args ? ' ' + firstApp.args : ''}`
    console.log(`[dev-all] [1/${selectedApps.length}] 启动 ${firstApp.label} 并等待编译完成...`)
    const firstProc = spawnCmd(firstCmd, firstApp.name, firstApp.colorCode, firstApp.extraEnv)
    tauriProcs.push({ name: firstApp.name, label: firstApp.label, proc: firstProc })

    // 等待第一个窗口编译完成
    const compileResult = await waitForTauriCompiled(firstProc, firstApp.label)
    if (compileResult === 'error') {
      console.error(`[dev-all] ${firstApp.label} 编译失败，请检查编译错误`)
      console.error('[dev-all] 中止启动剩余窗口')
    } else if (compileResult === 'timeout') {
      console.log(`[dev-all] ${firstApp.label} 编译超时(3min)，直接启动剩余窗口（可能仍在编译中）`)
    } else {
      console.log(`[dev-all] ${firstApp.label} 编译完成，直接用已编译 exe 启动剩余 ${selectedApps.length - 1} 个窗口...`)
    }

    // 剩余窗口直接运行已编译好的 exe（不再走 tauri dev / cargo run，避免 exe 文件锁冲突）
    // dev 模式下前端连 Vite dev server，后端靠 TAURI_APP_MODE 环境变量区分窗口
    // 等待 2 秒确保 exe 文件完全写入磁盘
    await new Promise(r => setTimeout(r, 2000))
    const { existsSync } = await import('node:fs')
    if (!existsSync(EXE_PATH)) {
      console.error(`[dev-all] 编译产物不存在: ${EXE_PATH}，无法启动剩余窗口`)
    } else {
      for (let i = 1; i < selectedApps.length; i++) {
        const app = selectedApps[i]
        console.log(`[dev-all] [${i + 1}/${selectedApps.length}] 启动 ${app.label} → ${app.name} (直接运行 exe)`)
        const proc = spawn(EXE_PATH, [], {
          stdio: 'pipe',
          shell: false,
          windowsHide: false,
          cwd: resolve(__dirname, '..', 'src-tauri', 'target', 'debug'),
          env: {
            ...process.env,
            PATH: `${PATH_PREFIX};${process.env.PATH}`,
            GIO_EXTRA_MODULES: '',
            GIO_USE_VFS: 'local',
            ...app.extraEnv,
          },
        })
        const prefix = `\x1b[${app.colorCode}m[${app.name}]\x1b[0m `
        proc.stdout?.on('data', d => process.stdout.write(`${prefix}${d}`))
        proc.stderr?.on('data', d => process.stderr.write(`${prefix}${d}`))
        proc.on('exit', code => {
          console.log(`\n[dev-all] ${app.name} 进程退出 (code=${code})`)
        })
        tauriProcs.push({ name: app.name, label: app.label, proc })
      }
    }
  }

  // ── Step 6: 启动视频管理系统（如果选择了）──
  let videoMgmtProcs = []
  if (videoMgmtEnabled) {
    console.log()
    console.log('[dev-all] 启动视频管理系统...')

    const { existsSync } = await import('node:fs')
    if (!existsSync(VIDEO_MGMT_CLIENT_DIR)) {
      console.error(`[dev-all] 视频管理系统客户端目录不存在: ${VIDEO_MGMT_CLIENT_DIR}`)
    } else if (!existsSync(VIDEO_MGMT_SERVER_DIR)) {
      console.error(`[dev-all] 视频管理系统服务端目录不存在: ${VIDEO_MGMT_SERVER_DIR}`)
    } else {
      // 检查视频管理系统后端是否已在运行
      const videoMgmtServerRunning = await tcpProbe(VIDEO_MGMT_SERVER_PORT)
      let videoMgmtServerProc = null

      if (videoMgmtServerRunning) {
        console.log(`[dev-all] 视频管理系统后端已在运行 (port ${VIDEO_MGMT_SERVER_PORT})，跳过启动`)
      } else {
        console.log('[dev-all] 启动视频管理系统后端...')
        videoMgmtServerProc = spawn('cmd', ['/c', 'npm run dev'], {
          stdio: 'pipe',
          shell: false,
          windowsHide: false,
          cwd: VIDEO_MGMT_SERVER_DIR,
          env: {
            ...process.env,
            PORT: String(VIDEO_MGMT_SERVER_PORT),
          },
        })

        const vmServerPrefix = '\x1b[36m[VideoMgmt-Server]\x1b[0m '
        videoMgmtServerProc.stdout?.on('data', d => {
          process.stdout.write(`${vmServerPrefix}${d}`)
          writeLog('VideoMgmt-Server', 'stdout', d)
        })
        videoMgmtServerProc.stderr?.on('data', d => {
          process.stderr.write(`${vmServerPrefix}${d}`)
          writeLog('VideoMgmt-Server', 'stderr', d)
        })
        videoMgmtServerProc.on('exit', code => {
          console.log(`\n[dev-all] 视频管理系统后端进程退出 (code=${code})`)
        })

        // 等待后端就绪
        process.stdout.write(`[dev-all] 等待视频管理系统后端就绪 (port ${VIDEO_MGMT_SERVER_PORT}) `)
        const vmStart = Date.now()
        let vmReady = false
        while (Date.now() - vmStart < 30000) {
          if (videoMgmtServerProc.exitCode !== null) {
            console.log(`\n[dev-all] 视频管理系统后端异常退出 (code=${videoMgmtServerProc.exitCode})`)
            break
          }
          const ok = await tcpProbe(VIDEO_MGMT_SERVER_PORT)
          if (ok) { vmReady = true; break }
          process.stdout.write('.')
          await new Promise(r => setTimeout(r, 500))
        }
        if (vmReady) {
          console.log(` OK (${((Date.now() - vmStart) / 1000).toFixed(1)}s)`)
        } else {
          console.log(` TIMEOUT`)
          console.warn('[dev-all] 视频管理系统后端启动超时，将尝试继续...')
        }
      }

      // 启动视频管理系统 Tauri 应用
      console.log('[dev-all] 启动视频管理系统 Tauri 应用...')
      const videoMgmtTauriProc = spawn('cmd', ['/c', 'npx tauri dev'], {
        stdio: 'pipe',
        shell: false,
        windowsHide: false,
        cwd: VIDEO_MGMT_CLIENT_DIR,
        env: {
          ...process.env,
          PATH: `${PATH_PREFIX};${process.env.PATH}`,
          GIO_EXTRA_MODULES: '',
          GIO_USE_VFS: 'local',
        },
      })

      const vmTauriPrefix = '\x1b[35m[VideoMgmt-Tauri]\x1b[0m '
      videoMgmtTauriProc.stdout?.on('data', d => {
        process.stdout.write(`${vmTauriPrefix}${d}`)
        writeLog('VideoMgmt-Tauri', 'stdout', d)
      })
      videoMgmtTauriProc.stderr?.on('data', d => {
        process.stderr.write(`${vmTauriPrefix}${d}`)
        writeLog('VideoMgmt-Tauri', 'stderr', d)
      })
      videoMgmtTauriProc.on('exit', code => {
        console.log(`\n[dev-all] 视频管理系统 Tauri 进程退出 (code=${code})`)
      })

      if (videoMgmtServerProc) {
        videoMgmtProcs.push({ name: 'VideoMgmt-Server', proc: videoMgmtServerProc })
      }
      videoMgmtProcs.push({ name: 'VideoMgmt-Tauri', proc: videoMgmtTauriProc })
    }
  }

  // ── 进程管理 ──
  const procs = [
    { name: 'Vite', proc: viteProc },
    ...tauriProcs,
    ...videoMgmtProcs,
  ]
  // Server 如由我们启动，加入清理列表（已在运行时为 null，不加入）
  if (serverProc) {
    procs.unshift({ name: 'Server', proc: serverProc })
  }
  // ZLMediaKit 和 License 如果由我们启动，加入清理列表
  if (zlmProc) {
    procs.push({ name: 'ZLM', proc: zlmProc })
  }
  if (licenseProc) {
    procs.push({ name: 'License', proc: licenseProc })
  }

  // Ctrl+C / 退出 统一清理（同步杀进程树，确保不残留）
  let cleaning = false
  const cleanup = () => {
    if (cleaning) return
    cleaning = true
    console.log('\n[dev-all] 正在关闭所有进程...')
    procs.forEach(({ name, proc }) => killProcessTreeSync(proc, name))
    // 同步再检查端口，确保端口释放
    for (const port of [VITE_PORT, SERVER_PORT, SERVER_HTTPS_PORT, LICENSE_PORT, ZLM_PORT, VIDEO_MGMT_SERVER_PORT]) {
      try {
        const result = execSync(`netstat -ano | findstr :${port} | findstr LISTENING`, {
          encoding: 'utf-8', stdio: 'pipe', windowsHide: true,
        })
        const pids = result.trim().split(/\r?\n/).filter(Boolean).map(l => l.trim().split(/\s+/).pop()).filter(p => /^\d+$/.test(p))
        if (pids.length > 0) {
          console.log(`[dev-all] 端口 ${port} 仍被占用 (PID: ${pids.join(', ')})，强制清理...`)
          for (const pid of pids) {
            try { execSync(`taskkill /PID ${pid} /T /F`, { stdio: 'ignore' }) } catch { /* ignore */ }
          }
        }
      } catch { /* netstat 没输出会抛异常，说明端口已释放 */ }
    }
    console.log('[dev-all] 所有进程已清理')
  }

  // 注册多种退出信号，确保任何退出路径都能清理
  process.on('SIGINT', () => { cleanup(); process.exit(0) })
  process.on('SIGTERM', () => { cleanup(); process.exit(0) })
  process.on('exit', cleanup)  // process.exit() / 自然退出时兜底
  process.on('uncaughtException', err => {
    console.error('[dev-all] 未捕获异常:', err)
    cleanup()
    process.exit(1)
  })

  // 任一进程非正常退出时的处理
  //
  // ZLM（ZLMediaKit）在这台机器上会不定时自己崩掉（code=1，退出前常见
  // WebRtcSession "connection reset by peer"）。它只服务推流 / WebRTC，
  // 与移动操控无关；一旦它崩就全局收摊，会把已经编译好的教师端一起带走，
  // 导致联调反复中断。因此对 ZLM 单独放行：只告警，不触发全局清理。
  const NON_FATAL_PROCS = new Set(['ZLM'])

  procs.forEach(({ name, proc }) => {
    proc.on('exit', code => {
      if (code === 0 || code === null || cleaning) { return }
      if (NON_FATAL_PROCS.has(name)) {
        console.warn(
          `[dev-all] ${name} 意外退出 (code=${code})，不影响其余服务（需要推流/WebRTC 功能时手动重启 dev-all）`
        )
        return
      }
      console.log(`[dev-all] ${name} 意外退出 (code=${code})，关闭所有进程...`)
      cleanup()
    })
  })
}

main().catch(err => {
  console.error('[dev-all] 启动失败:', err)
  process.exit(1)
})
