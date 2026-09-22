#!/usr/bin/env node

const { execSync, spawnSync } = require('child_process')
const path = require('path')
const fs = require('fs')

console.log('\n🔧 Tauri-InnoSetup Integration Script v1.0')
console.log('='.repeat(50))

const rootDir = path.resolve(__dirname, '../..')
const tauriDir = path.resolve(__dirname, '..')
const targetDir = path.join(tauriDir, 'src-tauri/target/release')
const innoSetupPath = '"C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe"'
const installerScript = path.join(rootDir, 'installer-custom.iss')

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

function checkPrerequisites() {
  log('\n📋 检查前置条件...', 'info')

  const errors = []

  if (!fs.existsSync(installerScript)) {
    errors.push(`❌ InnoSetup 脚本未找到: ${installerScript}`)
  } else {
    log(`✅ 找到 InnoSetup 脚本: ${path.basename(installerScript)}`, 'success')
  }

  try {
    execSync(`where ISCC`, { stdio: 'pipe' })
    log('✅ InnoSetup 编译器已安装', 'success')
  } catch (e) {
    errors.push('❌ InnoSetup 编译器未安装 (ISCC.exe)')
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

  try {
    const result = spawnSync(
      'ISCC',
      [
        '/O' + path.join(rootDir, 'dist'),
        '/F"TrainingTeachingSystem-Setup"',
        installerScript
      ],
      {
        cwd: rootDir,
        shell: true,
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
