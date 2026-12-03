#!/usr/bin/env node

const { execSync, spawnSync } = require('child_process')
const path = require('path')
const fs = require('fs')

console.log('\n🔧 Tauri-InnoSetup Integration Script v1.0')
console.log('='.repeat(50))

const rootDir = path.resolve(__dirname, '../..')
const tauriDir = path.resolve(__dirname, '..')

// tauri-app/Cargo.toml 是 workspace 根（members = ["src-tauri"]），
// 因此 Cargo 产物落在 tauri-app/target/release，而非 tauri-app/src-tauri/target/release。
// 两种布局都做兼容，避免路径判断写死导致误报“构建目录不存在”。
function resolveTargetDir() {
  const candidates = [
    path.join(tauriDir, 'target/release'),
    path.join(tauriDir, 'src-tauri/target/release')
  ]
  const found = candidates.find(dir => fs.existsSync(dir))
  return found || candidates[0]
}

const targetDir = resolveTargetDir()
const innoSetupPath = '"C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe"'
const installerScript = path.join(rootDir, 'installer-teacher.iss')

function log(message, type = 'info') {
  const colors = {
    info: '\x1b[36m',
    success: '\x1b[32m',
    warning: '\x1b[33m',
    error: '\x1b[31m',
    reset: '\x1b[0m'
  }
  console.log(`${colors[type]}${message}${colors.reset}`)
}

// 优先使用 PATH 中的 ISCC，否则回退到 Inno Setup 默认安装目录。
// 避免用户未把 Inno Setup 加入 PATH 时被误判为“未安装”。
function resolveIscc() {
  try {
    const out = execSync('where ISCC', { stdio: 'pipe', encoding: 'utf8' })
    const first = out.split(/\r?\n/).find(line => line.trim())
    if (first && fs.existsSync(first.trim())) {
      return first.trim()
    }
  } catch (e) {
    // PATH 中未找到，继续尝试默认安装路径
  }

  const candidates = [
    'C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe',
    'C:\\Program Files\\Inno Setup 6\\ISCC.exe',
    'C:\\Program Files (x86)\\Inno Setup 5\\ISCC.exe',
    'C:\\Program Files\\Inno Setup 5\\ISCC.exe'
  ]
  return candidates.find(p => fs.existsSync(p)) || null
}

function checkPrerequisites() {
  log('\n📋 检查前置条件...', 'info')

  const errors = []

  if (!fs.existsSync(installerScript)) {
    errors.push(`❌ InnoSetup 脚本未找到: ${installerScript}`)
  } else {
    log(`✅ 找到 InnoSetup 脚本: ${path.basename(installerScript)}`, 'success')
  }

  const iscc = resolveIscc()
  if (!iscc) {
    errors.push('❌ InnoSetup 编译器未安装 (ISCC.exe)\n   安装方式: https://jrsoftware.org/isdl.php')
  } else {
    log(`✅ InnoSetup 编译器已安装: ${iscc}`, 'success')
  }

  if (!fs.existsSync(targetDir)) {
    errors.push(`❌ Tauri 构建目录不存在: ${targetDir}\n   请先运行: npm run tauri:build`)
  } else {
    const exeFiles = fs.readdirSync(targetDir)
      .filter(f => f.endsWith('.exe') && f.includes('training-teaching-system'))

    if (exeFiles.length === 0) {
      errors.push(`❌ 未找到 Tauri 构建产物 (*.exe)`)
    } else {
      log(`✅ 找到 ${exeFiles.length} 个 Tauri 构建产物:`, 'success')
      exeFiles.forEach(f => {
        const size = (fs.statSync(path.join(targetDir, f)).size / 1024 / 1024).toFixed(2)
        log(`   📦 ${f} (${size} MB)`, 'info')
      })
    }
  }

  if (errors.length > 0) {
    log('\n❌ 前置条件检查失败:', 'error')
    errors.forEach(err => log(`   ${err}`, 'error'))
    process.exit(1)
  }

  return true
}

function buildInnoSetup() {
  log('\n🏗️ 开始编译 InnoSetup 安装包...', 'info')
  log(`   脚本: ${installerScript}`, 'info')
  log(`   输出目录: ${targetDir}`, 'info')

  const iscc = resolveIscc()
  if (!iscc) {
    log('❌ 未找到 ISCC.exe，无法编译安装包', 'error')
    log('   安装方式: https://jrsoftware.org/isdl.php', 'error')
    process.exit(1)
  }
  log(`   编译器: ${iscc}`, 'info')

  try {
    const result = spawnSync(
      iscc,
      [
        '/O' + path.join(rootDir, 'dist'),
        '/FTrainingTeachingSystem-Setup',
        installerScript
      ],
      {
        cwd: rootDir,
        stdio: 'inherit',
        env: {
          ...process.env,
          TAURI_TARGET_DIR: targetDir,
          APP_VERSION: require(path.join(tauriDir, 'package.json')).version
        }
      }
    )

    if (result.status !== 0) {
      throw new Error(`InnoSetup 编译失败，退出码: ${result.status}`)
    }

    log('\n✅ InnoSetup 编译成功！', 'success')

    const outputFiles = fs.readdirSync(path.join(rootDir, 'dist'))
      .filter(f => f.includes('TrainingTeachingSystem') && f.endsWith('.exe'))

    if (outputFiles.length > 0) {
      log('📦 生成的安装包:', 'success')
      outputFiles.forEach(f => {
        const size = (fs.statSync(path.join(rootDir, 'dist', f)).size / 1024 / 1024).toFixed(2)
        log(`   💾 ${f} (${size} MB)`, 'info')
      })
    }

    return true

  } catch (error) {
    log(`\n❌ InnoSetup 编译错误: ${error.message}`, 'error')
    process.exit(1)
  }
}

function signInstaller() {
  const certThumbprint = process.env.CERTIFICATE_THUMBPRINT
  const timestampUrl = process.env.TIMESTAMP_URL || 'http://timestamp.digicert.com'

  if (!certThumbprint) {
    log('\n⏭️ 跳过数字签名（未配置证书）', 'warning')
    log('   设置环境变量 CERTIFICATE_THUMBPRINT 以启用签名', 'warning')
    return false
  }

  log('\n🔐 正在对安装包进行数字签名...', 'info')

  try {
    const signTool = '"C:\\Program Files (x86)\\Windows Kits\\10\\bin\\10.0.22621.0\\x64\\signtool.exe"'
    const installerPath = path.join(rootDir, 'dist/TrainingTeachingSystem-Setup.exe')

    if (!fs.existsSync(installerPath)) {
      throw new Error('安装包文件未找到')
    }

    execSync(
      `${signTool} sign /fd SHA256 /tr ${timestampUrl} /td SHA256 /sha1 ${certThumbprint} "${installerPath}"`,
      { stdio: 'inherit', cwd: rootDir }
    )

    log('✅ 数字签名成功！', 'success')
    return true

  } catch (error) {
    log(`\n❌ 数字签名失败: ${error.message}`, 'error')
    return false
  }
}

function main() {
  const args = process.argv.slice(2)
  const skipCheck = args.includes('--skip-check')
  const signOnly = args.includes('--sign-only')

  log(`\n🎯 模式: ${signOnly ? '仅签名' : '完整构建'}`, 'info')

  if (!signOnly) {
    if (!skipCheck) {
      checkPrerequisites()
    }

    buildInnoSetup()
  }

  signInstaller()

  log('\n🎉 全部完成！', 'success')
  log('📂 安装包位置: dist/TrainingTeachingSystem-Setup.exe\n', 'success')
}

main()
