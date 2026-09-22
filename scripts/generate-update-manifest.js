/**
 * 生成 Tauri Updater 更新清单 (latest-update.json)
 *
 * 使用方法:
 *   node scripts/generate-update-manifest.js --version 2.0.1 --path ./dist/TrainingTeachingSystem-Setup-2.0.1.exe
 *
 * 此脚本应在 GitHub Actions 的 release job 中自动执行
 */

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

// 解析命令行参数
const args = process.argv.slice(2);
const params = {};
args.forEach(arg => {
  const [key, value] = arg.replace('--', '').split('=');
  params[key] = value;
});

// 必需参数
const version = params.version || process.env.APP_VERSION || '2.0.0';
const installerPath = params.path || params.installer;
const platform = params.platform || 'windows-x86_64';
const pubkey = params.pubkey || 'dW50cnVzdGVkIGNvbnRlbnQ=';

if (!installerPath) {
  console.error('❌ 错误: 必须指定安装包路径 (--path)');
  console.log('');
  console.log('用法:');
  console.log('  node generate-update-manifest.js --version 2.0.1 --path ./installer.exe');
  console.log('');
  console.log('环境变量:');
  console.log('  APP_VERSION - 应用版本号（可选）');
  process.exit(1);
}

// 验证安装包存在
if (!fs.existsSync(installerPath)) {
  console.error(`❌ 错误: 安装包不存在: ${installerPath}`);
  process.exit(1);
}

try {
  // 计算文件 SHA256 哈希
  const fileBuffer = fs.readFileSync(installerPath);
  const hashSum = crypto.createHash('sha256');
  hashSum.update(fileBuffer);
  const sha256 = hashSum.digest('hex');

  // 获取文件大小
  const stats = fs.statSync(installerPath);
  const sizeBytes = stats.size;
  const sizeMB = (sizeBytes / (1024 * 1024)).toFixed(2);

  // 获取当前日期
  const pubDate = new Date().toISOString();

  // 构建更新清单对象
  const updateManifest = {
    version: version,
    notes: `## 实训教学系统 v${version}\n\n### ✨ 新功能\n- 自动更新机制\n- 增强的诊断工具\n- 性能优化\n\n### 🔧 改进\n- 修复已知问题\n- 提升稳定性\n\n### 📋 系统要求\n- Windows 10 (21H2+) 或 Windows 11\n- 至少 4 GB RAM`,
    pub_date: pubDate,
    platforms: {
      [platform]: {
        signature: sha256,
        url: `https://github.com/${process.env.GITHUB_REPOSITORY || 'owner/repo'}/releases/download/v${version}/TrainingTeachingSystem-Setup-${version}.exe`
      }
    }
  };

  // 输出 JSON 到 stdout 和文件
  const jsonString = JSON.stringify(updateManifest, null, 2);
  const outputPath = path.join(path.dirname(installerPath), 'latest-update.json');

  fs.writeFileSync(outputPath, jsonString, 'utf-8');

  console.log('');
  console.log('✅ 更新清单生成成功！');
  console.log('');
  console.log(`📦 版本: ${version}`);
  console.log(`📏 大小: ${sizeMB} MB (${sizeBytes} bytes)`);
  console.log(`🔐 SHA256: ${sha256}`);
  console.log(`📄 输出文件: ${outputPath}`);
  console.log('');
  console.log('--- 更新清单预览 ---');
  console.log(jsonString);

} catch (error) {
  console.error('❌ 生成更新清单失败:', error.message);
  process.exit(1);
}
