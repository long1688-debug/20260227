import re
import json
import os

# 读取 main.rs
with open('src-tauri/src/main.rs', 'r', encoding='utf-8') as f:
    content = f.read()

# 提取每个 role 分支的 generate_handler 块
role_cmds = {}
pattern = re.compile(r'#\[cfg\(feature = \"role-(\w+)\"\)\]\s*\{(.*?)\}', re.DOTALL)
for m in pattern.finditer(content):
    role = m.group(1)
    block = m.group(2)
    gh = re.search(r'generate_handler!\[(.*?)\]\)', block, re.DOTALL)
    if gh:
        handler_block = gh.group(1)
        cmds = set()
        for line in handler_block.split('\n'):
            line = re.sub(r'//.*', '', line)
            for part in line.split(','):
                cmd = part.strip()
                if cmd:
                    if '::' in cmd:
                        cmd = cmd.split('::')[-1]
                    cmds.add(cmd)
        role_cmds[role] = cmds

# 收集前端 invoke 调用（带文件路径和行号）
frontend_calls = []  # [(cmd, filepath, lineno)]
for root, dirs, files in os.walk('src'):
    for fname in files:
        if fname.endswith(('.vue', '.js', '.ts')):
            fpath = os.path.join(root, fname)
            try:
                with open(fpath, 'r', encoding='utf-8') as f:
                    for i, line in enumerate(f, 1):
                        for mm in re.finditer(r'invoke\(\s*[\'"]([^\'"]+)[\'"]', line):
                            frontend_calls.append((mm.group(1), fpath, i))
            except Exception as e:
                pass

# 前端唯一命令名
frontend_cmds = set(c[0] for c in frontend_calls)

# 所有 Rust 注册命令的并集
all_rust_cmds = set()
for cmds in role_cmds.values():
    all_rust_cmds |= cmds

print('=' * 70)
print('统计概览')
print('=' * 70)
print(f'前端 invoke 调用总次数: {len(frontend_calls)}')
print(f'前端唯一命令数: {len(frontend_cmds)}')
print(f'Rust 各 role 分支命令数:')
for role in ['teacher', 'student', 'server', 'receiver', 'license', 'vms']:
    print(f'  role-{role}: {len(role_cmds.get(role, set()))}')
print(f'Rust 所有分支并集命令数: {len(all_rust_cmds)}')

# send_key 专项检查
print()
print('=' * 70)
print('send_key 专项检查')
print('=' * 70)
for role in ['teacher', 'student', 'server', 'receiver', 'license', 'vms']:
    present = 'send_key' in role_cmds.get(role, set())
    print(f'  role-{role}: {"已注册" if present else "未注册"}')
sk_calls = [c for c in frontend_calls if c[0] == 'send_key']
print(f'  前端 send_key 调用位置:')
for cmd, fp, ln in sk_calls:
    print(f'    {fp}:{ln}')

# 前端调用但 Rust 任何分支都没注册的命令（最严重）
print()
print('=' * 70)
print('【最严重】前端调用但 Rust 任何 role 分支都未注册的命令')
print('=' * 70)
never_registered = frontend_cmds - all_rust_cmds
if never_registered:
    for cmd in sorted(never_registered):
        calls = [c for c in frontend_calls if c[0] == cmd]
        print(f'  {cmd} ({len(calls)} 处调用):')
        for _, fp, ln in calls:
            print(f'    {fp}:{ln}')
else:
    print('  无')

# Rust 注册但前端未调用的命令（死命令）
print()
print('=' * 70)
print('Rust 注册但前端未调用的命令（死命令）')
print('=' * 70)
dead_cmds = all_rust_cmds - frontend_cmds
print(f'  数量: {len(dead_cmds)}')
if dead_cmds:
    print(f'  示例 (前20个): {sorted(dead_cmds)[:20]}')

# 保存数据供后续分析
with open('cmd_analysis_data.json', 'w', encoding='utf-8') as f:
    json.dump({
        'role_cmds': {k: list(v) for k, v in role_cmds.items()},
        'frontend_calls': frontend_calls,
        'frontend_cmds': list(frontend_cmds),
    }, f, indent=2)
print()
print('数据已保存到 cmd_analysis_data.json')
