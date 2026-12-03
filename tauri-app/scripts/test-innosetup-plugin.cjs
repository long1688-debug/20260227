#!/usr/bin/env node

const { execSync } = require('child_process')
const path = require('path')
const fs = require('fs')

console.log('\n🧪 Tauri-InnoSetup Plugin Test Suite')
console.log('='.repeat(50))

const testResults = []

function runTest(name, fn) {
  try {
    console.log(`\n🔍 测试: ${name}`)
    fn()
    testResults.push({ name, passed: true })
    console.log(`   ✅ 通过`)
  } catch (error) {
    testResults.push({ name, passed: false, error: error.message })
    console.log(`   ❌ 失败: ${error.message}`)
  }
}

function assert(condition, message) {
  if (!condition) throw new Error(message || '断言失败')
}

runTest('脚本文件存在', () => {
  const scriptPath = path.join(__dirname, 'build-innosetup.cjs')
  assert(fs.existsSync(scriptPath), 'build-innosetup.cjs 不存在')
})

runTest('package.json 包含新命令', () => {
  const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '../package.json'), 'utf8'))

  const requiredScripts = [
    'innosetup:build',
    'innosetup:build:skip-check',
    'innosetup:sign',
    'build:full',
    'build:full:signed'
  ]

  requiredScripts.forEach(script => {
    assert(pkg.scripts[script], `缺少命令: ${script}`)
  })
})

runTest('InnoSetup 脚本路径正确', () => {
  const rootDir = path.resolve(__dirname, '../..')
  const installerScript = path.join(rootDir, 'installer-teacher.iss')
  assert(fs.existsSync(installerScript), `InnoSetup 脚本不存在: ${installerScript}`)
})

runTest('文档文件已创建', () => {
  const readme = path.join(__dirname, '../INNOSETUP_INTEGRATION.md')
  assert(fs.existsSync(readme), 'INNOSETUP_INTEGRATION.md 不存在')
})

runTest('GitHub Actions 工作流已更新', () => {
  const rootDir = path.resolve(__dirname, '../..')
  const workflowPath = path.join(rootDir, '.github/workflows/build-and-test.yml')
  assert(fs.existsSync(workflowPath), '工作流文件不存在')

  const content = fs.readFileSync(workflowPath, 'utf8')
  assert(content.includes('innosetup:build'), '工作流未使用新插件命令')
  assert(content.includes('Tauri-InnoSetup Plugin'), '工作流未包含插件标识')
})

runTest('Node.js 版本兼容性', () => {
  const version = process.version
  const majorVersion = parseInt(version.slice(1).split('.')[0])
  assert(majorVersion >= 14, `需要 Node.js >= 14，当前版本: ${version}`)
  console.log(`   ℹ️ Node.js 版本: ${version}`)
})

runTest('依赖模块可用', () => {
  try {
    require('child_process')
    require('path')
    require('fs')
  } catch (error) {
    throw new Error(`依赖模块加载失败: ${error.message}`)
  }
})

runTest('环境变量配置检查', () => {
  const envVars = [
    'CERTIFICATE_THUMBPINT',
    'TIMESTAMP_URL'
  ]

  envVars.forEach(envVar => {
    const value = process.env[envVar]
    if (value) {
      console.log(`   ℹ️ ${envVar} = 已配置`)
    } else {
      console.log(`   ⚠️ ${envVar} = 未配置（可选）`)
    }
  })
})

console.log('\n' + '='.repeat(50))
console.log('📊 测试结果汇总:')
console.log('-'.repeat(50))

const passed = testResults.filter(r => r.passed).length
const failed = testResults.filter(r => !r.passed).length

testResults.forEach(result => {
  const icon = result.passed ? '✅' : '❌'
  console.log(`${icon} ${result.name}`)
  if (!result.passed) {
    console.log(`   原因: ${result.error}`)
  }
})

console.log('-'.repeat(50))
console.log(`总计: ${testResults.length} 个测试 | ✅ 通过: ${passed} | ❌ 失败: ${failed}`)

if (failed > 0) {
  console.log('\n⚠️ 部分测试失败，请检查上述错误信息')
  process.exit(1)
} else {
  console.log('\n🎉 所有测试通过！Tauri-InnoSetup 插件已就绪')
  console.log('\n📖 使用方法:')
  console.log('   npm run build:full          # 完整构建（推荐）')
  console.log('   npm run innosetup:build     # 仅构建安装包')
  console.log('   node scripts/test-innosetup-plugin.js  # 运行此测试')
}
