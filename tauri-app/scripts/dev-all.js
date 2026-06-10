/**
 * dev-all.js - 按需启动服务器端、前端及选定的 Tauri 窗口
 *
 * 流程：
 * 1. 交互式选择要启动的 Tauri 窗口（教师端/学生端/服务端/授权管理）
 *    也支持命令行参数 --windows 1,3 跳过交互
 * 2. 启动后端 Server（nodemon）
 * 3. 启动前端 Vite dev server（npm run dev）
 * 4. 等待 Vite dev server 就绪
 * 5. 编译启动选中的 Tauri 窗口
 *
 * Ctrl+C 统一退出所有进程
 */

import { spawn, execSync } from 'node:child_process'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import http from 'node:http'
import readline from 'node:readline'
import net from 'node:net'

const __dirname = dirname(fileURLToPath(import.meta.url))

// ── 配置 ──────────────────────────────────────────────
const VITE_PORT = 5181
const VITE_HOST = '127.0.0.1'
const VITE_READY_TIMEOUT = 300000  // 等待 Vite 就绪的超时（毫秒）— 冷启动预构建大依赖可能需要数分钟
const SERVER_PORT = 8080           // 后端服务器端口

// GStreamer 路径
const GST_PATH = 'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin'

// dev 模式下所有窗口共享同一个 mainBinaryName，只编译一次 Rust 二进制
// 通过 main.rs 的命令行参数区分窗口路由（--student / --server / --license）
const TEACHER_CONFIG_REL = 'src-tauri\\tauri.teacher.dev.conf.json'
const STUDENT_CONFIG_REL = 'src-tauri\\tauri.student.dev.conf.json'
const SERVER_CONFIG_REL  = 'src-tauri\\tauri.server.dev.conf.json'
const LICENSE_CONFIG_REL = 'src-tauri\\tauri.license.dev.conf.json'

// ── Tauri 窗口定义 ──
// dev 模式下所有窗口共用 mainBinaryName = training-teaching-system
// 区分窗口靠 main.rs 解析命令行参数（--student / --server / --license）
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
    // -- 分隔 tauri-args 和 app-args，--student 传给 main.rs
    args: '-- --student',
    extraEnv: {},
  },
  {
    name: 'ServerUI',
    label: '服务端',
    config: SERVER_CONFIG_REL,
    colorCode: '34',  // blue
    args: '-- --server',
    extraEnv: {},
  },
  {
    name: 'License',
    label: '授权管理',
    config: LICENSE_CONFIG_REL,
    colorCode: '35',  // magenta
    args: '-- --license',
    extraEnv: {},
  },
]

// ── 辅助函数 ──────────────────────────────────────────

