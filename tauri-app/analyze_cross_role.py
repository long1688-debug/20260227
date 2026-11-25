import re
import os
import json
from collections import defaultdict

SRC_DIR = os.path.abspath('src')

# 各 role 端的入口组件（相对于 src/）
role_entry_components = {
    'teacher': [
        'components/TeacherWindow.vue',
        'views/Students.vue', 'views/Logs.vue', 'views/Status.vue',
        'views/WebFeatures.vue', 'views/AdvancedRecordingTest.vue',
        'views/MediaMixerPage.vue', 'views/MediaCodecTest.vue',
        'views/MindMap.vue', 'views/DesktopOverlay.vue',
        'views/AnnotationOverlay.vue', 'views/FloatingToolbar.vue',
        'views/ToolbarDebugger.vue', 'views/Home.vue',
        # toolbar 窗口用 index.html#/toolbar → FloatingToolbar
        # annotation 窗口用 annotation.html
    ],
    'student': ['views/Student.vue'],
    'receiver': ['views/ReceiverView.vue', 'views/ReceiverSettings.vue'],
    'server': ['views/ServerManagement.vue'],
    'license': ['views/License.vue'],
    'vms': [],  # vms 端路由未知，暂设为空
}

# 解析文件中的本地 import 路径
import_pattern = re.compile(
    r'''import\s*(?:[^'"]*?)\s*from\s*['"]([^'"]+)['"]'''
    r'''|import\s*['"]([^'"]+)['"]'''
    r'''|import\(\s*['"]([^'"]+)['"]\s*\)''',
    re.MULTILINE
)

