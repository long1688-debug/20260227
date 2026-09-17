#!/usr/bin/env node

import https from 'https';
import http from 'http';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const HF_MIRROR = 'https://hf-mirror.com';

const MODELS = {
  'qwen2.5-0.5b': {
    name: 'Qwen2.5-0.5B-Instruct-ONNX',
    description: '轻量级中文模型，约 300MB (Apache 2.0)',
    license: 'Apache 2.0',
    repo: 'onnx-community/Qwen2.5-0.5B-Instruct-ONNX',
    hfUrl: 'https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct-ONNX',
    files: [
      {
        path: 'q4f16/decoder_model.onnx',
        filename: 'model.onnx'
      },
      {
        path: 'tokenizer.json',
        filename: 'tokenizer.json'
      },
      {
        path: 'config.json',
        filename: 'config.json'
      }
    ]
  },
  'qwen2.5-1.5b': {
    name: 'Qwen2.5-1.5B-Instruct-ONNX',
    description: '中等中文模型，约 900MB (Apache 2.0)',
    license: 'Apache 2.0',
    repo: 'onnx-community/Qwen2.5-1.5B-Instruct-ONNX',
    hfUrl: 'https://huggingface.co/onnx-community/Qwen2.5-1.5B-Instruct-ONNX',
    files: [
      {
        path: 'q4f16/decoder_model.onnx',
        filename: 'model.onnx'
      },
      {
        path: 'tokenizer.json',
        filename: 'tokenizer.json'
      },
      {
        path: 'config.json',
        filename: 'config.json'
      }
    ]
  }
};

function downloadFile(url, destPath, onProgress) {
  return new Promise((resolve, reject) => {
    const protocol = url.startsWith('https') ? https : http;

    const options = {
      headers: {
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36'
      },
      timeout: 30000
    };

    protocol.get(url, options, (response) => {
      if (response.statusCode === 302 || response.statusCode === 301) {
        downloadFile(response.headers.location, destPath, onProgress)
          .then(resolve)
          .catch(reject);
        return;
      }

      if (response.statusCode !== 200) {
        reject(new Error(`下载失败: HTTP ${response.statusCode}`));
        return;
      }

      const totalSize = parseInt(response.headers['content-length'], 10);
      let downloadedSize = 0;

      const fileStream = fs.createWriteStream(destPath);

      response.on('data', (chunk) => {
        downloadedSize += chunk.length;
        if (onProgress && totalSize) {
          onProgress(downloadedSize, totalSize);
        }
      });

      response.pipe(fileStream);

      fileStream.on('finish', () => {
        fileStream.close();
        resolve();
      });

      fileStream.on('error', (err) => {
        fs.unlink(destPath, () => { });
        reject(err);
      });
    }).on('error', (err) => {
      reject(err);
    });
  });
}

async function downloadModel(modelId) {
  const model = MODELS[modelId];
  if (!model) {
    console.error(`❌ 未知的模型: ${modelId}`);
    console.log('可用模型:', Object.keys(MODELS).join(', '));
    process.exit(1);
  }

  const modelDir = path.join(__dirname, '..', 'models', 'qa-model');

  if (!fs.existsSync(modelDir)) {
    fs.mkdirSync(modelDir, { recursive: true });
  }

  console.log(`\n📦 开始下载 ${model.name}`);
  console.log(`📝 ${model.description}`);
  console.log(`📜 许可证: ${model.license}`);
  console.log(`🔗 仓库: ${model.repo}\n`);

  for (const file of model.files) {
    const destPath = path.join(modelDir, file.filename);

    if (fs.existsSync(destPath)) {
      const stats = fs.statSync(destPath);
      const sizeMB = (stats.size / 1024 / 1024).toFixed(1);
      console.log(`✅ ${file.filename} 已存在 (${sizeMB}MB)，跳过`);
      continue;
    }

    const url = `${HF_MIRROR}/${model.repo}/resolve/main/${file.path}`;
    const hfUrl = `https://huggingface.co/${model.repo}/resolve/main/${file.path}`;
    console.log(`⬇️  下载 ${file.filename}...`);
    console.log(`   镜像: ${url}`);
    console.log(`   官方: ${hfUrl}\n`);

    try {
      await downloadFile(
        url,
        destPath,
        (downloaded, total) => {
          const percent = ((downloaded / total) * 100).toFixed(1);
          const downloadedMB = (downloaded / 1024 / 1024).toFixed(1);
          const totalMB = (total / 1024 / 1024).toFixed(1);
          process.stdout.write(`\r   进度: ${percent}% (${downloadedMB}MB / ${totalMB}MB)`);
        }
      );

      const stats = fs.statSync(destPath);
      const sizeMB = (stats.size / 1024 / 1024).toFixed(1);
      console.log(`\n✅ ${file.filename} 下载完成 (${sizeMB}MB)\n`);
    } catch (error) {
      console.error(`\n❌ ${file.filename} 下载失败: ${error.message}`);
      console.log('\n💡 手动下载指南:');
      console.log('   1. 访问官方仓库: ' + model.hfUrl);
      console.log('   2. 下载以下文件:');
      model.files.forEach(f => {
        console.log(`      - ${f.filename} (路径: ${f.path})`);
      });
      console.log('   3. 将文件保存到: ' + modelDir);
      console.log('\n🔄 或使用代理下载:');
      console.log('   set HTTPS_PROXY=http://127.0.0.1:7890');
      console.log('   node scripts/download-model.js ' + modelId);
      process.exit(1);
    }
  }

  console.log('🎉 所有文件下载完成！');
  console.log(`📁 模型位置: ${modelDir}`);
  console.log('\n💡 现在可以运行 npm run dev 启动应用');
}

function showHelp() {
  console.log(`
📦 ONNX 模型下载工具（免费开源模型）

用法:
  node scripts/download-model.js <model-id>

可用模型:
${Object.entries(MODELS).map(([id, model]) =>
    `  ${id.padEnd(15)} ${model.name} - ${model.description}`
  ).join('\n')}

示例:
  node scripts/download-model.js qwen2.5-0.5b
  node scripts/download-model.js qwen2.5-1.5b

代理设置:
  set HTTPS_PROXY=http://127.0.0.1:7890
  `);
}

const modelId = process.argv[2];

if (!modelId || modelId === '--help' || modelId === '-h') {
  showHelp();
  process.exit(0);
}

downloadModel(modelId).catch((error) => {
  console.error('❌ 下载失败:', error.message);
  process.exit(1);
});
