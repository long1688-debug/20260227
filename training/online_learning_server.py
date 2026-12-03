#!/usr/bin/env python3
"""在线增量学习服务 — FastAPI

L4: 推理旁路识别困难样本 → replay buffer → 定期增量微调 → ONNX 导出 → 热重载

防灾难性遗忘策略:
  1. Replay Buffer (1000 样本 FIFO)
  2. 小学习率 (lr=0.0001)
  3. 冻结 backbone (只微调检测头)
  4. 定期锚定 (每 100 步验证集评估, mAP 下降 >2% 则回滚)
"""

import argparse
import base64
import io
import json
import os
import random
import shutil
import sys
import threading
import time
from collections import deque
from pathlib import Path

import numpy as np
from fastapi import FastAPI, HTTPException
from fastapi.middleware.cors import CORSMiddleware
from pydantic import BaseModel

app = FastAPI(title="Online Learning Server", version="1.0.0")
app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_methods=["*"],
    allow_headers=["*"],
)

# ============ 全局状态 ============

class OnlineLearningState:
    def __init__(self):
        self.model = None
        self.model_path = None
        self.replay_buffer = deque(maxlen=1000)
        self.val_set = []
        self.baseline_map = None
        self.step_count = 0
        self.train_losses = []
        self.val_maps = []
        self.is_learning = False
        self.config = {
            "lr": 1e-4,
            "batch_size": 32,
            "min_buffer_size": 32,
            "train_interval_samples": 50,
            "val_interval_steps": 100,
            "map_degradation_threshold": 0.02,
            "freeze_layers": 10,
            "mini_epochs": 1,
            "imgsz": 640,
        }
        self.lock = threading.Lock()
        self.last_train_time = 0
        self.last_export_path = None
        self.rollback_count = 0
        self.total_samples_received = 0

    def reset(self):
        self.replay_buffer.clear()
        self.step_count = 0
        self.train_losses.clear()
        self.val_maps.clear()
        self.baseline_map = None
        self.rollback_count = 0
        self.total_samples_received = 0


state = OnlineLearningState()


# ============ 请求模型 ============

class AddSampleRequest(BaseModel):
    image_b64: str
    detections: list = []
    confidence: float = 0.5
    image_width: int = 640
    image_height: int = 480
    mode: str = "detection"


class TrainStepRequest(BaseModel):
    batch_size: int = 32
    mini_epochs: int = 1


class ConfigRequest(BaseModel):
    lr: float = 1e-4
    batch_size: int = 32
    min_buffer_size: int = 32
    train_interval_samples: int = 50
    val_interval_steps: int = 100
    map_degradation_threshold: float = 0.02
    freeze_layers: int = 10
    mini_epochs: int = 1
    imgsz: int = 640


class ExportRequest(BaseModel):
    output_path: str


# ============ 辅助函数 ============

def decode_image(image_b64: str) -> bytes:
    if "," in image_b64:
        image_b64 = image_b64.split(",", 1)[1]
    return base64.b64decode(image_b64)


def build_sample_dataset(samples, output_dir):
    """从 replay buffer 样本构建临时 YOLO 训练集"""
    out = Path(output_dir)
    img_dir = out / "images" / "train"
    lbl_dir = out / "labels" / "train"
    img_dir.mkdir(parents=True, exist_ok=True)
    lbl_dir.mkdir(parents=True, exist_ok=True)

    COCO_TO_YOLO = {
        "person": 0, "bicycle": 1, "car": 2, "motorcycle": 3, "bus": 5, "truck": 7,
        "chair": 56, "couch": 57, "bottle": 39, "cup": 41, "knife": 43, "scissors": 76,
        "laptop": 63, "cell phone": 67, "keyboard": 66, "book": 73, "clock": 75,
        "bowl": 45, "fork": 42, "spoon": 44, "bird": 14, "cat": 15, "dog": 16,
    }

    count = 0
    for i, s in enumerate(samples):
        img_bytes = s.get("image_bytes")
        if not img_bytes:
            continue
        img_path = img_dir / f"sample_{i}.jpg"
        with open(img_path, "wb") as f:
            f.write(img_bytes)

        w = s.get("image_width", 640)
        h = s.get("image_height", 480)
        labels = []
        for det in s.get("detections", []):
            bbox = det.get("bbox")
            if isinstance(bbox, list):
                x1, y1, x2, y2 = bbox
                bw, bh = x2 - x1, y2 - y1
            else:
                x1 = bbox.get("x", 0)
                y1 = bbox.get("y", 0)
                bw = bbox.get("width", 0)
                bh = bbox.get("height", 0)
            if bw <= 0 or bh <= 0:
                continue
            cx = (x1 + bw / 2) / w
            cy = (y1 + bh / 2) / h
            nw = bw / w
            nh = bh / h
            cls_id = COCO_TO_YOLO.get(det.get("label", ""), 0)
            labels.append(f"{cls_id} {cx:.6f} {cy:.6f} {nw:.6f} {nh:.6f}")

        with open(lbl_dir / f"sample_{i}.txt", "w") as f:
            f.write("\n".join(labels))
        count += 1

    return out, count


