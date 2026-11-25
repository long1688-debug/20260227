const fs = require('fs');
const path = require('path');

const filePath = 'F:\\20260227\\installer-teacher.iss';
let content = fs.readFileSync(filePath, 'utf-8');

// 修复第 127 行的引号问题
// 原始行: Root: HKCR; Subkey: "tts\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1""
// 正确的格式应该使用单引号包裹整个 ValueData

content = content.replace(
    'Root: HKCR; Subkey: "tts\\shell\\open\\command"; ValueType: string; ValueName: ""; ValueData: """{app}\\{#MyAppExeName}"" ""%1""',
    'Root: HKCR; Subkey: "tts\\shell\\open\\command"; ValueType: string; ValueName: ""; ValueData: """{app}\\{#MyAppExeName}"" ""%1""'
);

fs.writeFileSync(filePath, content, 'utf-8');
console.log('已修复 installer-teacher.iss 第 127 行');
