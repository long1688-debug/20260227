/**
 * build-all.js - 分别编译教师端、学生端、服务端为独立 exe
 *
 * 各窗口通过 mainBinaryName 生成不同名称的 exe，共享 target/ 目录复用编译缓存：
 *   教师端 → target/release/training-teaching-system.exe
 *   学生端 → target/release/training-teaching-student.exe
 *   服务端 → target/release/training-teaching-server.exe
 *   授权管理 → target/release/training-teaching-license.exe
 *
 * 用法：
 *   node scripts/build-all.js           # 构建全部
 *   node scripts/build-all.js teacher   # 仅教师端
 *   node scripts/build-all.js student   # 仅学生端
 *   node scripts/build-all.js server    # 仅服务端
 */

import { spawn, execSync } from 'node:child_process'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { existsSync, mkdirSync } from 'node:fs'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(__dirname, '..')
const TAURI_ROOT = ROOT
const SERVER_ROOT = resolve(ROOT, '..', 'server')

// ── 配置 ──────────────────────────────────────────────
const GST_PATH = 'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin'

// 学生端 Tauri 构建配置
const STUDENT_CONFIG_REL = 'src-tauri\\tauri.student.conf.json'

// 服务端窗口 Tauri 构建配置
const SERVER_CONFIG_REL = 'src-tauri\\tauri.server.conf.json'

// 授权管理窗口 Tauri 构建配置
const LICENSE_CONFIG_REL = 'src-tauri\\tauri.license.conf.json'

// ── 辅助函数 ──────────────────────────────────────────

/** 带颜色输出的日志 */
function log(tag, msg) {
  const colors = {
    Teacher: '\x1b[32m',  // green
    Student: '\x1b[36m',  // cyan
    ServerUI: '\x1b[34m', // blue
    License: '\x1b[35m',  // magenta
    Server:  '\x1b[33m',  // yellow
  }
  const c = colors[tag] || '\x1b[37m'
  console.log(`${c}[${tag}]\x1b[0m ${msg}`)
}

/** 计时器 */
function timer() {
  const start = Date.now()
  return () => {
    const elapsed = ((Date.now() - start) / 1000).toFixed(1)
    return `${elapsed}s`
  }
}

/**
 * 执行命令并等待完成
 * @returns {Promise<number>} 退出码
 */
function runCommand(command, label, extraEnv = {}, cwd = process.cwd()) {
  return new Promise((resolve, reject) => {
    const env = {
      ...process.env,
      PATH: `${GST_PATH};${process.env.PATH}`,
      ...extraEnv,
    }

    const proc = spawn('cmd', ['/c', command], {
      stdio: 'pipe',
      shell: false,
      windowsHide: false,
      env,
      cwd,
    })

    const prefix = `\x1b[37m`
    proc.stdout?.on('data', d => {
      const lines = d.toString().split('\n')
      lines.forEach(line => {
        if (line.trim()) console.log(`${prefix}[${label}]\x1b[0m ${line}`)
      })
    })
    proc.stderr?.on('data', d => {
      const lines = d.toString().split('\n')
      lines.forEach(line => {
        if (line.trim()) console.error(`${prefix}[${label}]\x1b[0m ${line}`)
      })
    })

    proc.on('exit', code => {
      resolve(code ?? 1)
    })

    proc.on('error', err => {
      reject(err)
    })
  })
}

// ── 构建函数 ──────────────────────────────────────────

/** 构建教师端 Tauri 应用 */
async function buildTeacher() {
  const t = timer()
  log('Teacher', '开始构建教师端...')
  log('Teacher', '命令: npx tauri build')

  const code = await runCommand(
    'npx tauri build',
    'Teacher'
  )

  if (code === 0) {
    log('Teacher', `构建成功 (${t()})`)
    log('Teacher', `安装包位置: src-tauri/target/release/bundle/`)
  } else {
    log('Teacher', `构建失败 (code=${code}, ${t()})`)
  }
  return code
}

/** 构建学生端 Tauri 应用 */
async function buildStudent() {
  const t = timer()
  log('Student', '开始构建学生端...')
  log('Student', `配置文件: ${STUDENT_CONFIG_REL}`)
  log('Student', '命令: npx tauri build -c src-tauri\\tauri.student.conf.json')

  const code = await runCommand(
    `npx tauri build -c ${STUDENT_CONFIG_REL}`,
    'Student'
  )

  if (code === 0) {
    log('Student', `构建成功 (${t()})`)
    log('Student', `安装包位置: src-tauri/target/release/bundle/`)
  } else {
    log('Student', `构建失败 (code=${code}, ${t()})`)
  }
  return code
}