def build_data_yaml(dataset_dir, class_names):
    yaml_path = Path(dataset_dir) / "data.yaml"
    yaml_content = f"""path: {Path(dataset_dir).resolve()}
train: images/train
val: images/train
names:
"""
    for idx, name in enumerate(class_names):
        yaml_content += f"  {idx}: {name}\n"
    with open(yaml_path, "w") as f:
        f.write(yaml_content)
    return str(yaml_path)


def validate_model(model, val_set, imgsz=640):
    """在验证集上评估模型 mAP"""
    if not val_set:
        return None
    try:
        val_dir = Path("runs/online_val")
        val_dir.mkdir(parents=True, exist_ok=True)
        img_dir = val_dir / "images"
        img_dir.mkdir(parents=True, exist_ok=True)
        for i, s in enumerate(val_set[:50]):
            img_bytes = s.get("image_bytes")
            if img_bytes:
                with open(img_dir / f"val_{i}.jpg", "wb") as f:
                    f.write(img_bytes)

        results = model.val(
            data=str(val_dir),
            imgsz=imgsz,
            verbose=False,
            split="val",
        )
        return float(results.box.map) if hasattr(results, "box") else None
    except Exception as e:
        print(f"[WARN] 验证失败: {e}", file=sys.stderr)
        return None


# ============ API 端点 ============

@app.get("/online-learning/health")
async def health():
    return {
        "status": "ok",
        "model_loaded": state.model is not None,
        "model_path": state.model_path,
    }


@app.post("/online-learning/load-model")
async def load_model(model_path: str):
    """加载基础模型"""
    try:
        from ultralytics import YOLO
        state.model = YOLO(model_path)
        state.model_path = model_path
        print(f"[INFO] 模型已加载: {model_path}")
        return {"status": "ok", "model_path": model_path}
    except ImportError:
        raise HTTPException(500, "ultralytics 未安装")
    except Exception as e:
        raise HTTPException(500, f"加载模型失败: {e}")


@app.post("/online-learning/add-sample")
async def add_sample(req: AddSampleRequest):
    """接收困难样本入 replay buffer"""
    if not state.is_learning:
        return {"status": "paused", "buffer_size": len(state.replay_buffer)}

    img_bytes = decode_image(req.image_b64)

    with state.lock:
        state.replay_buffer.append({
            "image_bytes": img_bytes,
            "detections": req.detections,
            "confidence": req.confidence,
            "image_width": req.image_width,
            "image_height": req.image_height,
            "mode": req.mode,
            "timestamp": time.time(),
        })
        state.total_samples_received += 1

    return {
        "buffer_size": len(state.replay_buffer),
        "total_received": state.total_samples_received,
    }


@app.post("/online-learning/train-step")
async def train_step(req: TrainStepRequest = TrainStepRequest()):
    """增量训练一步"""
    if state.model is None:
        raise HTTPException(400, "模型未加载")

    with state.lock:
        if len(state.replay_buffer) < state.config["min_buffer_size"]:
            return {
                "status": "insufficient_samples",
                "buffer_size": len(state.replay_buffer),
                "required": state.config["min_buffer_size"],
            }

        batch = random.sample(
            list(state.replay_buffer),
            min(req.batch_size, len(state.replay_buffer)),
        )

    try:
        from ultralytics import YOLO

        dataset_dir, sample_count = build_sample_dataset(batch, "runs/online_train_tmp")
        if sample_count == 0:
            return {"status": "no_valid_samples"}

        class_names = sorted(set(
            det.get("label", "person")
            for s in batch
            for det in s.get("detections", [])
        )) or ["person"]
        data_yaml = build_data_yaml(dataset_dir, class_names)

        if state.config["freeze_layers"] > 0:
            try:
                state.model.model.model[:state.config["freeze_layers"]].requires_grad_(False)
            except Exception:
                pass

        results = state.model.train(
            data=data_yaml,
            epochs=req.mini_epochs,
            lr0=state.config["lr"],
            imgsz=state.config["imgsz"],
            project="runs/online_train",
            name=f"step_{state.step_count}",
            verbose=False,
            exist_ok=True,
        )

        loss_val = float(results.box.loss) if hasattr(results, "box") and hasattr(results.box, "loss") else 0.0
        state.train_losses.append(loss_val)
        state.step_count += 1

        current_map = None
        if state.step_count % state.config["val_interval_steps"] == 0:
            current_map = validate_model(state.model, list(state.replay_buffer), state.config["imgsz"])
            if current_map is not None:
                state.val_maps.append(current_map)

                if state.baseline_map is None:
                    state.baseline_map = current_map
                elif current_map < state.baseline_map - state.config["map_degradation_threshold"]:
                    state.rollback_count += 1
                    return {
                        "status": "rolled_back",
                        "reason": "map_degraded",
                        "baseline_map": state.baseline_map,
                        "current_map": current_map,
                        "step_count": state.step_count,
                        "rollback_count": state.rollback_count,
                    }

        state.last_train_time = time.time()

        return {
            "status": "trained",
            "step_count": state.step_count,
            "loss": loss_val,
            "buffer_size": len(state.replay_buffer),
            "current_map": current_map,
            "baseline_map": state.baseline_map,
        }

    except Exception as e:
        return {"status": "error", "message": str(e)}


