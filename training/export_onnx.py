#!/usr/bin/env python3
"""ONNX 模型导出工具 — 将 PyTorch 模型导出为 ONNX 格式"""

import argparse
import json
import sys
from pathlib import Path


def export_yolo_to_onnx(model_path, output_path, simplify=True, dynamic=False):
    """将 YOLO PyTorch 模型导出为 ONNX"""
    from ultralytics import YOLO
    model = YOLO(model_path)
    onnx_path = model.export(format="onnx", dynamic=dynamic, simplify=simplify)
    if str(onnx_path) != output_path:
        import shutil
        shutil.copy(str(onnx_path), output_path)
    return output_path


def export_generic_to_onnx(torchscript_path, output_path, input_shape, opset=12):
    """将通用 PyTorch ScriptModule 导出为 ONNX"""
    import torch
    model = torch.jit.load(torchscript_path)
    model.eval()
    dummy_input = torch.randn(*input_shape)
    torch.onnx.export(
        model, dummy_input, output_path,
        opset_version=opset,
        input_names=["input"],
        output_names=["output"],
        dynamic_axes={"input": {0: "batch"}, "output": {0: "batch"}} if True else None,
    )
    return output_path


def main():
    parser = argparse.ArgumentParser(description="ONNX 导出工具")
    parser.add_argument("--model", required=True, help="模型路径")
    parser.add_argument("--output", required=True, help="输出 ONNX 路径")
    parser.add_argument("--type", choices=["yolo", "generic"], default="yolo")
    parser.add_argument("--simplify", action="store_true", default=True)
    parser.add_argument("--dynamic", action="store_true")
    parser.add_argument("--input-shape", type=int, nargs="+", default=[1, 3, 640, 640])
    args = parser.parse_args()

    try:
        if args.type == "yolo":
            path = export_yolo_to_onnx(args.model, args.output, args.simplify, args.dynamic)
        else:
            path = export_generic_to_onnx(args.model, args.output, args.input_shape)
        print(json.dumps({"status": "done", "output": path}))
    except Exception as e:
        print(json.dumps({"status": "error", "message": str(e)}))
        sys.exit(1)


if __name__ == "__main__":
    main()
