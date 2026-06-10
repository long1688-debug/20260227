#!/usr/bin/env python3
import os
import subprocess
import sys

# 设置工作目录
os.chdir('f:\\20260227')

# 执行Git命令
try:
    print("正在从Git索引中移除nul文件...")
    result = subprocess.run(
        ['C:\\Program Files\\Git\\bin\\git.exe', 'update-index', '--remove', 'nul'],
        capture_output=True,
        text=True
    )

    if result.returncode == 0:
        print("成功从Git索引中移除nul文件！")

        # 显示当前状态
        print("\n当前Git状态：")
        status_result = subprocess.run(
            ['C:\\Program Files\\Git\\bin\\git.exe', 'status'],
            capture_output=True,
            text=True
        )
        print(status_result.stdout)
        if status_result.stderr:
            print("错误：", status_result.stderr)
    else:
        print("执行失败：", result.stderr)

except Exception as e:
    print(f"发生错误：{e}")

input("\n按回车键退出...")
