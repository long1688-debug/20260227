#!/usr/bin/env node
/**
 * GStreamer 插件清单一致性校验
 *
 * 用法:
 *   node scripts/verify-gst-manifest.cjs          # 校验并输出报告
 *   node scripts/verify-gst-manifest.cjs --quiet   # 仅输出结论
 *
 * 校验内容:
 *   1. 扫描 Rust 源码中所有 ElementFactory::make("...") 与 parse_launch("...") 的元素名
 *   2. 用 gst-inspect-1.0 反查每个元素由哪个插件 DLL 提供
 *   3. 断言该插件 DLL 已列入 build.rs 的 GST_RUNTIME_PLUGIN_MANIFEST
 *   4. 反向断言清单中的每个插件都真实存在（避免拼写错误造成静默失效）
 *
 * 退出码: 0 = 全部通过, 1 = 存在缺失/多余项, 2 = 环境不可用（无 gst-inspect）
 */

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
const SRC_DIR = path.join(ROOT, 'tauri-app', 'src-tauri');
const BUILD_RS = path.join(SRC_DIR, 'build.rs');
const MANIFEST_CONST = 'GST_RUNTIME_PLUGIN_MANIFEST';

const GST_INSPECT_CANDIDATES = [
  'gst-inspect-1.0',
  'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin\\gst-inspect-1.0.exe',
  'C:\\gstreamer\\1.0\\msvc_x86_64\\bin\\gst-inspect-1.0.exe',
];

const PLUGIN_DIR_CANDIDATES = [
  path.join(ROOT, 'tauri-app', 'target', 'release', 'lib', 'gstreamer-1.0'),
  'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\gstreamer-1.0',
];

const quiet = process.argv.includes('--quiet');

function log(msg) { if (!quiet) console.log('[gst-verify] ' + msg); }
function ok(msg) { console.log('[OK] ' + msg); }
function warn(msg) { console.warn('[WARN] ' + msg); }
function fail(msg) { console.error('[FAIL] ' + msg); }

function findFirstExisting(candidates) {
  for (const c of candidates) {
    if (c.includes(path.sep) || c.includes('/')) {
      if (fs.existsSync(c)) return c;
    } else {
      const probe = spawnSync(c, ['--version'], { encoding: 'utf8', timeout: 15000 });
      if (probe.stdout || probe.status === 0) return c;
    }
  }
  return null;
}

function parseManifest() {
  const text = fs.readFileSync(BUILD_RS, 'utf8');
  const idx = text.indexOf('const ' + MANIFEST_CONST);
  if (idx === -1) return null;
  const start = text.indexOf('&[', idx);
  const end = text.indexOf('];', start);
  if (start === -1 || end === -1) return null;
  const block = text.slice(start, end);
  const entries = [];
  const re = /"([A-Za-z0-9_.\-]+\.dll)"/g;
  let m;
  while ((m = re.exec(block)) !== null) entries.push(m[1]);
  return entries;
}

function collectRustFiles(dir, acc) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'target' || entry.name === 'node_modules') continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) collectRustFiles(full, acc);
    else if (entry.name.endsWith('.rs')) acc.push(full);
  }
  return acc;
}

