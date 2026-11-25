import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const filePath = path.join(__dirname, 'vocationalKnowledge.js');

let content = fs.readFileSync(filePath, 'utf-8');

// 修复字符串中的换行符：将字符串内的实际换行符替换为 \n
// 匹配格式：['key', 'value'] 中的 value 部分
content = content.replace(/\['([^']*)',\s*'([^']*)'\]/g, (match, key, value) => {
  // 将 value 中的换行符替换为 \n
  const escapedValue = value.replace(/\n/g, '\\n');
  return `['${key}', '${escapedValue}']`;
});

fs.writeFileSync(filePath, content, 'utf-8');
console.log('已修复 vocationalKnowledge.js 中的换行符问题');
