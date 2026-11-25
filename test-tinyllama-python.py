#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
TinyLlama 模型推理测试脚本
测试 Python 后端的推理功能
"""

import sys
import os

def test_tinyllama_inference():
    model_path = "models/TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"
    
    # 检查模型文件
    if not os.path.exists(model_path):
        print(f"错误: 模型文件不存在: {model_path}")
        print("请先下载模型文件到 models/ 目录")
        return False
    
    print(f"模型文件: {model_path}")
    print(f"模型大小: {os.path.getsize(model_path) / 1024 / 1024:.2f} MB")
    
    try:
        from llama_cpp import Llama
    except ImportError:
        print("\n错误: llama-cpp-python 未安装")
        print("请运行: pip install llama-cpp-python")
        return False
    
    print("\n加载模型...")
    
    try:
        llm = Llama(
            model_path=model_path,
            n_ctx=2048,
            n_threads=4,
            verbose=True
        )
        
        print("\n模型加载成功！")
        
        # 测试问题
        test_questions = [
            "什么是教学设计？",
            "如何提高学生课堂参与度？",
        ]
        
        system_prompt = """你是实训教学系统的 AI 教学助手，使用简体中文回答教师提出的教学相关问题。

回答规则：
1. 必须使用简体中文回答，不得使用繁体中文；
2. 直接给出答案，先说结论，再简要解释；
3. 语言简洁精炼、准确，能少说就少说，答完即止。"""
        
        for question in test_questions:
            print(f"\n测试问题: {question}")
            
            prompt = f"{system_prompt}\n\n用户问题：{question}\n\n回答："
            
            output = llm(
                prompt,
                max_tokens=256,
                temperature=0.8,
                top_p=0.95,
                top_k=40,
                echo=False
            )
            
            answer = output["choices"][0]["text"]
            print(f"回答: {answer}")
            print("-" * 50)
        
        return True
        
    except Exception as e:
        print(f"\n模型加载失败: {e}")
        return False

if __name__ == "__main__":
    success = test_tinyllama_inference()
    sys.exit(0 if success else 1)