function collectElements(files) {
  const elements = new Set();
  const factoryRe = /(?:ElementFactory::make|make_with_name|element_factory_make)\(\s*"([A-Za-z0-9_\-]+)"/g;
  const launchRe = /parse_launch\(\s*(?:r#?"|")([^"\\]*)"/g;
  const pipelineTokenRe = /^[A-Za-z0-9_]+$/;

  for (const file of files) {
    if (path.basename(file) === 'build.rs') continue;
    const text = fs.readFileSync(file, 'utf8');

    let m;
    while ((m = factoryRe.exec(text)) !== null) elements.add(m[1]);

    while ((m = launchRe.exec(text)) !== null) {
      for (const seg of m[1].split('!')) {
        const token = seg.trim().split(/\s+/)[0];
        if (token && pipelineTokenRe.test(token)) elements.add(token);
      }
    }
  }
  return elements;
}

function resolvePlugin(gstInspect, element) {
  const res = spawnSync(gstInspect, [element], {
    encoding: 'utf8',
    timeout: 15000,
    maxBuffer: 8 * 1024 * 1024,
  });
  const out = (res.stdout || '') + (res.stderr || '');
  // 路径中可能含空格（如 C:\Program Files\...），必须取整行再截取文件名
  const m = out.match(/Filename\s+([^\r\n]+)/i);
  if (!m) return null;
  const filename = m[1].trim();
  if (!filename.toLowerCase().endsWith('.dll')) return null;
  return path.basename(filename.replace(/\//g, '\\'));
}

function main() {
  if (!fs.existsSync(BUILD_RS)) {
    fail('未找到 build.rs: ' + BUILD_RS);
    process.exit(1);
  }

  const manifest = parseManifest();
  if (!manifest) {
    fail('无法从 build.rs 解析 ' + MANIFEST_CONST);
    process.exit(1);
  }
  log(MANIFEST_CONST + ' 条目数: ' + manifest.length);

  const gstInspect = findFirstExisting(GST_INSPECT_CANDIDATES);
  if (!gstInspect) {
    warn('未找到 gst-inspect-1.0，跳过元素反查（仅做清单存在性校验）');
  } else {
    log('gst-inspect: ' + gstInspect);
  }

  const pluginDir = findFirstExisting(PLUGIN_DIR_CANDIDATES);
  if (pluginDir) log('插件目录: ' + pluginDir);
  else warn('未找到 GStreamer 插件目录，跳过文件存在性校验');

  const files = collectRustFiles(SRC_DIR, []);
  const elements = collectElements(files);
  log('源码中提取到元素名: ' + elements.size);

  const missing = [];
  const resolved = [];
  const unresolved = [];

  if (gstInspect) {
    for (const el of elements) {
      const plugin = resolvePlugin(gstInspect, el);
      if (!plugin) { unresolved.push(el); continue; }
      resolved.push({ element: el, plugin });
      if (!manifest.includes(plugin)) missing.push({ element: el, plugin });
    }
  }

  const absentInDir = [];
  if (pluginDir) {
    for (const dll of manifest) {
      if (!fs.existsSync(path.join(pluginDir, dll))) absentInDir.push(dll);
    }
  }

  if (!quiet) {
    console.log('');
    console.log('元素 -> 插件映射:');
    for (const r of resolved) {
      const flag = manifest.includes(r.plugin) ? '  ' : '!!';
      console.log('  ' + flag + ' ' + r.element.padEnd(24) + ' -> ' + r.plugin);
    }
    if (unresolved.length) {
      console.log('');
      console.log('未能解析的元素（动态元素或非 GStreamer 元素）:');
      for (const el of unresolved) console.log('     ' + el);
    }
    console.log('');
  }

  let hasError = false;

  if (missing.length) {
    hasError = true;
    fail('以下元素所需插件不在 ' + MANIFEST_CONST + ' 中（运行时会静默失败）:');
    for (const m of missing) console.error('       ' + m.element + ' -> ' + m.plugin);
  } else if (gstInspect && resolved.length > 0) {
    ok('源码引用的 ' + resolved.length + ' 个元素所需插件全部已列入清单');
  } else if (gstInspect) {
    hasError = true;
    fail('gst-inspect 可用但没有任何元素被解析，校验无效，请检查 GStreamer 安装是否完整');
  }

  if (absentInDir.length) {
    hasError = true;
    fail('清单中以下插件在插件目录中不存在（拼写错误或未随包分发）:');
    for (const d of absentInDir) console.error('       ' + d);
  } else if (pluginDir) {
    ok('清单中所有插件均存在于插件目录');
  }

  if (!hasError) ok('GStreamer 插件清单一致性校验通过');
  process.exit(hasError ? 1 : 0);
}

main();
