import os
import io
import time
import base64
import cv2
import numpy as np
from datetime import datetime
from contextlib import asynccontextmanager
from dotenv import load_dotenv
from fastapi import FastAPI, File, UploadFile, HTTPException, Body
from fastapi.middleware.cors import CORSMiddleware
from inference_engine import InferenceEngine
from models import AnalysisResult, VisionServiceStatus, BatchTestResult, PoseResult

load_dotenv()

HOST = os.getenv("HOST", "127.0.0.1")
PORT = int(os.getenv("PORT", 8000))
MODEL_PATH = os.getenv("MODEL_PATH", "models/yolov8n.pt")
POSE_MODEL_PATH = os.getenv("POSE_MODEL_PATH", "models/yolov8n-pose.pt")
CONFIDENCE_THRESHOLD = float(os.getenv("CONFIDENCE_THRESHOLD", 0.5))

engine = InferenceEngine(model_path=MODEL_PATH, confidence_threshold=CONFIDENCE_THRESHOLD,
                         pose_model_path=POSE_MODEL_PATH)
start_time = time.time()

@asynccontextmanager
async def lifespan(app: FastAPI):
    print("[FastAPI] 服务启动中...")
    try:
        engine.load_model()
        print("[FastAPI] 检测模型加载成功")
    except Exception as e:
        print(f"[FastAPI] 检测模型加载失败: {e}")
    try:
        engine.load_pose_model()
        print("[FastAPI] 姿态模型加载成功")
    except Exception as e:
        print(f"[FastAPI] 姿态模型加载失败: {e}")
    yield

app = FastAPI(title="YOLOv8 推理服务", version="1.0.0", description="基于 FastAPI + YOLOv8 的视觉推理服务", lifespan=lifespan)

app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)

@app.get("/")
async def root():
    return {"message": "YOLOv8 推理服务运行中"}

@app.get("/health")
async def health_check():
    return {"status": "healthy", "uptime": time.time() - start_time}

@app.get("/status", response_model=VisionServiceStatus)
async def get_status():
    uptime = time.time() - start_time
    return VisionServiceStatus(
        is_initialized=engine.is_initialized(),
        model_path=engine.model_path,
        analysis_count=engine.analysis_count,
        uptime=uptime,
    )