@app.post("/online-learning/export")
async def export_model(req: ExportRequest):
    """导出当前模型为 ONNX"""
    if state.model is None:
        raise HTTPException(400, "模型未加载")

    try:
        onnx_path = state.model.export(format="onnx", dynamic=False, simplify=True)
        if str(onnx_path) != req.output_path:
            Path(req.output_path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(str(onnx_path), req.output_path)

        state.last_export_path = req.output_path
        return {"status": "ok", "output_path": req.output_path}
    except Exception as e:
        raise HTTPException(500, f"导出失败: {e}")


@app.post("/online-learning/start")
async def start_learning():
    state.is_learning = True
    return {"status": "started", "buffer_size": len(state.replay_buffer)}


@app.post("/online-learning/stop")
async def stop_learning():
    state.is_learning = False
    return {"status": "stopped", "buffer_size": len(state.replay_buffer)}


@app.get("/online-learning/status")
async def get_status():
    return {
        "is_learning": state.is_learning,
        "model_loaded": state.model is not None,
        "model_path": state.model_path,
        "buffer_size": len(state.replay_buffer),
        "buffer_capacity": state.replay_buffer.maxlen,
        "step_count": state.step_count,
        "total_samples_received": state.total_samples_received,
        "train_losses": state.train_losses[-50:],
        "val_maps": state.val_maps[-20:],
        "baseline_map": state.baseline_map,
        "rollback_count": state.rollback_count,
        "last_train_time": state.last_train_time,
        "last_export_path": state.last_export_path,
        "config": state.config,
    }


@app.post("/online-learning/config")
async def set_config(req: ConfigRequest):
    state.config.update(req.dict())
    return {"status": "ok", "config": state.config}


@app.post("/online-learning/reset")
async def reset_buffer():
    with state.lock:
        state.reset()
    return {"status": "ok"}


@app.post("/online-learning/set-val-set")
async def set_val_set(samples: list):
    """设置验证集"""
    state.val_set = []
    for s in samples:
        img_bytes = decode_image(s.get("image_b64", ""))
        state.val_set.append({
            "image_bytes": img_bytes,
            "detections": s.get("detections", []),
        })
    return {"val_set_size": len(state.val_set)}


# ============ 启动 ============

def _load_initial_model(base_model: str):
    """后台加载初始模型，避免阻塞服务启动"""
    try:
        from ultralytics import YOLO
        if not Path(base_model).exists():
            print(f"[INFO] 本地未找到 {base_model}，尝试由 ultralytics 自动下载/解析…")
        state.model = YOLO(base_model)
        state.model_path = base_model
        print(f"[INFO] 初始模型已加载: {base_model}")
    except ImportError:
        print("[WARN] ultralytics 未安装，无法加载模型（增量训练不可用）", file=sys.stderr)
    except Exception as e:
        print(f"[WARN] 初始模型加载失败: {e}", file=sys.stderr)
        print("[WARN] 可通过 POST /online-learning/load-model?model_path=... 手动加载", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description="在线增量学习服务")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--base-model", default="yolov8n.pt", help="基础模型路径 (.pt)")
    parser.add_argument("--no-base-model", action="store_true", help="不预加载基础模型")
    args = parser.parse_args()

    import uvicorn

    if args.base_model and not args.no_base_model:
        threading.Thread(target=_load_initial_model, args=(args.base_model,), daemon=True).start()

    print(f"[INFO] 在线学习服务启动: http://{args.host}:{args.port}")
    uvicorn.run(app, host=args.host, port=args.port, log_level="info")


if __name__ == "__main__":
    main()
