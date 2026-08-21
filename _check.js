const fs = require('fs');
const code = fs.readFileSync('f:/20260227/tauri-app/src/utils/backgroundSegmentationNative.js', 'utf8');

let brace = 0, paren = 0, bracket = 0;
let inStr = false, strCh = '';
let inLineComment = false, inBlockComment = false;

for (let i = 0; i < code.length; i++) {
  const ch = code[i];
  const next = code[i + 1];
  const prev = code[i - 1];

  if (inLineComment) {
    if (ch === '\n') inLineComment = false;
    continue;
  }
  if (inBlockComment) {
    if (ch === '*' && next === '/') { inBlockComment = false; i++; }
    continue;
  }
  if (inStr) {
    if (ch === strCh && prev !== '\\') inStr = false;
    continue;
  }
  if (ch === '/' && next === '/') { inLineComment = true; i++; continue; }
  if (ch === '/' && next === '*') { inBlockComment = true; i++; continue; }
  if (ch === '"' || ch === "'" || ch === '`') { inStr = true; strCh = ch; continue; }

  if (ch === '{') brace++;
  else if (ch === '}') brace--;
  else if (ch === '(') paren++;
  else if (ch === ')') paren--;
  else if (ch === '[') bracket++;
  else if (ch === ']') bracket--;
}

console.log('brace:', brace, 'paren:', paren, 'bracket:', bracket);
if (brace === 0 && paren === 0 && bracket === 0) {
  console.log('✅ 括号平衡 OK');
} else {
  console.log('❌ 括号不平衡!');
}
console.log('lines:', code.split('\n').length);
console.log('last 80 chars:', JSON.stringify(code.slice(-80)));
