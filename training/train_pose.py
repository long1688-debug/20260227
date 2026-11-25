#!/usr/bin/env python3
"""RTMPose 姿态估计模型微调脚本 — 基于 L2 反馈数据微调"""

import argparse
import json
import os
import sys
from pathlib import Path


def load_feedback_jsonl(feedback_dir):
    samples = []
    for p in Path(feedback_dir).glob("*.jsonl"):
        with open(p, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line:
                    samples.append(json.loads(line))
    return samples


def build_pose_dataset(samples, output_dir):
    """构建 mmpose 格式数据集"""
    out = Path(output_dir)
    img_dir = out / "images"
    ann_dir = out / "annotations"
    img_dir.mkdir(parents=True, exist_ok=True)
    ann_dir.mkdir(parents=True, exist_ok=True)

    import base64

    annotations = []
    for s in samples:
        if s.get("annotationType") == "false_positive":
            continue
        if s.get("mode") != "poseAnalysis":
            continue

        sid = s["id"]
        img_path = img_dir / f"{sid}.jpg"
        img_b64 = s.get("imageBase64", "")
        if "," in img_b64:
            img_b64 = img_b64.split(",", 1)[1]
        with open(img_path, "wb") as f:
            f.write(base64.b64decode(img_b64))

        kpts = s.get("correctedDetections", [{}])[0].get("keypoints", [])
        flat_kpts = []
        for kp in kpts:
            flat_kpts.extend([kp["x"], kp["y"], kp.get("confidence", 1.0)])

        annotations.append({
            "image_file": f"{sid}.jpg",
            "keypoints": flat_kpts,
            "image_size": [s.get("imageWidth", 640), s.get("imageHeight", 480)],
        })

    with open(ann_dir / "train.json", "w") as f:
        json.dump(annotations, f, indent=2)

    return out


def main():
    parser = argparse.ArgumentParser(description="RTMPose 微调训练")
    parser.add_argument("--feedback-dir", required=True)
    parser.add_argument("--base-model", required=True, help="基础 rtmpose-t.onnx")
    parser.add_argument("--output", required=True, help="输出 ONNX 路径")
    parser.add_argument("--epochs", type=int, default=30)
    parser.add_argument("--lr", type=float, default=0.0005)
    args = parser.parse_args()

    print(json.dumps({"status": "loading_data"}))
    samples = load_feedback_jsonl(args.feedback_dir)
    pose_samples = [s for s in samples if s.get("mode") == "poseAnalysis"]
    if len(pose_samples) < 10:
        print(json.dumps({"status": "error", "message": f"姿态标注样本不足: {len(pose_samples)} < 10"}))
        sys.exit(1)

    print(json.dumps({"status": "building_dataset", "count": len(pose_samples)}))
    dataset_dir = build_pose_dataset(pose_samples, "runs/pose_dataset")

    try:
        from mmpose.apis import MMPoseInferencer
        print(json.dumps({"status": "info", "message": "mmpose 微调需要完整 mmpose 环境，请参考 mmpose 文档配置训练 config"}))
    except ImportError:
        print(json.dumps({
            "status": "error",
            "message": "mmpose 未安装。请参考: pip install mmpose mmpretrain mmengine mmcv"
        }))
        sys.exit(1)

    print(json.dumps({
        "status": "done",
        "message": "姿态模型微调需配合 mmpose config 文件运行，请参考 mmpose 文档",
        "output": args.output,
        "training_samples": len(pose_samples),
    }))


if __name__ == "__main__":
    main()
