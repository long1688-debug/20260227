const fs = require("fs");
const content = fs.readFileSync("f:/20260227/tauri-app/src/composables/useRtspPlayer.js", "utf8");

// Try to find lines with potential JSX syntax
const lines = content.split("\n");
for (let i = 0; i < lines.length; i++) {
  // Look for JSX-like patterns: <ComponentName ...> outside of strings
  const line = lines[i];
  if (line.match(/return\s*\(\s*$/) || line.match(/^\s*<[A-Z]/)) {
    console.log(`Line ${i+1}: ${line.trim()}`);
  }
}

// Also check for unclosed brackets
let parenCount = 0;
let braceCount = 0;
let bracketCount = 0;
let inTemplate = false;
let inString = false;
let stringChar = "";

for (let i = 0; i < lines.length; i++) {
  const line = lines[i];
  for (let j = 0; j < line.length; j++) {
    const ch = line[j];
    const prev = j > 0 ? line[j-1] : "";
    if (inString) {
      if (ch === stringChar && prev !== "\\") inString = false;
      continue;
    }
    if (inTemplate) {
      if (ch === "`") inTemplate = false;
      continue;
    }
    if (ch === "'" || ch === '"') { inString = true; stringChar = ch; continue; }
    if (ch === "`") { inTemplate = true; continue; }
    if (ch === "(") parenCount++;
    if (ch === ")") parenCount--;
    if (ch === "{") braceCount++;
    if (ch === "}") braceCount--;
    if (ch === "[") bracketCount++;
    if (ch === "]") bracketCount--;
  }
  if (i < 20 || (parenCount < 0 || braceCount < 0 || bracketCount < 0)) {
    console.log(`Line ${i+1}: p=${parenCount} b=${braceCount} br=${bracketCount}`);
  }
}
console.log(`Final: p=${parenCount} b=${braceCount} br=${bracketCount}`);
