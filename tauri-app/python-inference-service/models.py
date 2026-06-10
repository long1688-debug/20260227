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