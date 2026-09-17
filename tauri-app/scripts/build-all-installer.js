/**
 * build-all-installer.js - 分别编译5端为独立的exe安装包
 *
 * 5端独立安装包：
 *   教师端 → target/release/bundle/nsis/实训教学系统 - 教师端_2.0.0_x64-setup.exe
 *   学生端 → target/release/bundle/nsis/实训教学系统 - 学生端_2.0.0_x64-setup.exe
 *   服务端 → target/release/bundle/nsis/实训教学系统 - 服务端_2.0.0_x64-setup.exe
 *   接收端 → target/release/bundle/nsis/实训教学系统 - 接收端_2.0.0_x64-setup.exe
 *   授权管理 → target/release/bundle/nsis/实训教学系统 - 授权管理_2.0.0_x64-setup.exe
 *
 * 用法：
 *   node scripts/build-all-installer.js           # 构建全部
 *   node scripts/build-all-installer.js teacher   # 仅教师端
 *   node scripts/build-all-installer.js student   # 仅学生端
 *   node scripts/build-all-installer.js server    # 仅服务端
 *   node scripts/build-all-installer.js receiver  # 仅接收端
 *   node scripts/build-all-installer.js license   # 仅授权管理
 */

import { spawn } from 'node:child_process'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(__dirname, '..')

// ── 配置 ──────────────────────────────────────────────

const BUILDERS = {
  teacher: {
    label: '教师端',
    color: '\x1b[32m',  // green
    config: null,  // null 表示使用默认配置 (tauri.conf.json)
    features: 'role-teacher',
    bin: 'training-teaching-system',
  },
  student: {
    label: '学生端',
    color: '\x1b[36m',  // cyan
    config: 'src-tauri/tauri.student.conf.json',
    features: 'role-student',
    bin: 'training-teaching-student',
  },
  server: {
    label: '服务端',
    color: '\x1b[34m',  // blue
    config: 'src-tauri/tauri.server.conf.json',
    features: 'role-server',
    bin: 'training-teaching-server',
  },
  receiver: {
    label: '接收端',
    color: '\x1b[35m',  // magenta
    config: 'src-tauri/tauri.receiver.conf.json',
    features: 'role-receiver',
    bin: 'training-teaching-receiver',
  },
  license: {
    label: '授权管理',
    color: '\x1b[33m',  // yellow
    config: 'src-tauri/tauri.license.conf.json',
    features: 'role-license',
    bin: 'training-teaching-license',
  },
}

// ── 辅助函数 ──────────────────────────────────────────

/** 带颜色输出的日志 */
function log(tag, msg, color = '\x1b[37m') {
  console.log(`${color}[${tag}]\x1b[0m ${msg}`)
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
function runCommand(command, label, color, cwd = process.cwd()) {
  return new Promise((resolve, reject) => {
    const proc = spawn('cmd', ['/c', command], {
      stdio: 'pipe',
      shell: false,
      windowsHide: false,
      cwd,
    })

    proc.stdout?.on('data', d => {
      const lines = d.toString().split('\n')
      lines.forEach(line => {
        if (line.trim()) console.log(`${color}[${label}]\x1b[0m ${line}`)
      })
    })
    proc.stderr?.on('data', d => {
      const lines = d.toString().split('\n')
      lines.forEach(line => {
        if (line.trim()) console.error(`${color}[${label}]\x1b[0m ${line}`)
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

/** 构建单个端 */
async function buildEnd(name, builder) {
  const t = timer()
  log(builder.label, `开始构建${builder.label}...`, builder.color)

  const configArg = builder.config ? ` -c ${builder.config}` : ''
  const featuresArg = builder.features ? ` --features ${builder.features}` : ''
  const binArg = builder.bin ? ` --bin ${builder.bin}` : ''
  const command = `npx tauri build${binArg}${featuresArg}${configArg}`

  log(builder.label, `命令: ${command}`, builder.color)

  const code = await runCommand(command, builder.label, builder.color, ROOT)

  if (code === 0) {
    log(builder.label, `构建成功 (${t()})`, builder.color)
    log(builder.label, `安装包位置: src-tauri/target/release/bundle/nsis/`, builder.color)
  } else {
    log(builder.label, `构建失败 (code=${code}, ${t()})`, builder.color)
  }
  return code
}

// ── 主流程 ────────────────────────────────────────────

async function main() {
  const arg = process.argv[2] || 'all'
  const totalTimer = timer()

  console.log('========================================')
  console.log('  实训教学系统 - 独立安装包编译')
  console.log(`  目标: ${arg === 'all' ? '全部5端' : arg}`)
  console.log('========================================')
  console.log()

  const results = {}

  // 确定要构建的端
  const targets = arg === 'all'
    ? Object.keys(BUILDERS)
    : [arg]

  for (const target of targets) {
    const builder = BUILDERS[target]
    if (!builder) {
      console.log(`\x1b[31m未知目标: ${target}\x1b[0m`)
      console.log(`可用目标: ${Object.keys(BUILDERS).join(', ')}`)
      process.exit(1)
    }

    results[target] = await buildEnd(target, builder)
    console.log()
  }

  // ── 汇总 ──
  console.log()
  console.log('========================================')
  console.log('  构建汇总')
  console.log('========================================')

  let allOk = true
  for (const [name, code] of Object.entries(results)) {
    const builder = BUILDERS[name]
    const status = code === 0 ? '\x1b[32m成功\x1b[0m' : `\x1b[31m失败 (${code})\x1b[0m`
    console.log(`  ${builder.label}: ${status}`)
    if (code !== 0) allOk = false
  }

  console.log()
  console.log(`  总耗时: ${totalTimer()}`)
  console.log('========================================')

  if (allOk) {
    console.log()
    console.log('\x1b[32m所有安装包已生成到:\x1b[0m')
    console.log('  src-tauri/target/release/bundle/nsis/')
    console.log()
  }

  process.exit(allOk ? 0 : 1)
}

main().catch(err => {
  console.error('[build-all-installer] 构建失败:', err)
  process.exit(1)
})
