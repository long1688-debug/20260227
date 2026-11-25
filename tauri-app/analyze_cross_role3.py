
import re
import os
import json
from collections import defaultdict

SRC_DIR = os.path.abspath('src')
SEP = os.sep

role_entry_components = {
    'teacher': [
        'components/TeacherWindow.vue',
        'views/Students.vue', 'views/Logs.vue', 'views/Status.vue',
        'views/WebFeatures.vue', 'views/AdvancedRecordingTest.vue',
        'views/MediaMixerPage.vue', 'views/MediaCodecTest.vue',
        'views/MindMap.vue', 'views/DesktopOverlay.vue',
        'views/AnnotationOverlay.vue', 'views/FloatingToolbar.vue',
        'views/ToolbarDebugger.vue', 'views/Home.vue',
    ],
    'student': ['views/Student.vue'],
    'receiver': ['views/ReceiverView.vue', 'views/ReceiverSettings.vue'],
    'server': ['views/ServerManagement.vue'],
    'license': ['views/License.vue'],
    'vms': [],
}

# 更全面的 import 正则（包括跨行）
import_pattern = re.compile(
    r"""import\s*(?:[^'"]*?)\s*from\s*['"]([^'"]+)['"]"""
    r"""|import\s*['"]([^'"]+)['"]"""
    r"""|import\(\s*['"]([^'"]+)['"]\s*\)"""
    r"""|require\(\s*['"]([^'"]+)['"]\s*\)""",
    re.MULTILINE | re.DOTALL
)

def resolve_import(import_path, current_file):
    if import_path.startswith('@/'):
        rel = import_path[2:]
    elif import_path.startswith('./') or import_path.startswith('../'):
        current_dir = os.path.dirname(current_file)
        resolved = os.path.normpath(os.path.join(current_dir, import_path))
        rel = os.path.relpath(resolved, SRC_DIR).replace(SEP, '/')
    else:
        return None
    for ext in ['', '.vue', '.js', '.ts', '/index.js', '/index.ts']:
        candidate = rel + ext
        candidate_abs = os.path.join(SRC_DIR, candidate)
        if os.path.isfile(candidate_abs):
            return candidate.replace(SEP, '/')
    return None

def get_imports(rel_path):
    abs_path = os.path.join(SRC_DIR, rel_path)
    if not os.path.isfile(abs_path):
        return []
    try:
        with open(abs_path, 'r', encoding='utf-8', errors='ignore') as f:
            content = f.read()
    except Exception:
        return []
    result = set()
    for m in import_pattern.finditer(content):
        imp = m.group(1) or m.group(2) or m.group(3) or m.group(4)
        if imp:
            resolved = resolve_import(imp, abs_path)
            if resolved:
                result.add(resolved)
    return result

# 收集所有 src 下的文件
all_files = set()
for root, dirs, files in os.walk(SRC_DIR):
    for fname in files:
        if fname.endswith(('.vue', '.js', '.ts')):
            rel = os.path.relpath(os.path.join(root, fname), SRC_DIR).replace(SEP, '/')
            all_files.add(rel)

# 建立反向 import 索引：file -> 谁import了它
reverse_imports = defaultdict(set)
forward_imports = defaultdict(set)
for f in all_files:
    for imp in get_imports(f):
        forward_imports[f].add(imp)
        reverse_imports[imp].add(f)

# 正向 BFS
file_to_roles = defaultdict(set)
for role, entries in role_entry_components.items():
    queue = list(entries)
    local_visited = set()
    while queue:
        f = queue.pop(0)
        file_to_roles[f].add(role)
        if f in local_visited:
            continue
        local_visited.add(f)
        for imp in forward_imports.get(f, set()):
            file_to_roles[imp].add(role)
            if imp not in local_visited:
                queue.append(imp)

# 反向补全：对未映射或映射不全的文件，反向追踪
# 多轮迭代直到稳定
for iteration in range(5):
    changed = False
    for f in all_files:
        # 找出 import 了 f 的所有文件
        importers = reverse_imports.get(f, set())
        for importer in importers:
            importer_roles = file_to_roles.get(importer, set())
            if importer_roles:
                new_roles = importer_roles - file_to_roles.get(f, set())
                if new_roles:
                    file_to_roles[f].update(importer_roles)
                    changed = True
    if not changed:
        break

# 加载 Rust 命令
with open('cmd_analysis_data.json', 'r', encoding='utf-8') as f:
    data = json.load(f)
