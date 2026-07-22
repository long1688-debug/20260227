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
    PoseKeypoint,
    PoseDetection,
    PoseResult,
    COCO_KEYPOINT_NAMES,
)

EMOTIONS = ["专注", "开心", "困惑", "疲劳", "中性"]


class InferenceEngine:
    _instance = None

    def __new__(cls, *args, **kwargs):
        if cls._instance is None:
            cls._instance = super().__new__(cls)
        return cls._instance

    def __init__(self, model_path: str = "models/yolov8n.pt", confidence_threshold: float = 0.5,
                 pose_model_path: str = "models/yolov8n-pose.pt"):
        if hasattr(self, "_initialized") and self._initialized:
            return

        self.model_path = model_path
        self.pose_model_path = pose_model_path
        self.confidence_threshold = confidence_threshold
        self.model = None
        self.pose_model = None
        self.analysis_count = 0
        self._initialized = False

    def load_model(self):
        print(f"[InferenceEngine] 正在加载检测模型: {self.model_path}")
        try:
            if os.path.exists(self.model_path):
                self.model = YOLO(self.model_path)
            else:
                print(f"[InferenceEngine] 模型文件不存在，从远程下载: {self.model_path}")
                self.model = YOLO(self.model_path)

            if hasattr(self.model, "predict"):
                print("[InferenceEngine] YOLO 检测模型加载成功")
            else:
                print("[InferenceEngine] 模型加载完成，但检测到不兼容的模型格式")

            self._initialized = True
        except Exception as e:
            print(f"[InferenceEngine] 检测模型加载失败: {e}")
            raise

    def load_pose_model(self):
        """加载 YOLOv8-pose 姿态估计模型"""
        print(f"[InferenceEngine] 正在加载姿态模型: {self.pose_model_path}")
        try:
            if os.path.exists(self.pose_model_path):
                self.pose_model = YOLO(self.pose_model_path)
            else:
                print(f"[InferenceEngine] 姿态模型文件不存在，从远程下载: {self.pose_model_path}")
                self.pose_model = YOLO(self.pose_model_path)

            if hasattr(self.pose_model, "predict"):
                print("[InferenceEngine] YOLOv8-pose 姿态模型加载成功")
            else:
                print("[InferenceEngine] 姿态模型加载完成，但检测到不兼容的模型格式")
        except Exception as e:
            print(f"[InferenceEngine] 姿态模型加载失败: {e}")
            raise

    def detect_pose(self, image: np.ndarray) -> list:
        """使用 YOLOv8-pose 检测人体姿态和关键点

        Args:
            image: BGR 格式的 numpy 图像数组

        Returns:
            List[PoseDetection]: 检测到的人体姿态列表
        """
        if self.pose_model is None:
            self.load_pose_model()

        results = self.pose_model(image, conf=self.confidence_threshold)
        pose_detections = []

        for result in results:
            # 获取检测框
            if result.boxes is None:
                continue

            for box_idx, box in enumerate(result.boxes):
                confidence = float(box.conf[0])
                x1, y1, x2, y2 = map(float, box.xyxy[0])

                # 获取关键点数据
                keypoints_list = []
                if result.keypoints is not None:
                    kpts = result.keypoints.data
                    if kpts.dim() == 3 and kpts.shape[0] > box_idx:
                        # kpts shape: [num_persons, 17, 3] (x, y, conf)
                        person_kpts = kpts[box_idx]
                        for kpt_idx in range(min(17, person_kpts.shape[0])):
                            kpt_x = float(person_kpts[kpt_idx][0])
                            kpt_y = float(person_kpts[kpt_idx][1])
                            kpt_conf = float(person_kpts[kpt_idx][2])
                            kpt_name = COCO_KEYPOINT_NAMES[kpt_idx] if kpt_idx < len(COCO_KEYPOINT_NAMES) else f"keypoint_{kpt_idx}"
                            keypoints_list.append(PoseKeypoint(
                                x=kpt_x,
                                y=kpt_y,
                                confidence=kpt_conf,
                                name=kpt_name,
                                visible=kpt_conf > 0.5,
                            ))

                # 计算派生指标
                eye_openness = self._calculate_eye_openness(keypoints_list)
                head_yaw = self._calculate_head_yaw(keypoints_list)
                body_facing = self._estimate_body_facing(keypoints_list)

                pose_detections.append(PoseDetection(
                    confidence=confidence,
                    bbox=BoundingBox(
                        x=x1,
                        y=y1,
                        width=x2 - x1,
                        height=y2 - y1,
                    ),
                    keypoints=keypoints_list,
                    eye_openness=eye_openness,
                    head_yaw=head_yaw,
                    body_facing=body_facing,
                ))

        return pose_detections

    def _calculate_eye_openness(self, keypoints: list) -> float:
        """根据关键点计算眼睛开合度

        通过左右眼关键点的置信度和间距判断眼睛可见性和开合状态。
        返回值 [0, 1]，越大表示眼睛越睁开。
        """
        if len(keypoints) < 5:
            return 0.5

        left_eye = keypoints[1]
        right_eye = keypoints[2]
        left_ear = keypoints[3]
        right_ear = keypoints[4]

        if left_eye.confidence < 0.3 or right_eye.confidence < 0.3:
            return 0.5

        eye_distance = abs(right_eye.x - left_eye.x)
        ear_distance = eye_distance * 1.5
        if left_ear.confidence > 0.3 and right_ear.confidence > 0.3:
            ear_distance = max(abs(right_ear.x - left_ear.x), 1.0)

        ratio = min(eye_distance / ear_distance, 1.0) if ear_distance > 1.0 else 0.5
        avg_conf = (left_eye.confidence + right_eye.confidence) / 2.0
        return ratio * avg_conf

    def _calculate_head_yaw(self, keypoints: list) -> float:
        """根据关键点估计头部偏航角

        通过鼻子与左右眼的水平位置关系判断头部朝向。
        返回角度（度），0=正面，正值=向右偏，负值=向左偏。
        """
        if len(keypoints) < 5:
            return 0.0

        nose = keypoints[0]
        left_eye = keypoints[1]
        right_eye = keypoints[2]

        if nose.confidence < 0.3 or left_eye.confidence < 0.3 or right_eye.confidence < 0.3:
            return 0.0

        eye_mid_x = (left_eye.x + right_eye.x) / 2.0
        eye_distance = abs(right_eye.x - left_eye.x)
        if eye_distance < 1.0:
            return 0.0

        offset = (nose.x - eye_mid_x) / eye_distance
        return offset * 90.0

    def _estimate_body_facing(self, keypoints: list) -> str:
        """根据关键点判断身体朝向

        返回: 'front', 'front_side', 'back', 'back_side'
        """
        if len(keypoints) < 17:
            return "unknown"

        left_shoulder = keypoints[5]
        right_shoulder = keypoints[6]
        nose = keypoints[0]

        if left_shoulder.confidence < 0.3 or right_shoulder.confidence < 0.3:
            return "unknown"

        shoulder_width = abs(right_shoulder.x - left_shoulder.x)
        if shoulder_width < 1.0:
            return "unknown"

        if nose.confidence > 0.3:
            return "front" if shoulder_width > 20.0 else "front_side"
        else:
            return "back" if shoulder_width > 20.0 else "back_side"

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