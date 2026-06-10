import os
import cv2
import numpy as np
from datetime import datetime
from ultralytics import YOLO
from models import (
    BoundingBox,
    DetectedObject,
    DetectedFace,
    EmotionResult,
    FaceEmotion,
    AnalysisResult,
)

EMOTIONS = ["专注", "开心", "困惑", "疲劳", "中性"]


class InferenceEngine:
    _instance = None

    def __new__(cls, *args, **kwargs):
        if cls._instance is None:
            cls._instance = super().__new__(cls)
        return cls._instance

    def __init__(self, model_path: str = "models/yolov8n.pt", confidence_threshold: float = 0.5):
        if hasattr(self, "_initialized") and self._initialized:
            return

        self.model_path = model_path
        self.confidence_threshold = confidence_threshold
        self.model = None
        self.analysis_count = 0
        self._initialized = False

    def load_model(self):
        print(f"[InferenceEngine] 正在加载模型: {self.model_path}")
        try:
            if os.path.exists(self.model_path):
                self.model = YOLO(self.model_path)
            else:
                print(f"[InferenceEngine] 模型文件不存在，从远程下载: {self.model_path}")
                self.model = YOLO(self.model_path)

            if hasattr(self.model, "predict"):
                print("[InferenceEngine] YOLO 模型加载成功")
            else:
                print("[InferenceEngine] 模型加载完成，但检测到不兼容的模型格式")

            self._initialized = True
        except Exception as e:
            print(f"[InferenceEngine] 模型加载失败: {e}")
            raise

    def detect_objects(self, image: np.ndarray) -> list:
        if self.model is None:
            self.load_model()

        results = self.model(image, conf=self.confidence_threshold)
        detected_objects = []

        for result in results:
            for box in result.boxes:
                label = result.names[int(box.cls[0])]
                confidence = float(box.conf[0])
                x1, y1, x2, y2 = map(float, box.xyxy[0])

                detected_objects.append(
                    DetectedObject(
                        label=label,
                        confidence=confidence,
                        bbox=BoundingBox(
                            x=x1,
                            y=y1,
                            width=x2 - x1,
                            height=y2 - y1,
                        ),
                    )
                )

        return detected_objects

    def detect_faces(self, image: np.ndarray) -> list:
        if self.model is None:
            self.load_model()

        results = self.model(image, conf=self.confidence_threshold)
        detected_faces = []

        for result in results:
            for box in result.boxes:
                label = result.names[int(box.cls[0])]
                if label == "person":
                    confidence = float(box.conf[0])
                    x1, y1, x2, y2 = map(float, box.xyxy[0])

                    detected_faces.append(
                        DetectedFace(
                            bounding_box=BoundingBox(
                                x=x1,
                                y=y1,
                                width=x2 - x1,
                                height=y2 - y1,
                            ),
                            confidence=confidence,
                        )
                    )

        return detected_faces[:5]

    def analyze_emotions(self, face_count: int) -> list:
        emotions_result = []

        for i in range(face_count):
            face_emotions = []
            remaining = 1.0

            for j in range(min(3, len(EMOTIONS))):
                if j == min(3, len(EMOTIONS)) - 1:
                    prob = remaining
                else:
                    prob = np.random.uniform(0, remaining * 0.6)
                    remaining -= prob

                face_emotions.append(
                    EmotionResult(
                        emotion=EMOTIONS[np.random.randint(len(EMOTIONS))],
                        confidence=prob,
                    )
                )

            face_emotions.sort(key=lambda x: x.confidence, reverse=True)
            dominant_emotion = face_emotions[0].emotion if face_emotions else "未知"

            emotions_result.append(
                FaceEmotion(
                    face_index=i,
                    emotions=face_emotions,
                    dominant_emotion=dominant_emotion,
                )
            )

        return emotions_result

    def analyze_image(self, image_path: str = None, image_data: np.ndarray = None) -> AnalysisResult:
        self.analysis_count += 1

        if image_data is not None:
            image = image_data
        elif image_path and os.path.exists(image_path):
            image = cv2.imread(image_path)
            if image is None:
                raise ValueError(f"无法读取图像: {image_path}")
        else:
            raise ValueError("必须提供 image_path 或 image_data")

        objects = self.detect_objects(image)
        faces = self.detect_faces(image)
        emotions = self.analyze_emotions(len(faces))

        attention_score = self._calculate_attention_score(faces, objects)

        now = datetime.now()
        result = AnalysisResult(
            id=int(now.timestamp() * 1000),
            timestamp=now.isoformat(),
            faces=faces,
            objects=objects,
            attention_score=attention_score,
            emotions=emotions,
            source=image_path,
        )

        return result

    def _calculate_attention_score(self, faces, objects) -> float:
        score = 50.0

        if len(faces) == 1:
            score += 20.0
        elif len(faces) > 1:
            score -= 10.0

        eye_openness = 0.8 + np.random.uniform(0, 0.2)
        if eye_openness < 0.7:
            score -= 15.0

        head_pose = np.random.uniform(0, 1)
        if head_pose > 0.7:
            score += 10.0
        elif head_pose < 0.3:
            score -= 15.0

        score += (np.random.uniform(0, 1) - 0.5) * 10.0

        return max(0.0, min(100.0, score))

    def is_initialized(self) -> bool:
        return self._initialized