/** 检测端口是否被占用（同时检测 0.0.0.0 和 127.0.0.1） */
function isPortInUse(port) {
  return new Promise(resolve => {
    const server = net.createServer()
    server.once('error', () => resolve(true))
    server.once('listening', () => {
      server.close()
      // 再检测 0.0.0.0
      const server2 = net.createServer()
      server2.once('error', () => resolve(true))
      server2.once('listening', () => { server2.close(); resolve(false) })
      server2.listen(port, '0.0.0.0')
    })
    server.listen(port, '127.0.0.1')
  })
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
      const lines = output.split(/\r?\n/)
      for (const line of lines) {
        // 匹配 LISTENING、ESTABLISHED、TIME_WAIT 等所有状态的连接
        const trimmed = line.trim()
        if (!trimmed) continue
        const parts = trimmed.split(/\s+/)
        const pid = parts[parts.length - 1]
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
 */
function isViteReady(port = VITE_PORT) {
  const httpProbe = (hostname) => new Promise(resolve => {
    const req = http.request(
      { hostname, port, path: '/', method: 'GET', timeout: 3000 },
      res => {
        res.resume()
        resolve(res.statusCode === 200 || res.statusCode === 304)
      }
    )
    req.on('error', () => resolve(false))
    req.on('timeout', () => { req.destroy(); resolve(false) })
    req.end()
  })
  // 并行探测：HTTP 127.0.0.1 + HTTP localhost + TCP 127.0.0.1
  return Promise.all([httpProbe('127.0.0.1'), httpProbe('localhost'), tcpProbe(port)])
    .then(results => results.some(Boolean))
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
  // Vite 输出形如: "Local:   http://localhost:5181/"  +  "ready in 1.23s"
  // 注意：stdout 数据可能被拆分成多个 chunk，需累积后再匹配
  let stdoutBuf = ''
  const onData = (d) => {
    stdoutBuf += d.toString()
    // 保留最近 2000 字符用于匹配（防止跨 chunk 丢失 "ready in" 信号）
    if (stdoutBuf.length > 2000) stdoutBuf = stdoutBuf.slice(-2000)
    // 检测端口占用切换：Vite 输出 "Port 5181 is in use, trying another one..."
    const inUseMatch = stdoutBuf.match(/Port (\d+) is in use/)
    if (inUseMatch) {
      const oldPort = parseInt(inUseMatch[1], 10)
      if (oldPort === vitePort) {
        console.log(`\n[dev-all] 端口 ${oldPort} 被占用，Vite 正在切换端口...`)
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

  process.stdout.write(`[dev-all] 等待 Vite dev server 就绪 (http://${VITE_HOST}:${VITE_PORT}) `)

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
      if (await isViteReady(vitePort)) {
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
    if (!viteSignaledReady && await isViteReady(vitePort)) {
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
      PATH: `${GST_PATH};${process.env.PATH}`,
      ...extraEnv,
    },
  })

  const prefix = `\x1b[${colorCode}m[${label}]\x1b[0m `
  proc.stdout?.on('data', d => process.stdout.write(`${prefix}${d}`))
  proc.stderr?.on('data', d => process.stderr.write(`${prefix}${d}`))

  proc.on('exit', code => {
    console.log(`\n[dev-all] ${label} 进程退出 (code=${code})`)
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
    return selected
  }

  const rl = readline.createInterface({ input: process.stdin, output: process.stdout })

  const ask = () => new Promise(resolveAnswer => {
    console.log()
    console.log('  请选择要启动的窗口（多选逗号分隔，回车=全部）：')
    TAURI_APPS.forEach((app, i) => {
      console.log(`    ${i + 1}. ${app.label} (${app.name})`)
    })
    rl.question('  > ', answer => {
      resolveAnswer(answer.trim())
    })
  })

  try {
    while (true) {
      const answer = await ask()

      // 空输入 → 全部
      if (!answer) {
        console.log(`[dev-all] 启动全部 ${TAURI_APPS.length} 个窗口`)
        return [...TAURI_APPS]
      }

      const nums = answer.split(/[,，\s]+/)
        .map(s => parseInt(s.trim(), 10))
        .filter(n => !isNaN(n))

      if (nums.length === 0) {
        console.log('  ⚠ 输入无效，请输入数字，如 1 或 1,3')
        continue
      }

      const invalid = nums.filter(n => n < 1 || n > TAURI_APPS.length)
      if (invalid.length > 0) {
        console.log(`  ⚠ 无效选项: ${invalid.join(', ')}，请输入 1~${TAURI_APPS.length}`)
        continue
      }

      // 去重
      const unique = [...new Set(nums)]
      const selected = unique.map(i => TAURI_APPS[i - 1])
      console.log(`[dev-all] 已选择: ${selected.map(a => a.label).join(', ')}`)
      return selected
    }
  } finally {
    rl.close()
  }
}

// ── 主流程 ────────────────────────────────────────────

async function main() {
  console.log('========================================')
  console.log('  实训教学系统 - 全栈开发模式（按需启动）')
  console.log('  1. 后端服务器 (port 8080)')
  console.log('  2. Vite dev server (port 5181)')
  console.log('  3. 按需选择 Tauri 窗口编译启动')
  console.log('========================================')
  console.log()

  // ── Step 0: 清理所有残留端口占用（最先执行） ──
  console.log('[dev-all] 检查并清理残留端口占用...')
  const portsToCheck = [VITE_PORT, SERVER_PORT]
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
  const selectedApps = await promptWindowSelection()
  console.log()

  // ── Step 2: 启动后端服务器 ──
  console.log('[dev-all] 启动后端服务器...')
  const serverProc = spawnCmd(
    'cd ..\\server && npm run dev',
    'Server',
    '33' // yellow
  )

  // ── Step 2.5: 预热 Vite 依赖缓存（仅缓存缺失时执行）──
  await warmViteCache()

  // ── Step 3: 启动 Vite dev server ──
  console.log('[dev-all] 启动 Vite dev server...')
  const viteProc = spawnCmd(
    'npm run dev',
    'Vite',
    '35' // magenta
  )

  // ── Step 4: 等待 Vite 就绪（监听 stdout + HTTP 双保险）──
  const viteReady = await waitForVite(viteProc)
  if (!viteReady) {
    console.error('[dev-all] Vite dev server 未就绪，中止启动')
    process.exit(1)
  }

  // ── Step 5: 启动选中的 Tauri 窗口 ──
  // dev 模式下所有窗口共享同一个 mainBinaryName，Rust 只编译一次。
  // 策略：先启动第一个窗口触发编译，监听其 stdout 等待 "Running" 信号（编译完成+app 启动），
  //       然后并行启动剩余窗口——它们会命中 Cargo 缓存，几乎瞬间启动。
  console.log(`[dev-all] Vite 已就绪，开始启动 ${selectedApps.length} 个 Tauri 窗口: ${selectedApps.map(a => a.label).join(', ')}`)
  console.log()

  const tauriProcs = []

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

  if (selectedApps.length === 1) {
    // 只启动一个窗口，无需等待逻辑
    const app = selectedApps[0]
    const cmd = `npx tauri dev -c ${app.config}${app.args ? ' ' + app.args : ''}`
    console.log(`[dev-all] 启动 ${app.label} → ${app.name}`)
    const proc = spawnCmd(cmd, app.name, app.colorCode, app.extraEnv)
    tauriProcs.push({ name: app.name, label: app.label, proc })

  } else {
    // 多窗口模式：先启动第一个窗口触发编译
    const firstApp = selectedApps[0]
    const firstCmd = `npx tauri dev -c ${firstApp.config}${firstApp.args ? ' ' + firstApp.args : ''}`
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
      console.log(`[dev-all] ${firstApp.label} 编译完成，并行启动剩余 ${selectedApps.length - 1} 个窗口...`)
    }

    // 并行启动剩余窗口（无论编译结果如何都尝试启动，让用户看到错误信息）
    for (let i = 1; i < selectedApps.length; i++) {
      const app = selectedApps[i]
      const cmd = `npx tauri dev -c ${app.config}${app.args ? ' ' + app.args : ''}`
      console.log(`[dev-all] [${i + 1}/${selectedApps.length}] 启动 ${app.label} → ${app.name}`)
      const proc = spawnCmd(cmd, app.name, app.colorCode, app.extraEnv)
      tauriProcs.push({ name: app.name, label: app.label, proc })
    }
  }

  // ── 进程管理 ──
  const procs = [
    { name: 'Server', proc: serverProc },
    { name: 'Vite', proc: viteProc },
    ...tauriProcs,
  ]

  // Ctrl+C / 退出 统一清理（同步杀进程树，确保不残留）
  let cleaning = false
  const cleanup = () => {
    if (cleaning) return
    cleaning = true
    console.log('\n[dev-all] 正在关闭所有进程...')
    procs.forEach(({ name, proc }) => killProcessTreeSync(proc, name))
    // 同步再检查端口，确保端口释放
    for (const port of [VITE_PORT, SERVER_PORT]) {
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
  procs.forEach(({ name, proc }) => {
    proc.on('exit', code => {
      if (code !== 0 && code !== null && !cleaning) {
        console.log(`[dev-all] ${name} 意外退出 (code=${code})，关闭所有进程...`)
        cleanup()
      }
    })
  })
}

main().catch(err => {
  console.error('[dev-all] 启动失败:', err)
  process.exit(1)
})