role_cmds = {k: set(v) for k, v in data['role_cmds'].items()}
frontend_calls = data['frontend_calls']

def normalize_path(filepath):
    p = filepath.replace(SEP, '/')
    if p.startswith('src/'):
        return p[4:]
    return p

all_rust_cmds = set()
for cmds in role_cmds.values():
    all_rust_cmds |= cmds

cmd_to_calls = defaultdict(list)
for cmd, fp, ln in frontend_calls:
    cmd_to_calls[cmd].append((fp, ln))

# 重新分析
never_registered = []
partial_calls = []
unknown_calls = []
ok_count = 0

for cmd, calls in cmd_to_calls.items():
    if cmd not in all_rust_cmds:
        never_registered.append((cmd, calls))
        continue
    for fp, ln in calls:
        rel = normalize_path(fp)
        roles = file_to_roles.get(rel, set())
        if not roles:
            unknown_calls.append((cmd, fp, ln))
        else:
            unreg = [r for r in roles if cmd not in role_cmds.get(r, set())]
            if unreg:
                partial_calls.append((cmd, fp, ln, sorted(roles), sorted(unreg)))
            else:
                ok_count += 1

print('=' * 80)
print('改进后跨端命令注册完整性分析（含反向追踪补全）')
print('=' * 80)
print()
print('前端唯一命令数: %d' % len(cmd_to_calls))
print('前端调用总次数: %d' % len(frontend_calls))
print('  所有渲染端都已注册: %d 处调用' % ok_count)
print('  部分渲染端未注册: %d 处调用' % len(partial_calls))
print('  无法确定渲染端: %d 处调用' % len(unknown_calls))
print('  任何 Rust 分支都未注册: %d 个命令' % len(never_registered))

# send_key 专项
print()
print('=' * 80)
print('【专项】send_key 命令检查')
print('=' * 80)
sk = cmd_to_calls.get('send_key', [])
for fp, ln in sk:
    rel = normalize_path(fp)
    roles = file_to_roles.get(rel, set())
    print('  调用位置: %s:%d' % (fp, ln))
    print('  可能在以下 role 端渲染: %s' % (sorted(roles) if roles else '未确定'))
    if roles:
        for r in sorted(roles):
            present = 'send_key' in role_cmds.get(r, set())
            print('    role-%s: %s' % (r, '已注册' if present else '未注册'))

# 跨端问题
print()
print('=' * 80)
print('【跨端问题】命令已注册但该组件渲染的某 role 端未注册此命令')
print('=' * 80)
if partial_calls:
    partial_by_cmd = defaultdict(list)
    for cmd, fp, ln, roles, unreg in partial_calls:
        partial_by_cmd[cmd].append((fp, ln, roles, unreg))
    for cmd in sorted(partial_by_cmd.keys()):
        print('  命令: %s' % cmd)
        for fp, ln, roles, unreg in partial_by_cmd[cmd]:
            print('    %s:%d' % (fp, ln))
            print('      可渲染端: %s, 未注册端: %s' % (roles, unreg))
else:
    print('  无')

# 未确定端
print()
print('=' * 80)
print('【未确定端】无法确定渲染 role 端的 invoke 调用')
print('=' * 80)
if unknown_calls:
    unknown_by_cmd = defaultdict(list)
    for cmd, fp, ln in unknown_calls:
        unknown_by_cmd[cmd].append((fp, ln))
    for cmd in sorted(unknown_by_cmd.keys()):
        in_all = all(cmd in role_cmds.get(r, set()) for r in ['teacher','student','server','receiver','license','vms'])
        in_any = cmd in all_rust_cmds
        if in_all:
            note = ' (所有端都注册，安全)'
        elif in_any:
            note = ' (部分端注册，需确认)'
        else:
            note = ' (任何端都未注册!)'
        print('  命令: %s%s' % (cmd, note))
        for fp, ln in unknown_by_cmd[cmd]:
            print('    %s:%d' % (fp, ln))
else:
    print('  无')

print()
print('=' * 80)
print('文件 -> role 端映射统计（改进后）')
print('=' * 80)
print('  已映射文件数: %d / %d' % (len(file_to_roles), len(all_files)))
role_file_count = defaultdict(int)
for f, roles in file_to_roles.items():
    for r in roles:
        role_file_count[r] += 1
for r in ['teacher','student','server','receiver','license','vms']:
    print('  role-%s 可渲染文件数: %d' % (r, role_file_count[r]))