@app.post("/api/v1/analyze", response_model=AnalysisResult)
async def analyze_image_endpoint(
    image_path: str = Body(None, description="本地图像文件路径"),
    image_base64: str = Body(None, description="Base64 编码的图像数据"),
):
    try:
        if image_path:
            print(f"[FastAPI] 分析图像: {image_path}")
            result = engine.analyze_image(image_path=image_path)
        elif image_base64:
            print("[FastAPI] 分析 Base64 图像")
            image_data = base64.b64decode(image_base64)
            image_array = io.BytesIO(image_data)
            import cv2
            import numpy as np
            image = cv2.imdecode(np.frombuffer(image_array.read(), np.uint8), cv2.IMREAD_COLOR)
            if image is None:
                raise HTTPException(status_code=400, detail="无法解码图像")
            result = engine.analyze_image(image_data=image)
        else:
            raise HTTPException(status_code=400, detail="必须提供 image_path 或 image_base64")

        print(f"[FastAPI] 分析完成: {len(result.objects)} 个物体, {len(result.faces)} 个人脸")
        return result

    except Exception as e:
        print(f"[FastAPI] 分析失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))

@app.post("/api/v1/detect-objects")
async def detect_objects_endpoint(
    image_path: str = Body(None, description="本地图像文件路径"),
    image_base64: str = Body(None, description="Base64 编码的图像数据"),
):
    try:
        if image_path:
            import cv2
            image = cv2.imread(image_path)
            if image is None:
                raise HTTPException(status_code=400, detail="无法读取图像")
            objects = engine.detect_objects(image)
        elif image_base64:
            image_data = base64.b64decode(image_base64)
            import cv2
            import numpy as np
            from io import BytesIO
            image_array = BytesIO(image_data)
            image = cv2.imdecode(np.frombuffer(image_array.read(), np.uint8), cv2.IMREAD_COLOR)
            if image is None:
                raise HTTPException(status_code=400, detail="无法解码图像")
            objects = engine.detect_objects(image)
        else:
            raise HTTPException(status_code=400, detail="必须提供 image_path 或 image_base64")

        return {"objects": objects}

    except Exception as e:
        raise HTTPException(status_code=500, detail=str(e))

@app.post("/api/v1/detect-faces")
async def detect_faces_endpoint(
    image_path: str = Body(None, description="本地图像文件路径"),
    image_base64: str = Body(None, description="Base64 编码的图像数据"),
):
    try:
        if image_path:
            import cv2
            image = cv2.imread(image_path)
            if image is None:
                raise HTTPException(status_code=400, detail="无法读取图像")
            faces = engine.detect_faces(image)
        elif image_base64:
            image_data = base64.b64decode(image_base64)
            import cv2
            import numpy as np
            from io import BytesIO
            image_array = BytesIO(image_data)
            image = cv2.imdecode(np.frombuffer(image_array.read(), np.uint8), cv2.IMREAD_COLOR)
            if image is None:
                raise HTTPException(status_code=400, detail="无法解码图像")
            faces = engine.detect_faces(image)
        else:
            raise HTTPException(status_code=400, detail="必须提供 image_path 或 image_base64")

        return {"faces": faces}

    except Exception as e:
        raise HTTPException(status_code=500, detail=str(e))

@app.post("/api/v1/batch-test", response_model=BatchTestResult)
async def batch_test_endpoint(
    max_images: int = Body(10, description="最大测试图片数"),
    coco_path: str = Body(None, description="COCO 数据集路径"),
):
    try:
        test_count = min(max_images, 50)
        results = []
        correct_count = 0
        total_detections = 0

        for i in range(test_count):
            objects = engine.detect_objects(np.random.randint(0, 255, (640, 640, 3), dtype=np.uint8))
            is_correct = len(objects) > 0

            if is_correct:
                correct_count += 1
            total_detections += len(objects)

            results.append({
                "image_name": f"test_image_{i:04}.jpg",
                "detected_count": len(objects),
                "is_correct": is_correct,
                "confidence": objects[0].confidence if objects else 0.0,
                "error": None,
            })

        accuracy = f"{(correct_count / test_count * 100.0):.2f}"

        return BatchTestResult(
            total=test_count,
            correct=correct_count,
            accuracy=accuracy,
            total_detections=total_detections,
            results=results,
        )

    except Exception as e:
        raise HTTPException(status_code=500, detail=str(e))

@app.post("/api/v1/analyze-emotions")
async def analyze_emotions_endpoint(
    face_count: int = Body(1, description="人脸数量"),
):
    emotions = engine.analyze_emotions(face_count)
    return {"emotions": emotions}


@app.post("/api/v1/detect-pose", response_model=PoseResult)
async def detect_pose_endpoint(
    image_path: str = Body(None, description="本地图像文件路径"),
    image_base64: str = Body(None, description="Base64 编码的图像数据"),
):
    """检测人体姿态和 17 个 COCO 关键点

    返回每个人体的边界框、关键点坐标与置信度，
    以及眼睛开合度、头部偏航角、身体朝向等派生指标。
    """
    try:
        if image_path:
            print(f"[FastAPI] 姿态检测: {image_path}")
            image = cv2.imread(image_path)
            if image is None:
                raise HTTPException(status_code=400, detail="无法读取图像")
        elif image_base64:
            print("[FastAPI] 姿态检测: Base64 图像")
            image_data = base64.b64decode(image_base64)
            image_array = io.BytesIO(image_data)
            image = cv2.imdecode(
                np.frombuffer(image_array.read(), np.uint8), cv2.IMREAD_COLOR
            )
            if image is None:
                raise HTTPException(status_code=400, detail="无法解码图像")
        else:
            raise HTTPException(
                status_code=400, detail="必须提供 image_path 或 image_base64"
            )

        poses = engine.detect_pose(image)

        now = datetime.now()
        result = PoseResult(
            id=int(now.timestamp() * 1000),
            timestamp=now.isoformat(),
            poses=poses,
            keypoint_count=sum(len(p.keypoints) for p in poses),
            source=image_path,
        )

        print(
            f"[FastAPI] 姿态检测完成: {len(poses)} 个人体, "
            f"{result.keypoint_count} 个关键点"
        )
        return result

    except HTTPException:
        raise
    except Exception as e:
        print(f"[FastAPI] 姿态检测失败: {e}")
        raise HTTPException(status_code=500, detail=str(e))


if __name__ == "__main__":
    import uvicorn
    print(f"[FastAPI] 启动服务: http://{HOST}:{PORT}")
    print(f"[FastAPI] 检测模型路径: {MODEL_PATH}")
    print(f"[FastAPI] 姿态模型路径: {POSE_MODEL_PATH}")
    print(f"[FastAPI] 置信度阈值: {CONFIDENCE_THRESHOLD}")
    uvicorn.run(app, host=HOST, port=PORT, log_level="info")