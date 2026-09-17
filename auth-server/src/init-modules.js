const axios = require('axios');
const crypto = require('crypto');
const AUTH_SERVER_URL = 'http://localhost:3001';

// 模块配置 - 包含安全设置
const modules = [
  {
    name: 'video-management',
    type: 'video_management',
    description: '视频管理系统',
    admin_user: 'admin',
    admin_password: 'admin123',
    security: {
      enableDevToolsProtection: true,
      enableCodeObfuscation: true,
      enableRequestSigning: true,
      allowedOrigins: ['http://localhost:5174', 'http://localhost:5173']
    }
  },
  {
    name: 'teacher-client',
    type: 'teacher',
    description: '教师端',
    admin_user: 'teacher_admin',
    admin_password: 'teacher123',
    security: {
      enableDevToolsProtection: true,
      enableCodeObfuscation: true,
      enableRequestSigning: true,
      allowedOrigins: ['http://localhost:5174']
    }
  },
  {
    name: 'server',
    type: 'server',
    description: '服务端',
    admin_user: 'server_admin',
    admin_password: 'server123',
    security: {
      enableDevToolsProtection: false,
      enableCodeObfuscation: false,
      enableRequestSigning: true,
      allowedOrigins: []
    }
  },
  {
    name: 'student-client',
    type: 'student',
    description: '学生端（预留）',
    admin_user: 'student_admin',
    admin_password: 'student123',
    security: {
      enableDevToolsProtection: true,
      enableCodeObfuscation: true,
      enableRequestSigning: true,
      allowedOrigins: ['http://localhost:5174']
    }
  },
  {
    name: 'admin-panel',
    type: 'admin',
    description: '管理端（预留）',
    admin_user: 'super_admin',
    admin_password: 'super123',
    security: {
      enableDevToolsProtection: false,
      enableCodeObfuscation: false,
      enableRequestSigning: true,
      allowedOrigins: ['http://localhost:5174']
    }
  }
];

// 生成请求签名
function generateSignature(moduleSecret, method, url, body) {
  const timestamp = Date.now().toString();
  const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;
  const signature = crypto.createHmac('sha256', moduleSecret).update(data).digest('hex');
  return { signature, timestamp };
}

async function initModules() {
  console.log('========================================');
  console.log('  统一认证服务器 - 模块初始化');
  console.log('========================================\n');

  const registeredModules = [];

  for (const module of modules) {
    try {
      console.log(`正在注册: ${module.name} (${module.description})`);

      const response = await axios.post(`${AUTH_SERVER_URL}/api/modules/register`, module);

      console.log(`✓ 注册成功`);
      console.log(`  模块ID: ${response.data.data.module_id}`);
      console.log(`  API Key: ${response.data.data.api_key}`);
      console.log(`  API Secret: ${response.data.data.api_secret}`);
      console.log(`  安全配置:`);
      console.log(`    - 防调试保护: ${module.security.enableDevToolsProtection ? '启用' : '禁用'}`);
      console.log(`    - 代码混淆: ${module.security.enableCodeObfuscation ? '启用' : '禁用'}`);
      console.log(`    - 请求签名: ${module.security.enableRequestSigning ? '启用' : '禁用'}`);
      console.log('');

      registeredModules.push({
        ...module,
        moduleId: response.data.data.module_id,
        apiKey: response.data.data.api_key,
        apiSecret: response.data.data.api_secret
      });
    } catch (error) {
      if (error.response && error.response.status === 400) {
        console.log(`⚠ ${module.name} 已存在，跳过注册\n`);
      } else {
        console.log(`✗ ${module.name} 注册失败: ${error.message}\n`);
      }
    }
  }

  console.log('\n========================================');
  console.log('  模块注册完成');
  console.log('========================================\n');

  console.log('登录信息：');
  console.log('┌─────────────────────┬──────────────────┬──────────────┐');
  console.log('│ 模块                │ 用户名           │ 密码         │');
  console.log('├─────────────────────┼──────────────────┼──────────────┤');
  console.log('│ 视频管理系统        │ admin            │ admin123     │');
  console.log('│ 教师端              │ teacher_admin    │ teacher123   │');
  console.log('│ 服务端              │ server_admin     │ server123    │');
  console.log('│ 学生端（预留）      │ student_admin    │ student123   │');
  console.log('│ 管理端（预留）      │ super_admin      │ super123     │');
  console.log('└─────────────────────┴──────────────────┴──────────────┘\n');

  console.log('安全特性：');
  console.log('✓ 请求签名验证 - 防止请求篡改');
  console.log('✓ IP限流保护 - 防止暴力攻击');
  console.log('✓ 登录尝试限制 - 防止密码爆破');
  console.log('✓ Token指纹验证 - 防止Token盗用');
  console.log('✓ 代码混淆保护 - 防止反编译');
  console.log('✓ 防调试保护 - 防止开发者工具分析\n');

  // 保存模块配置到文件
  const fs = require('fs');
  const path = require('path');
  const configPath = path.join(__dirname, '..', 'config', 'modules.json');
  const configDir = path.dirname(configPath);

  if (!fs.existsSync(configDir)) {
    fs.mkdirSync(configDir, { recursive: true });
  }

  fs.writeFileSync(configPath, JSON.stringify(registeredModules, null, 2));
  console.log(`✓ 模块配置已保存到: ${configPath}\n`);
}

// 运行初始化
initModules().catch(console.error);
