const https = require('https');
const fs = require('fs');
const path = require('path');

console.log('=== 下载 WebView2 Runtime 安装器 ===\n');

const url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124701';
const outputPath = 'F:\\20260227\\tauri-app\\src-tauri\\MicrosoftEdgeWebView2RuntimeInstaller.exe';

console.log('下载地址:', url);
console.log('保存路径:', outputPath);
console.log('\n开始下载...\n');

const file = fs.createWriteStream(outputPath);

https.get(url, (response) => {
  // 处理重定向
  if (response.statusCode === 302 || response.statusCode === 301) {
    const redirectUrl = response.headers.location;
    console.log('重定向到:', redirectUrl);
    
    https.get(redirectUrl, (redirectResponse) => {
      if (redirectResponse.statusCode === 200) {
        const totalSize = parseInt(redirectResponse.headers['content-length'], 10);
        let downloadedSize = 0;
        
        redirectResponse.pipe(file);
        
        file.on('finish', () => {
          file.close();
          const sizeMB = (totalSize / 1024 / 1024).toFixed(2);
          console.log(`\n✅ 下载成功: ${sizeMB} MB`);
          console.log('保存路径:', outputPath);
        });
        
        file.on('error', (err) => {
          console.error('❌ 保存文件失败:', err.message);
        });
      } else {
        console.error('❌ 下载失败: HTTP', redirectResponse.statusCode);
      }
    });
  } else if (response.statusCode === 200) {
    const totalSize = parseInt(response.headers['content-length'], 10);
    let downloadedSize = 0;
    
    response.pipe(file);
    
    file.on('finish', () => {
      file.close();
      const sizeMB = (totalSize / 1024 / 1024).toFixed(2);
      console.log(`\n✅ 下载成功: ${sizeMB} MB`);
      console.log('保存路径:', outputPath);
    });
    
    file.on('error', (err) => {
      console.error('❌ 保存文件失败:', err.message);
    });
  } else {
    console.error('❌ 下载失败: HTTP', response.statusCode);
  }
}).on('error', (err) => {
  console.error('❌ 下载失败:', err.message);
});
