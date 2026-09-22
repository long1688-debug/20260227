/**
 * dev-video-mgmt.js - 视频管理系统开发模式启动脚本
 *
 * 流程：
 * 1. 启动视频管理系统后端服务器 (port 3001)
 * 2. 启动 Tauri 开发模式
 *
 * Ctrl+C 统一退出所有进程
 */

import { spawn, execSync } from 'node:child_process'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import net from 'node:net'
import { createWriteStream, mkdirSync } from 'node:fs'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT_DIR = resolve(__dirname, '..')
const VIDEO_MGMT_DIR = resolve(ROOT_DIR, 'video-management-system')
const CLIENT_DIR = resolve(VIDEO_MGMT_DIR, 'client')
const SERVER_DIR = resolve(VIDEO_MGMT_DIR, 'server')

// 配置
const SERVER_PORT = 3001

// 日志配置
const LOG_DIR = resolve(ROOT_DIR, 'logs', 'video-management-system')
mkdirSync(LOG_DIR, { recursive: true })
const LOG_TIMESTAMP = new Date().toISOString().replace(/[:T]/g, '-').slice(0, 19)
const LOG_FILE = resolve(LOG_DIR, `dev-${LOG_TIMESTAMP}.log`)
const logStream = createWriteStream(LOG_FILE, { flags: 'a' })

function writeLog(label, stream, text) {
  const ts = new Date().toISOString().replace('T', ' ').slice(0, 19)
  text.toString().split(/\r?\n/).forEach(line => {
    if (line.trim()) {
      logStream.write(`[${ts}] [${stream}] [${label}] ${line}\n`)
    }
  })
}

// 检测端口是否被占用
function isPortInUse(port) {
  return new Promise(resolve => {
    const server = net.createServer()
    server.once('error', () => resolve(true))
    server.once('listening', () => {
      server.close()
      resolve(false)
    })
    server.listen(port, '127.0.0.1')
  })
}

// TCP 探测服务是否就绪
function tcpProbe(port) {
  return new Promise(resolve => {
    const sock = new net.Socket()
    sock.setTimeout(3000)
    sock.on('connect', () => { sock.destroy(); resolve(true) })
    sock.on('error', () => resolve(false))
    sock.on('timeout', () => { sock.destroy(); resolve(false) })
    sock.connect(port, '127.0.0.1')
  })
}

// 启动子进程
function spawnCmd(command, label, colorCode) {
  const proc = spawn('cmd', ['/c', command], {
    stdio: 'pipe',
    shell: false,
    windowsHide: false,
    cwd: CLIENT_DIR,
    env: process.env,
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
    console.log(`\n[dev-video] ${label} 进程退出 (code=${code})`)
  })

  return proc
}

// 等待服务就绪
async function waitForService(port, name, timeout = 30000) {
  const start = Date.now()
  process.stdout.write(`[dev-video] 等待 ${name} 就绪 (port ${port}) `)

  let lastElapsed = 0
  while (Date.now() - start < timeout) {
    const ready = await tcpProbe(port)
    if (ready) {
      const elapsed = ((Date.now() - start) / 1000).toFixed(1)
      console.log(` OK (${elapsed}s)`)
      return true
    }

    const elapsed = Math.floor((Date.now() - start) / 1000)
    if (elapsed - lastElapsed >= 5) {
      process.stdout.write(` [${elapsed}s]`)
      lastElapsed = elapsed
    } else {
      process.stdout.write('.')
    }
    await new Promise(r => setTimeout(r, 1000))
  }

  console.log(` TIMEOUT`)
  return false
}

// 杀进程树
function killProcessTree(proc, name) {
  try {
    if (proc.pid && !proc.killed) {
      spawn('taskkill', ['/PID', String(proc.pid), '/T', '/F'], { stdio: 'ignore' })
    }
  } catch {
    try { proc.kill() } catch { /* ignore */ }
  }
}

// 主流程
async function main() {
  console.log('========================================')
  console.log('  视频管理系统 - 开发模式')
  console.log('  1. 后端服务器 (port 3001)')
  console.log('  2. Tauri 桌面应用')
  console.log('========================================')
  console.log()

  // 启动后端服务器
  console.log('[dev-video] 启动后端服务器...')
  const serverProc = spawn('cmd', ['/c', `cd /d "${SERVER_DIR}" && npm run dev`], {
    stdio: 'pipe',
    shell: false,
    windowsHide: false,
    env: {
      ...process.env,
      PORT: String(SERVER_PORT),
    },
  })

  const serverPrefix = '\x1b[33m[Server]\x1b[0m '
  serverProc.stdout?.on('data', d => {
    process.stdout.write(`${serverPrefix}${d}`)
    writeLog('Server', 'stdout', d)
  })
  serverProc.stderr?.on('data', d => {
    process.stderr.write(`${serverPrefix}${d}`)
    writeLog('Server', 'stderr', d)
  })
  serverProc.on('exit', code => {
    console.log(`\n[dev-video] 后端服务器进程退出 (code=${code})`)
  })

  // 等待后端就绪
  const serverReady = await waitForService(SERVER_PORT, '后端服务器')
  if (!serverReady) {
    console.warn('[dev-video] 后端服务器启动超时，将尝试继续...')
  }

  // 启动 Tauri 开发模式
  console.log('[dev-video] 启动 Tauri 开发模式...')
  const tauriProc = spawnCmd('npx tauri dev', 'Tauri', '32')

  // 进程管理
  const procs = [
    { name: 'Server', proc: serverProc },
    { name: 'Tauri', proc: tauriProc },
  ]

  // Ctrl+C 清理
  let cleaning = false
  const cleanup = () => {
    if (cleaning) return
    cleaning = true
    console.log('\n[dev-video] 正在关闭所有进程...')
    procs.forEach(({ name, proc }) => killProcessTree(proc, name))
    console.log('[dev-video] 所有进程已清理')
  }

  process.on('SIGINT', () => { cleanup(); process.exit(0) })
  process.on('SIGTERM', () => { cleanup(); process.exit(0) })
  process.on('exit', cleanup)

  // 监听进程退出
  procs.forEach(({ name, proc }) => {
    proc.on('exit', code => {
      if (code !== 0 && code !== null && !cleaning) {
        console.log(`[dev-video] ${name} 意外退出 (code=${code})，关闭所有进程...`)
        cleanup()
      }
    })
  })
}

main().catch(err => {
  console.error('[dev-video] 启动失败:', err)
  process.exit(1)
})
