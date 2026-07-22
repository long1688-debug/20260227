from pydantic import BaseModel
from typing import List, Optional


class BoundingBox(BaseModel):
    x: float
    y: float
    width: float
    height: float


class DetectedObject(BaseModel):
    label: str
    confidence: float
    bbox: BoundingBox


class DetectedFace(BaseModel):
    bounding_box: BoundingBox
    confidence: float


class EmotionResult(BaseModel):
    emotion: str
    confidence: float


class FaceEmotion(BaseModel):
    face_index: int
    emotions: List[EmotionResult]
    dominant_emotion: str


class AnalysisResult(BaseModel):
    id: int
    timestamp: str
    faces: List[DetectedFace]
    objects: List[DetectedObject]
    attention_score: float
    emotions: List[FaceEmotion]
    source: Optional[str]


class BatchTestResult(BaseModel):
    total: int
    correct: int
    accuracy: str
    total_detections: int
    results: List[dict]


class VisionServiceStatus(BaseModel):
    is_initialized: bool
    model_path: str
    analysis_count: int
    uptime: float


# ============ Pose / 姿态估计相关 ============

# COCO 17 关键点名称
COCO_KEYPOINT_NAMES = [
    "nose",
    "left_eye",
    "right_eye",
    "left_ear",
    "right_ear",
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
]

# COCO 骨架连接关系（用于可视化）: (起点索引, 终点索引)
COCO_SKELETON = [
    (0, 1),   # nose -> left_eye
    (0, 2),   # nose -> right_eye
    (1, 3),   # left_eye -> left_ear
    (2, 4),   # right_eye -> right_ear
    (5, 6),   # left_shoulder -> right_shoulder
    (5, 7),   # left_shoulder -> left_elbow
    (7, 9),   # left_elbow -> left_wrist
    (6, 8),   # right_shoulder -> right_elbow
    (8, 10),  # right_elbow -> right_wrist
    (5, 11),  # left_shoulder -> left_hip
    (6, 12),  # right_shoulder -> right_hip
    (11, 12), # left_hip -> right_hip
    (11, 13), # left_hip -> left_knee
    (13, 15), # left_knee -> left_ankle
    (12, 14), # right_hip -> right_knee
    (14, 16), # right_knee -> right_ankle
]


class PoseKeypoint(BaseModel):
    x: float
    y: float
    confidence: float
    name: str
    visible: bool


class PoseDetection(BaseModel):
    confidence: float
    bbox: BoundingBox
    keypoints: List[PoseKeypoint]
    # 关键点派生指标
    eye_openness: Optional[float] = None
    head_yaw: Optional[float] = None
    body_facing: Optional[str] = None


class PoseResult(BaseModel):
    id: int
    timestamp: str
    poses: List[PoseDetection]
    keypoint_count: int
    source: Optional[str] = None