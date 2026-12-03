#!/usr/bin/env node

const { execSync, spawnSync } = require('child_process')
const path = require('path')
const fs = require('fs')

console.log('\n🔧 实训教学系统 - 多端安装包编译脚本 v2.0')
console.log('='.repeat(50))

const rootDir = path.resolve(__dirname, '../..')
const tauriDir = path.resolve(__dirname, '..')

function resolveTargetDir() {
  const candidates = [
    path.join(tauriDir, 'target/release'),
    path.join(tauriDir, 'src-tauri/target/release')
  ]
  const found = candidates.find(dir => fs.existsSync(dir))
  return found || candidates[0]
}

const targetDir = resolveTargetDir()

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

function resolveIscc() {
  try {
    const out = execSync('where ISCC', { stdio: 'pipe', encoding: 'utf8' })
    const first = out.split(/\r?\n/).find(line => line.trim())
    if (first && fs.existsSync(first.trim())) {
      return first.trim()
    }
  } catch (e) {
    // PATH 中未找到
  }

  const candidates = [
    'C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe',
    'C:\\Program Files\\Inno Setup 6\\ISCC.exe',
    'C:\\Program Files (x86)\\Inno Setup 5\\ISCC.exe',
    'C:\\Program Files\\Inno Setup 5\\ISCC.exe'
  ]
  return candidates.find(p => fs.existsSync(p)) || null
}

// 定义所有安装包（教师端 / 学生端 / 接收端 / 授权端 / 扩展补丁包）
const installers = [
  { name: '教师端', script: 'installer-teacher.iss', output: 'TrainingTeachingSystem-Teacher-Setup-2.0.0.exe' },
  { name: '学生端', script: 'installer-student.iss', output: 'TrainingTeachingSystem-Student-Setup-2.0.0.exe' },
  { name: '接收端', script: 'installer-receiver.iss', output: 'TrainingTeachingSystem-Receiver-Setup-2.0.0.exe' },
  { name: '授权端', script: 'installer-license.iss', output: 'TrainingTeachingLicense-Setup-2.0.0.exe' },
  { name: '扩展补丁包', script: 'installer-patch.iss', output: 'TrainingTeachingSystem-Patch-Setup-2.0.0.exe' }
]

function checkPrerequisites() {
  log('\n📋 检查前置条件...', 'info')

  const errors = []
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
      .filter(f => f.endsWith('.exe') && f.includes('training-teaching'))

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

  // 检查所有 iss 脚本
  installers.forEach(installer => {
    const scriptPath = path.join(rootDir, installer.script)
    if (!fs.existsSync(scriptPath)) {
      errors.push(`❌ 安装脚本未找到: ${installer.script}`)
    } else {
      log(`✅ 找到安装脚本: ${installer.script}`, 'success')
    }
  })

  if (errors.length > 0) {
    log('\n❌ 前置条件检查失败:', 'error')
    errors.forEach(err => log(`   ${err}`, 'error'))
    process.exit(1)
  }

  log('\n✅ 所有前置条件检查通过', 'success')
  return iscc
}

function buildInstaller(iscc, installer) {
  const scriptPath = path.join(rootDir, installer.script)
  log(`\n📦 编译 ${installer.name} 安装包...`, 'info')

  try {
    // 使用 spawnSync 直接调用，避免路径空格问题
    const result = spawnSync(iscc, [scriptPath], {
      cwd: rootDir,
      shell: false,
      stdio: 'inherit',
      windowsHide: false
    })

    if (result.status === 0) {
      const outputPath = path.join(rootDir, installer.output)
      if (fs.existsSync(outputPath)) {
        const size = (fs.statSync(outputPath).size / 1024 / 1024).toFixed(2)
        log(`✅ ${installer.name} 安装包编译成功: ${installer.output} (${size} MB)`, 'success')
        return true
      } else {
        log(`❌ ${installer.name} 安装包未生成: ${outputPath}`, 'error')
        return false
      }
    } else {
      log(`❌ ${installer.name} 安装包编译失败 (退出码: ${result.status})`, 'error')
      return false
    }
  } catch (e) {
    log(`❌ ${installer.name} 安装包编译异常: ${e.message}`, 'error')
    return false
  }
}

function main() {
  console.log('\n🔧 实训教学系统 - 多端安装包编译脚本')
  console.log('='.repeat(50))

  const iscc = checkPrerequisites()

  log('\n🚀 开始编译所有安装包...', 'info')

  const results = []
  installers.forEach(installer => {
    const success = buildInstaller(iscc, installer)
    results.push({ name: installer.name, success })
  })

  // 输出汇总
  log('\n' + '='.repeat(50), 'info')
  log('📊 编译结果汇总:', 'info')
  console.log('='.repeat(50))

  let successCount = 0
  results.forEach(r => {
    if (r.success) {
      log(`   ✅ ${r.name}: 成功`, 'success')
      successCount++
    } else {
      log(`   ❌ ${r.name}: 失败`, 'error')
    }
  })

  console.log('='.repeat(50))
  log(`\n总计: ${successCount}/${results.length} 个安装包编译成功`, successCount === results.length ? 'success' : 'warning')

  if (successCount < results.length) {
    process.exit(1)
  }
}

main()
