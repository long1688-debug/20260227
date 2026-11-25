#!/usr/bin/env python3
"""YOLO 模型微调脚本 — 基于 L2 反馈数据集微调 YOLOX/YOLOv8 检测模型"""

import argparse
import json
import os
import shutil
import sys
from pathlib import Path


def load_feedback_jsonl(feedback_dir):
    """加载反馈数据 JSONL 文件"""
    samples = []
    for p in Path(feedback_dir).glob("*.jsonl"):
        with open(p, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line:
                    samples.append(json.loads(line))
    return samples


def build_yolo_dataset(samples, output_dir):
    """将反馈样本转换为 YOLO 训练集格式（images/ + labels/）"""
    out = Path(output_dir)
    img_dir = out / "images" / "train"
    lbl_dir = out / "labels" / "train"
    img_dir.mkdir(parents=True, exist_ok=True)
    lbl_dir.mkdir(parents=True, exist_ok=True)

    import base64

    for s in samples:
        if s.get("annotationType") == "false_positive":
            continue

        sid = s["id"]
        img_path = img_dir / f"{sid}.jpg"
        img_b64 = s.get("imageBase64", "")
        if "," in img_b64:
            img_b64 = img_b64.split(",", 1)[1]
        with open(img_path, "wb") as f:
            f.write(base64.b64decode(img_b64))

        w = s.get("imageWidth", 640)
        h = s.get("imageHeight", 480)
        labels = []
        for det in s.get("correctedDetections", []):
            bbox = det.get("bbox")
            if isinstance(bbox, list):
                x1, y1, x2, y2 = bbox
                bw, bh = x2 - x1, y2 - y1
            else:
                x1 = bbox.get("x", 0)
                y1 = bbox.get("y", 0)
                bw = bbox.get("width", 0)
                bh = bbox.get("height", 0)

            cx = (x1 + bw / 2) / w
            cy = (y1 + bh / 2) / h
            nw = bw / w
            nh = bh / h

            cls_id = COCO_TO_YOLO.get(det.get("label") or det.get("class", ""), 0)
            labels.append(f"{cls_id} {cx:.6f} {cy:.6f} {nw:.6f} {nh:.6f}")

        with open(lbl_dir / f"{sid}.txt", "w") as f:
            f.write("\n".join(labels))

    return out


COCO_TO_YOLO = {
    "person": 0, "bicycle": 1, "car": 2, "motorcycle": 3, "bus": 5, "truck": 7,
    "chair": 56, "couch": 57, "bottle": 39, "cup": 41, "knife": 43, "scissors": 76,
    "laptop": 63, "cell phone": 67, "keyboard": 66, "book": 73, "clock": 75,
    "bowl": 45, "fork": 42, "spoon": 44, "bird": 14, "cat": 15, "dog": 16,
}


def build_data_yaml(dataset_dir):
    """生成 YOLO data.yaml"""
    yaml_path = Path(dataset_dir) / "data.yaml"
    yaml_content = f"""path: {Path(dataset_dir).resolve()}
train: images/train
val: images/train
names:
"""
    for name, idx in sorted(COCO_TO_YOLO.items(), key=lambda x: x[1]):
        yaml_content += f"  {idx}: {name}\n"
    with open(yaml_path, "w") as f:
        f.write(yaml_content)
    return str(yaml_path)


def main():
    parser = argparse.ArgumentParser(description="YOLO 微调训练")
    parser.add_argument("--feedback-dir", required=True, help="反馈数据目录")
    parser.add_argument("--base-model", required=True, help="基础模型路径 (.onnx 或 .pt)")
    parser.add_argument("--output", required=True, help="输出 ONNX 模型路径")
    parser.add_argument("--epochs", type=int, default=50, help="训练轮数")
    parser.add_argument("--lr", type=float, default=0.001, help="学习率")
    parser.add_argument("--imgsz", type=int, default=640, help="输入尺寸")
    parser.add_argument("--freeze-layers", type=int, default=10, help="冻结前 N 层")
    args = parser.parse_args()

    try:
        from ultralytics import YOLO
    except ImportError:
        print(json.dumps({"status": "error", "message": "ultralytics 未安装，请 pip install ultralytics"}))
        sys.exit(1)

    print(json.dumps({"status": "loading_data"}))
    samples = load_feedback_jsonl(args.feedback_dir)
    if len(samples) < 10:
        print(json.dumps({"status": "error", "message": f"反馈样本不足: {len(samples)} < 10"}))
        sys.exit(1)

    print(json.dumps({"status": "building_dataset", "count": len(samples)}))
    dataset_dir = build_yolo_dataset(samples, "runs/feedback_dataset")
    data_yaml = build_data_yaml(dataset_dir)

    print(json.dumps({"status": "loading_model", "model": args.base_model}))
    model = YOLO(args.base_model)

    if args.freeze_layers > 0:
        try:
            model.model.model[:args.freeze_layers].requires_grad_(False)
        except Exception:
            pass

    print(json.dumps({"status": "training_start", "epochs": args.epochs}))
    results = model.train(
        data=data_yaml,
        epochs=args.epochs,
        lr0=args.lr,
        imgsz=args.imgsz,
        project="runs/train",
        name=Path(args.output).stem,
        verbose=True,
    )

    print(json.dumps({"status": "exporting_onnx"}))
    onnx_path = model.export(format="onnx", dynamic=False, simplify=True)
    if str(onnx_path) != args.output:
        shutil.copy(str(onnx_path), args.output)

    metrics = {
        "map": float(results.box.map) if hasattr(results, "box") else 0.0,
        "precision": float(results.box.p.mean()) if hasattr(results, "box") else 0.0,
        "recall": float(results.box.r.mean()) if hasattr(results, "box") else 0.0,
    }
    print(json.dumps({
        "status": "done",
        "output": args.output,
        "metrics": metrics,
        "training_samples": len(samples),
    }))


if __name__ == "__main__":
    main()