def resolve_import(import_path, current_file):
    """将 import 路径解析为相对于 src/ 的实际文件路径"""
    if import_path.startswith('@/'):
        rel = import_path[2:]
    elif import_path.startswith('./') or import_path.startswith('../'):
        current_dir = os.path.dirname(current_file)
        resolved = os.path.normpath(os.path.join(current_dir, import_path))
        rel = os.path.relpath(resolved, SRC_DIR).replace('\', '/')
    else:
        return None  # node_modules 或其他

    # 尝试添加扩展名
    for ext in ['', '.vue', '.js', '.ts', '/index.js', '/index.ts']:
        candidate = rel + ext
        candidate_abs = os.path.join(SRC_DIR, candidate)
        if os.path.isfile(candidate_abs):
            return candidate.replace('\', '/')
    return None

def get_imports(rel_path):
    """获取一个文件 import 的所有本地文件"""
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
        imp = m.group(1) or m.group(2) or m.group(3)
        if imp:
            resolved = resolve_import(imp, abs_path)
            if resolved:
                result.add(resolved)
    return result

# BFS 建立每个文件属于哪些 role 端
file_to_roles = defaultdict(set)
visited = set()

for role, entries in role_entry_components.items():
    queue = list(entries)
    while queue:
        f = queue.pop(0)
        if f in visited and role in file_to_roles.get(f, set()):
            continue
        file_to_roles[f].add(role)
        if f in visited:
            continue
        visited.add(f)
        for imp in get_imports(f):
            if imp not in visited:
                file_to_roles[imp].add(role)
                queue.append(imp)
            else:
                file_to_roles[imp].add(role)

# 加载 Rust 各 role 分支命令
with open('cmd_analysis_data.json', 'r', encoding='utf-8') as f:
    data = json.load(f)
role_cmds = {k: set(v) for k, v in data['role_cmds'].items()}
frontend_calls = data['frontend_calls']  # [[cmd, filepath, lineno]]

# 标准化文件路径（转为相对于 src/ 的正斜杠路径）
def normalize_path(filepath):
    p = filepath.replace('\', '/')
    if p.startswith('src/'):
        return p[4:]
    return p

# 分析每个前端 invoke 调用
print('=' * 80)
print('跨端命令注册完整性分析')
print('=' * 80)

# 分类
ok_calls = []  # 所有可能渲染端都注册了
partial_calls = []  # 部分渲染端没注册
unknown_calls = []  # 无法确定渲染端
never_registered = []  # 任何 Rust 分支都没注册

all_rust_cmds = set()
for cmds in role_cmds.values():
    all_rust_cmds |= cmds

# 按命令聚合调用
cmd_to_calls = defaultdict(list)
for cmd, fp, ln in frontend_calls:
    cmd_to_calls[cmd].append((fp, ln))

for cmd, calls in cmd_to_calls.items():
    if cmd not in all_rust_cmds:
        never_registered.append((cmd, calls))
        continue
    # 检查每个调用的渲染端
    cmd_ok = True
    cmd_issues = []
    for fp, ln in calls:
        rel = normalize_path(fp)
        roles = file_to_roles.get(rel, set())
        if not roles:
            unknown_calls.append((cmd, fp, ln, roles))
        else:
            # 检查该命令是否在所有可能渲染端都注册
            unregistered_roles = [r for r in roles if cmd not in role_cmds.get(r, set())]
            if unregistered_roles:
                cmd_issues.append((cmd, fp, ln, roles, unregistered_roles))
                cmd_ok = False
            else:
                ok_calls.append((cmd, fp, ln, roles))
    if cmd_issues:
        partial_calls.extend(cmd_issues)

# 输出结果
print()
print(f'前端唯一命令数: {len(cmd_to_calls)}')
print(f'前端调用总次数: {len(frontend_calls)}')
print(f'  - 所有渲染端都已注册: {len(ok_calls)} 处调用')
print(f'  - 部分渲染端未注册: {len(partial_calls)} 处调用')
print(f'  - 无法确定渲染端: {len(unknown_calls)} 处调用')
print(f'  - 任何 Rust 分支都未注册: {len(never_registered)} 个命令')

# send_key 专项
print()
print('=' * 80)
print('【专项】send_key 命令检查')
print('=' * 80)
sk = cmd_to_calls.get('send_key', [])
for fp, ln in sk:
    rel = normalize_path(fp)
    roles = file_to_roles.get(rel, set())
    print(f'  调用位置: {fp}:{ln}')
    print(f'  文件相对路径: {rel}')
    print(f'  可能在以下 role 端渲染: {sorted(roles) if roles else "未确定"}')
    if roles:
        for r in sorted(roles):
            present = 'send_key' in role_cmds.get(r, set())
            print(f'    role-{r}: {"已注册 ✓" if present else "未注册 ✗"}')

# 输出跨端未注册问题
print()
print('=' * 80)
print('【跨端问题】前端调用且命令已注册，但该调用所在组件渲染的某 role 端未注册此命令')
print('=' * 80)
if partial_calls:
    # 按命令聚合
    partial_by_cmd = defaultdict(list)
    for cmd, fp, ln, roles, unreg in partial_calls:
        partial_by_cmd[cmd].append((fp, ln, roles, unreg))
    for cmd in sorted(partial_by_cmd.keys()):
        print(f'  命令: {cmd}')
        for fp, ln, roles, unreg in partial_by_cmd[cmd]:
            print(f'    {fp}:{ln}')
            print(f'      可渲染端: {sorted(roles)}, 未注册端: {sorted(unreg)}')
else:
    print('  无')

# 输出无法确定渲染端的调用
print()
print('=' * 80)
print('【未确定端】无法确定渲染 role 端的 invoke 调用')
print('=' * 80)
if unknown_calls:
    unknown_by_cmd = defaultdict(list)
    for cmd, fp, ln, roles in unknown_calls:
        unknown_by_cmd[cmd].append((fp, ln))
    for cmd in sorted(unknown_by_cmd.keys()):
        print(f'  命令: {cmd}')
        for fp, ln in unknown_by_cmd[cmd]:
            # 检查该命令是否在所有分支都注册
            in_all = all(cmd in role_cmds.get(r, set()) for r in ['teacher','student','server','receiver','license','vms'])
            in_any = cmd in all_rust_cmds
            note = ''
            if in_all:
                note = ' (所有端都注册，安全)'
            elif in_any:
                note = ' (部分端注册)'
            else:
                note = ' (任何端都未注册!)'
            print(f'    {fp}:{ln}{note}')
else:
    print('  无')

# 保存文件到 role 映射的统计
print()
print('=' * 80)
print('文件 → role 端映射统计')
print('=' * 80)
print(f'  已映射文件数: {len(file_to_roles)}')
role_file_count = defaultdict(int)
for f, roles in file_to_roles.items():
    for r in roles:
        role_file_count[r] += 1
for r in ['teacher','student','server','receiver','license','vms']:
    print(f'  role-{r} 可渲染文件数: {role_file_count[r]}')

# 保存完整数据供后续
with open('cross_role_analysis.json', 'w', encoding='utf-8') as f:
    json.dump({
        'partial_calls': [(cmd, fp, ln, list(roles), list(unreg)) for cmd, fp, ln, roles, unreg in partial_calls],
        'unknown_calls': [(cmd, fp, ln) for cmd, fp, ln, roles in unknown_calls],
        'never_registered': [(cmd, [(fp, ln) for fp, ln in calls]) for cmd, calls in never_registered],
    }, f, indent=2, ensure_ascii=False)
