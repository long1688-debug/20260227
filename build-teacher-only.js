const { spawnSync } = require('child_process')
const path = require('path')
const fs = require('fs')

const rootDir = 'F:\\20260227'
const iscc = 'C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe'
const scriptPath = path.join(rootDir, 'installer-teacher.iss')

console.log('编译教师端安装包...\n')

const result = spawnSync(iscc, [scriptPath], {
  cwd: rootDir,
  shell: false,
  stdio: 'inherit'
})

if (result.status === 0) {
  const outputPath = path.join(rootDir, 'TrainingTeachingSystem-Teacher-Setup-2.0.0.exe')
  if (fs.existsSync(outputPath)) {
    const size = (fs.statSync(outputPath).size / 1024 / 1024).toFixed(2)
    console.log(`\n✅ 教师端安装包编译成功: TrainingTeachingSystem-Teacher-Setup-2.0.0.exe (${size} MB)`)
  } else {
    console.log('\n❌ 安装包未生成')
    process.exit(1)
  }
} else {
  console.log(`\n❌ 编译失败 (退出码: ${result.status})`)
  process.exit(1)
}