/** 构建服务端 Tauri 管理窗口 */
async function buildServerUI() {
  const t = timer()
  log('ServerUI', '开始构建服务端管理窗口...')
  log('ServerUI', `配置文件: ${SERVER_CONFIG_REL}`)
  log('ServerUI', '命令: npx tauri build -c src-tauri\\tauri.server.conf.json')

  const code = await runCommand(
    `npx tauri build -c ${SERVER_CONFIG_REL}`,
    'ServerUI'
  )

  if (code === 0) {
    log('ServerUI', `构建成功 (${t()})`)
    log('ServerUI', `安装包位置: src-tauri/target/release/bundle/`)
  } else {
    log('ServerUI', `构建失败 (code=${code}, ${t()})`)
  }
  return code
}

/** 构建授权管理 Tauri 窗口 */
async function buildLicense() {
  const t = timer()
  log('License', '开始构建授权管理窗口...')
  log('License', `配置文件: ${LICENSE_CONFIG_REL}`)
  log('License', '命令: npx tauri build -c src-tauri\\tauri.license.conf.json')

  const code = await runCommand(
    `npx tauri build -c ${LICENSE_CONFIG_REL}`,
    'License'
  )

  if (code === 0) {
    log('License', `构建成功 (${t()})`)
    log('License', `安装包位置: src-tauri/target/release/bundle/`)
  } else {
    log('License', `构建失败 (code=${code}, ${t()})`)
  }
  return code
}

/** 构建服务端 exe (Node.js pkg) */
async function buildServer() {
  const t = timer()
  log('Server', '开始构建服务端...')
  log('Server', `工作目录: ${SERVER_ROOT}`)
  log('Server', '命令: npm run build (pkg → TrainingTeachingSystem-Server.exe)')

  // 检查 pkg 是否已安装
  const pkgPath = resolve(SERVER_ROOT, 'node_modules', '.bin', 'pkg')
  if (!existsSync(pkgPath) && !existsSync(pkgPath + '.cmd')) {
    log('Server', 'pkg 未安装，正在安装依赖...')
    const installCode = await runCommand(
      `cd "${SERVER_ROOT}" && npm install`,
      'Server'
    )
    if (installCode !== 0) {
      log('Server', `npm install 失败 (code=${installCode})`)
      return installCode
    }
  }

  // 先确保 temp 目录存在
  if (!existsSync(resolve(SERVER_ROOT, 'temp'))) {
    mkdirSync(resolve(SERVER_ROOT, 'temp'), { recursive: true })
  }

  // 然后构建
  const code = await runCommand(
    `npm run build`,
    'Server',
    {},
    SERVER_ROOT
  )

  if (code === 0) {
    log('Server', `构建成功 (${t()})`)
    log('Server', `输出文件: ${SERVER_ROOT}\\dist\\TrainingTeachingSystem-Server.exe`)
  } else {
    log('Server', `构建失败 (code=${code}, ${t()})`)
  }
  return code
}

// ── 主流程 ────────────────────────────────────────────

async function main() {
  const arg = process.argv[2] || 'all'
  const totalTimer = timer()

  console.log('========================================')
  console.log('  实训教学系统 - 独立编译')
  console.log(`  目标: ${arg}`)
  console.log('========================================')
  console.log()

  const results = {}

  if (arg === 'all' || arg === 'teacher') {
    results.teacher = await buildTeacher()
  }

  if (arg === 'all' || arg === 'student') {
    results.student = await buildStudent()
  }

  if (arg === 'all' || arg === 'server-ui') {
    results['server-ui'] = await buildServerUI()
  }

  if (arg === 'all' || arg === 'license') {
    results.license = await buildLicense()
  }

  if (arg === 'all' || arg === 'server-pkg') {
    results['server-pkg'] = await buildServer()
  }

  // ── 汇总 ──
  console.log()
  console.log('========================================')
  console.log('  构建汇总')
  console.log('========================================')

  let allOk = true
  for (const [name, code] of Object.entries(results)) {
    const status = code === 0 ? '\x1b[32m成功\x1b[0m' : `\x1b[31m失败 (${code})\x1b[0m`
    console.log(`  ${name}: ${status}`)
    if (code !== 0) allOk = false
  }

  console.log()
  console.log(`  总耗时: ${totalTimer()}`)
  console.log('========================================')

  process.exit(allOk ? 0 : 1)
}

main().catch(err => {
  console.error('[build-all] 构建失败:', err)
  process.exit(1)
})
