import { defineStore } from 'pinia'
import { getCocoDatasetManager } from '@/services/coco-dataset'
import { getOnnxExecutionProviders, getYoloInputSize } from '@/utils/gpuDetector'
import {
  loadRules as loadPoseRules,
  saveRules as savePoseRules,
  evaluateAllRules as evaluatePoseAllRules,
  evaluateRule as evaluatePoseRule,
  createNewRule as createNewPoseRule,
  exportRules as exportPoseRules,
  importRules as importPoseRules,
  getPresetRules,
  COCO_KEYPOINTS,
  COCO_SKELETON,
} from '@/services/pose-rules'
import { useAdaptiveParamsStore } from '@/stores/adaptiveParamsStore'
import { ParamCalibrator } from '@/services/paramCalibrator'
import { getOnlineLearningClient } from '@/services/onlineLearningClient'
import { PoseEstimator } from '@/services/poseEstimator'

let visionStoreRef = null
let paramCalibrator = null

function getParamCalibrator() {
  if (!paramCalibrator) {
    const adaptiveStore = useAdaptiveParamsStore()
    adaptiveStore.loadFromRust()
    paramCalibrator = new ParamCalibrator(adaptiveStore)
  }
  return paramCalibrator
}
let yoloDetector = null
let mediaPipePoseEstimator = null

const MEDIAPIPE_TO_COCO_MAP = [0, 2, 5, 7, 8, 11, 12, 13, 14, 15, 16, 23, 24, 25, 26, 27, 28]
const COCO_KEYPOINT_NAMES = ['nose', 'left_eye', 'right_eye', 'left_ear', 'right_ear', 'left_shoulder', 'right_shoulder', 'left_elbow', 'right_elbow', 'left_wrist', 'right_wrist', 'left_hip', 'right_hip', 'left_knee', 'right_knee', 'left_ankle', 'right_ankle']

async function detectPoseWithMediaPipe(canvas) {
  if (!mediaPipePoseEstimator) {
    mediaPipePoseEstimator = new PoseEstimator()
  }
  await mediaPipePoseEstimator.initialize()

  const results = await mediaPipePoseEstimator.processFrame(canvas)
  if (!results || !results.poseLandmarks) {
    return []
  }

  const landmarks = results.poseLandmarks
  const keypoints = MEDIAPIPE_TO_COCO_MAP.map((mpIdx, cocoIdx) => {
    const lm = landmarks[mpIdx]
    return {
      x: lm.x * canvas.width,
      y: lm.y * canvas.height,
      confidence: lm.visibility ?? 0.5,
      name: COCO_KEYPOINT_NAMES[cocoIdx],
      visible: (lm.visibility ?? 0) > 0.3
    }
  })

  const xs = keypoints.map(k => k.x).filter(x => x > 0)
  const ys = keypoints.map(k => k.y).filter(y => y > 0)
  const bbox = xs.length > 0 ? {
    x: Math.min(...xs) - 10,
    y: Math.min(...ys) - 10,
    width: Math.max(...xs) - Math.min(...xs) + 20,
    height: Math.max(...ys) - Math.min(...ys) + 20
  } : { x: 0, y: 0, width: 0, height: 0 }

  const avgConf = keypoints.reduce((sum, k) => sum + k.confidence, 0) / keypoints.length

  const leftEye = landmarks[2]
  const rightEye = landmarks[5]
  const eyeOpenness = ((leftEye?.visibility ?? 0) + (rightEye?.visibility ?? 0)) / 2

  const nose = landmarks[0]
  const leftEar = landmarks[7]
  const rightEar = landmarks[8]
  let headYaw = 0
  if (leftEar && rightEar) {
    headYaw = (leftEar.x - rightEar.x) * 45
  }

  let bodyFacing = 'unknown'
  if (leftEar && rightEar) {
    const earDiff = Math.abs(leftEar.x - rightEar.x)
    if (earDiff < 0.03) {
      bodyFacing = 'front'
    } else if (leftEar.x < rightEar.x) {
      bodyFacing = 'front_side'
    } else {
      bodyFacing = 'back_side'
    }
  }

  return [{
    confidence: avgConf,
    bbox,
    keypoints,
    eye_openness: eyeOpenness,
    head_yaw: headYaw,
    body_facing: bodyFacing
  }]
}

const LOCAL_MODEL_CONFIG = {
  getModelPath() {
    return `${import.meta.env.BASE_URL}models/yolox_s.onnx`
  }
}

async function checkLocalModelAvailable() {
  try {
    const response = await fetch(LOCAL_MODEL_CONFIG.getModelPath(), { method: 'HEAD' })
    return response.ok
  } catch {
    return false
  }
}

/**
 * 获取或初始化 YOLO 检测器（优先本地模型，本地不可用时回退远程）
 */
export async function getYoloDetector() {
  if (!yoloDetector) {
    if (visionStoreRef) {
      visionStoreRef.yoloStatus = 'loading'
    }

    try {
      // === 第一步：优先尝试本地 ONNX 模型 ===
      const localAvailable = await checkLocalModelAvailable()
      if (localAvailable) {
        console.log('[VisionStore] 使用本地 ONNX 模型...')
        if (visionStoreRef) {
          visionStoreRef.detectionMode = 'local'
        }
        try {
          yoloDetector = await createLocalDetector()
          console.log('[VisionStore] 本地 ONNX 模型加载成功')
        } catch (localErr) {
          console.warn('[VisionStore] 本地模型加载失败，尝试远程:', localErr.message)
          yoloDetector = null
        }
      }

      // === 第二步：本地不可用时直接降级（离线模式，不尝试远程） ===
      if (!yoloDetector) {
        console.warn('[VisionStore] 本地模型不可用，启用降级模式...')
        if (visionStoreRef) {
          visionStoreRef.detectionMode = 'fallback'
        }
        yoloDetector = createFallbackDetector()
      }

      // === 第三步：全部失败，降级 ===
      if (!yoloDetector) {
        console.warn('[VisionStore] 所有模型加载方式均失败，启用降级模式...')
        if (visionStoreRef) {
          visionStoreRef.detectionMode = 'fallback'
        }
        yoloDetector = createFallbackDetector()
      }

      console.log('[VisionStore] YOLO 模型加载完成')
    } catch (error) {
      // 静默处理模型加载失败，自动降级到 fallback 模式
      console.warn('[VisionStore] YOLO 模型加载异常，降级:', error.message)
      if (visionStoreRef) {
        visionStoreRef.detectionMode = 'fallback'
        visionStoreRef.yoloStatus = 'error'
      }
      yoloDetector = createFallbackDetector()
    }

    if (visionStoreRef) {
      visionStoreRef.yoloStatus = 'ready'
      visionStoreRef.yoloModel = yoloDetector
    }
  }
  return yoloDetector
}

/**
 * 创建本地 ONNX 检测器（使用 onnxruntime-web 直接推理）
 * 支持 canvas / video / image / URL 输入，与 transformers.js pipeline 接口兼容
 */
async function createLocalDetector() {
  const ort = await import('onnxruntime-web')
  const { InferenceSession, Tensor } = ort

  // 配置 WASM 路径（与 backgroundSegmentation.js 保持一致，确保不依赖加载顺序）
  if (ort?.env?.wasm) {
    ort.env.wasm.wasmPaths = '/ort/'
  }

  const modelPath = LOCAL_MODEL_CONFIG.getModelPath()
  console.log('[VisionStore] 加载本地 ONNX 模型:', modelPath)

  const executionProviders = await getOnnxExecutionProviders()
  const session = await InferenceSession.create(modelPath, {
    executionProviders,
    graphOptimizationLevel: 'all',
  })
  const inputName = session.inputNames[0]   // 通常为 'images'
  const outputName = session.outputNames[0] // 通常为 'output0'
  console.log('[VisionStore] ONNX 模型输入:', inputName, '输出:', outputName, 'EP:', executionProviders)

  const INPUT_SIZE = await getYoloInputSize() // 按 GPU 类型选择：NVIDIA 640 / Intel 集显 320
  const NUM_CLASSES = 80

  // COCO 80 类标签
  const COCO_LABELS = [
    'person', 'bicycle', 'car', 'motorcycle', 'airplane', 'bus', 'train', 'truck', 'boat',
    'traffic light', 'fire hydrant', 'stop sign', 'parking meter', 'bench', 'bird', 'cat',
    'dog', 'horse', 'sheep', 'cow', 'elephant', 'bear', 'zebra', 'giraffe', 'backpack',
    'umbrella', 'handbag', 'tie', 'suitcase', 'frisbee', 'skis', 'snowboard', 'sports ball',
    'kite', 'baseball bat', 'baseball glove', 'skateboard', 'surfboard', 'tennis racket',
    'bottle', 'wine glass', 'cup', 'fork', 'knife', 'spoon', 'bowl', 'banana', 'apple',
    'sandwich', 'orange', 'broccoli', 'carrot', 'hot dog', 'pizza', 'donut', 'cake', 'chair',
    'couch', 'potted plant', 'bed', 'dining table', 'toilet', 'tv', 'laptop', 'mouse', 'remote',
    'keyboard', 'cell phone', 'microwave', 'oven', 'toaster', 'sink', 'refrigerator', 'book',
    'clock', 'vase', 'scissors', 'teddy bear', 'hair drier', 'toothbrush'
  ]

  // 缓存 canvas 用于预处理
  const preprocessCanvas = document.createElement('canvas')
  preprocessCanvas.width = INPUT_SIZE
  preprocessCanvas.height = INPUT_SIZE
  const preprocessCtx = preprocessCanvas.getContext('2d', { willReadFrequently: true })

  /**
   * NMS（非极大值抑制）
   */
  function nms(detections, iouThreshold) {
    detections.sort((a, b) => b.score - a.score)
    const keep = []
    const suppressed = new Array(detections.length).fill(false)
    for (let i = 0; i < detections.length; i++) {
      if (suppressed[i]) { continue }
      keep.push(detections[i])
      for (let j = i + 1; j < detections.length; j++) {
        if (suppressed[j]) { continue }
        const iou = calculateIoU(detections[i].bbox, detections[j].bbox)
        if (iou > iouThreshold) { suppressed[j] = true }
      }
    }
    return keep
  }

  function calculateIoU(box1, box2) {
    const x1 = Math.max(box1[0], box2[0])
    const y1 = Math.max(box1[1], box2[1])
    const x2 = Math.min(box1[2], box2[2])
    const y2 = Math.min(box1[3], box2[3])
    const intersection = Math.max(0, x2 - x1) * Math.max(0, y2 - y1)
    const area1 = (box1[2] - box1[0]) * (box1[3] - box1[1])
    const area2 = (box2[2] - box2[0]) * (box2[3] - box2[1])
    const union = area1 + area2 - intersection
    return union > 0 ? intersection / union : 0
  }

  return async (input, options = {}) => {
    const threshold = options.threshold || 0.3

    try {
      // === 1. 从输入获取 canvas 和原始尺寸 ===
      let sourceCanvas, origW, origH

      if (input instanceof HTMLCanvasElement) {
        sourceCanvas = input
        origW = input.width
        origH = input.height
      } else if (input instanceof HTMLVideoElement) {
        origW = input.videoWidth
        origH = input.videoHeight
        sourceCanvas = document.createElement('canvas')
        sourceCanvas.width = origW
        sourceCanvas.height = origH
        sourceCanvas.getContext('2d').drawImage(input, 0, 0)
      } else if (input instanceof HTMLImageElement) {
        origW = input.naturalWidth
        origH = input.naturalHeight
        sourceCanvas = document.createElement('canvas')
        sourceCanvas.width = origW
        sourceCanvas.height = origH
        sourceCanvas.getContext('2d').drawImage(input, 0, 0)
      } else if (typeof input === 'string') {
        const img = new Image()
        img.src = input
        await new Promise((resolve, reject) => {
          img.onload = resolve
          img.onerror = reject
        })
        origW = img.naturalWidth
        origH = img.naturalHeight
        sourceCanvas = document.createElement('canvas')
        sourceCanvas.width = origW
        sourceCanvas.height = origH
        sourceCanvas.getContext('2d').drawImage(img, 0, 0)
      } else {
        console.warn('[VisionStore] 本地检测器不支持的输入类型:', typeof input)
        return []
      }

      if (!origW || !origH) { return [] }

      // === 2. 预处理：resize 到 640x640（letterbox 保持长宽比） ===
      const scale = Math.min(INPUT_SIZE / origW, INPUT_SIZE / origH)
      const newW = Math.round(origW * scale)
      const newH = Math.round(origH * scale)
      const padX = Math.round((INPUT_SIZE - newW) / 2)
      const padY = Math.round((INPUT_SIZE - newH) / 2)

      preprocessCtx.fillStyle = '#808080' // 灰色填充
      preprocessCtx.fillRect(0, 0, INPUT_SIZE, INPUT_SIZE)
      preprocessCtx.drawImage(sourceCanvas, 0, 0, origW, origH, padX, padY, newW, newH)

      // === 3. 转换为 NCHW float32 tensor（归一化到 0-1） ===
      const imageData = preprocessCtx.getImageData(0, 0, INPUT_SIZE, INPUT_SIZE)
      const tensorData = new Float32Array(3 * INPUT_SIZE * INPUT_SIZE)
      const pixelData = imageData.data
      for (let i = 0; i < INPUT_SIZE * INPUT_SIZE; i++) {
        tensorData[i] = pixelData[i * 4] / 255.0                          // R
        tensorData[INPUT_SIZE * INPUT_SIZE + i] = pixelData[i * 4 + 1] / 255.0 // G
        tensorData[2 * INPUT_SIZE * INPUT_SIZE + i] = pixelData[i * 4 + 2] / 255.0 // B
      }

      const tensor = new Tensor('float32', tensorData, [1, 3, INPUT_SIZE, INPUT_SIZE])

      // === 4. 运行推理 ===
      const outputs = await session.run({ [inputName]: tensor })
      const output = outputs[outputName]
      const outputData = output.data

      // === 5. 后处理：解析 YOLOX 输出 ===
      // YOLOX 输出 shape: [1, 8400, 85] 或 [8400, 85]
      // 85 = 4 (x1, y1, x2, y2) + 1 (obj_conf) + 80 (cls_conf)
      const detections = []
      const dims = output.dims
      const stride = 4 + 1 + NUM_CLASSES // 85
      const numAnchors = dims.length === 3 ? dims[1] : (dims.length === 2 ? dims[0] : 8400)

      const sigmoid = (x) => 1.0 / (1.0 + Math.exp(-x))

      for (let i = 0; i < numAnchors; i++) {
        const offset = i * stride
        if (offset + stride > outputData.length) { break }

        const x1 = outputData[offset]
        const y1 = outputData[offset + 1]
        const x2 = outputData[offset + 2]
        const y2 = outputData[offset + 3]
        const objRaw = outputData[offset + 4]

        const objSig = sigmoid(objRaw)
        if (objSig < 0.01) { continue }

        let maxScore = 0
        let maxClassIdx = -1
        for (let c = 0; c < NUM_CLASSES; c++) {
          const clsRaw = outputData[offset + 5 + c]
          const score = objSig * sigmoid(clsRaw)
          if (score > maxScore) {
            maxScore = score
            maxClassIdx = c
          }
        }

        if (maxScore >= threshold) {
          // YOLOX bbox 是 INPUT_SIZE 空间的绝对坐标，需 letterbox 逆映射
          const origX1 = (x1 - padX) / scale
          const origY1 = (y1 - padY) / scale
          const origX2 = (x2 - padX) / scale
          const origY2 = (y2 - padY) / scale

          detections.push({
            label: COCO_LABELS[maxClassIdx] || 'object',
            score: maxScore,
            bbox: [origX1, origY1, origX2, origY2]
          })
        }
      }

      // === 6. NMS 去重 ===
      const results = nms(detections, 0.5)

      if (results.length > 0) {
        console.log(`[VisionStore] 本地 ONNX 检测到 ${results.length} 个物体:`,
          results.map(r => `${r.label}(${r.score.toFixed(2)})`).join(', '))
      }

      return results
    } catch (error) {
      console.error('[VisionStore] 本地 ONNX 推理失败:', error)
      return []
    }
  }
}

/**
 * 创建降级检测器
 * 当 YOLO 模型不可用时，返回空检测结果而非模拟数据
 */
function createFallbackDetector() {
  return async (imageUrl, options = {}) => {
    console.warn('[VisionStore] YOLO 模型不可用，降级检测器返回空结果')
    return []
  }
}

/**
 * 监听网络状态变化
 */
if (typeof window !== 'undefined') {
  window.addEventListener('online', () => {
    console.log('[VisionStore] 网络已连接')
    if (visionStoreRef) {
      visionStoreRef.isOnline = true
    }
  })
  window.addEventListener('offline', () => {
    console.log('[VisionStore] 网络已断开')
    if (visionStoreRef) {
      visionStoreRef.isOnline = false
    }
  })
}

export const useVisionStore = defineStore('vision', {
  state: () => ({
    // 分析结果列表
    analysisResults: [],
    // 当前是否在分析中
    isAnalyzing: false,
    // 当前帧图片
    currentFrame: null,
    // 检测到的人脸信息
    faces: [],
    // 检测到的物体信息
    objects: [],
    // 专注度分析结果
    attentionScore: 0,
    // 情绪分析结果
    emotions: [],
    // 摄像头流
    cameraStream: null,
    // 检测配置
    config: {
      faceDetect: true,
      objectDetect: true,
      attentionMonitor: true,
      emotionAnalysis: true,
      yoloThreshold: 0.5
    },
    // YOLO 模型状态
    yoloStatus: 'idle', // idle | loading | ready | error
    yoloModel: null,
    // 网络状态
    isOnline: navigator.onLine,
    // 检测模式: online | local | fallback
    detectionMode: 'online',
    // 分析历史记录（用于专注度计算）
    analysisHistory: [],
    // 最终得分
    finalScore: 0,
    // COCO 数据集配置
    cocoDataset: {
      localPath: 'F:\\\\coco',
      useLocalDataset: false,
      imageIndex: 0,
      images: []
    },
    // 批量测试状态
    batchTestMode: 'idle', // idle | running | paused | completed
    batchTestProgress: 0,
    batchTestTotal: 0,
    // 考试状态
    examMode: 'idle', // idle | recording | analyzing | completed
    examResults: [],
    examScore: 0,
    // ============ 姿态估计相关 ============
    // 姿态检测结果
    poses: [],
    // 当前关键点数据
    currentKeypoints: null,
    // 眼睛开合度 [0, 1]
    eyeOpenness: 1.0,
    // 头部偏航角（度）
    headYaw: 0,
    // 身体朝向
    bodyFacing: 'unknown',
    // 姿态检测是否启用
    poseEnabled: true,
    // ============ 姿态规则引擎 ============
    // 用户配置的姿态规则列表
    poseRules: [],
    // 当前帧的规则评估结果
    poseRuleResults: [],
    // 当前匹配的规则（触发的动作）
    matchedRules: []
  }),

  getters: {
    recentResults: (state) => state.analysisResults.slice(0, 10),
    resultCount: (state) => state.analysisResults.length,
    hasFace: (state) => state.faces.length > 0,
    attentionLevel: (state) => {
      if (state.attentionScore >= 80) { return '高' }
      if (state.attentionScore >= 50) { return '中' }
      return '低'
    },
    yoloReady: (state) => state.yoloStatus === 'ready',
    yoloLoading: (state) => state.yoloStatus === 'loading',
    detectionModeText: (state) => {
      const modes = {
        online: '🌐 在线模式',
        local: '💾 本地模式',
        fallback: '⚠️ 降级模式'
      }
      return modes[state.detectionMode] || state.detectionMode
    },
    isUsingOnlineMode: (state) => state.detectionMode === 'online',
    isUsingLocalMode: (state) => state.detectionMode === 'local',
    // ============ 姿态估计 getters ============
    hasPoses: (state) => state.poses.length > 0,
    keypointCount: (state) => {
      let total = 0
      for (const pose of state.poses) {
        total += (pose.keypoints?.length || 0)
      }
      return total
    },
    isLookingAway: (state) => {
      // 头部偏航角超过 35 度认为在偏头/走神
      return Math.abs(state.headYaw) > 35
    },
    isEyeClosed: (state) => {
      // 眼睛开合度低于 0.3 认为闭眼
      return state.eyeOpenness < 0.3
    },
    // COCO 骨架连接关系（用于前端可视化）
    cocoSkeleton: () => [
      [0, 1], [0, 2], [1, 3], [2, 4],         // 头部
      [5, 6], [5, 7], [7, 9],                   // 左臂
      [6, 8], [8, 10],                          // 右臂
      [5, 11], [6, 12], [11, 12],               // 躯干
      [11, 13], [13, 15],                       // 左腿
      [12, 14], [14, 16]                        // 右腿
    ],
    // COCO 17 关键点名称
    cocoKeypointNames: () => [
      'nose', 'left_eye', 'right_eye', 'left_ear', 'right_ear',
      'left_shoulder', 'right_shoulder', 'left_elbow', 'right_elbow',
      'left_wrist', 'right_wrist', 'left_hip', 'right_hip',
      'left_knee', 'right_knee', 'left_ankle', 'right_ankle'
    ]
  },

  actions: {
    // 添加分析结果
    addAnalysisResult(result) {
      this.analysisResults.unshift({
        id: Date.now(),
        time: new Date().toLocaleTimeString(),
        ...result
      })

      // 保持最多100条记录
      if (this.analysisResults.length > 100) {
        this.analysisResults.pop()
      }
    },

    // 清除所有结果
    clearResults() {
      this.analysisResults = []
      this.faces = []
      this.objects = []
      this.emotions = []
      this.attentionScore = 0
      this.finalScore = 0
      this.analysisHistory = []
    },

    // 获取分析结果
    getAnalysisResults() {
      return this.analysisResults
    },

    // 开始分析
    startAnalysis() {
      this.isAnalyzing = true
    },

    // 停止分析
    stopAnalysis() {
      this.isAnalyzing = false
    },

    // 设置当前帧
    setCurrentFrame(frame) {
      this.currentFrame = frame
    },

    // 设置检测配置
    setConfig(config) {
      this.config = { ...this.config, ...config }
    },

    // 预加载 YOLO 模型
    async preloadYoloModel() {
      visionStoreRef = this
      try {
        await getYoloDetector()
        return true
      } catch (error) {
        console.error('[VisionStore] YOLO 模型预加载失败:', error)
        this.yoloStatus = 'error'
        return false
      }
    },

    // 重置 YOLO 模型（用于网络切换后重新加载）
    async resetYoloModel() {
      yoloDetector = null
      this.yoloStatus = 'idle'
      this.yoloModel = null
      await this.preloadYoloModel()
    },

    // 获取当前网络状态
    getNetworkStatus() {
      this.isOnline = navigator.onLine
      return this.isOnline
    },

    // 手动设置检测模式
    setDetectionMode(mode) {
      this.detectionMode = mode
    },

    // ============ COCO 数据集相关 ============
    // 设置本地 COCO 数据集路径
    async setCocoDatasetPath(path) {
      this.cocoDataset.localPath = path
      const manager = getCocoDatasetManager()
      manager.setLocalPath(path)

      // 同步路径到 Rust 后端
      if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
        try {
          const { invoke } = window.__TAURI_INTERNALS__
          await invoke('set_coco_dataset_path', { path })
          console.log(`[VisionStore] Rust 后端 COCO 路径已同步: ${path}`)
        } catch (err) {
          console.warn('[VisionStore] 设置 Rust COCO 路径失败:', err?.message || err)
        }
      }

      console.log(`[VisionStore] COCO 数据集路径已设置为: ${path}`)
    },

    // 启用/禁用本地 COCO 数据集模式
    setUseCocoDataset(use) {
      this.cocoDataset.useLocalDataset = use
      getCocoDatasetManager().config.useLocalDataset = use
      console.log(`[VisionStore] COCO 本地数据集模式: ${use ? '启用' : '禁用'}`)
    },

    // 加载本地 COCO 数据集图片列表
    async loadCocoDatasetImages(valDir = true) {
      const manager = getCocoDatasetManager()
      const images = await manager.loadImages(valDir)

      this.cocoDataset.images = images
      this.cocoDataset.imageIndex = 0
      console.log(`[VisionStore] 已加载 ${images.length} 张 COCO 图片`)
      return images
    },

    // 获取当前 COCO 图片
    getCurrentCocoImage() {
      if (this.cocoDataset.images.length === 0) { return null }
      return this.cocoDataset.images[this.cocoDataset.imageIndex]
    },

    // 下一张 COCO 图片
    nextCocoImage() {
      if (this.cocoDataset.images.length === 0) { return null }
      this.cocoDataset.imageIndex = (this.cocoDataset.imageIndex + 1) % this.cocoDataset.images.length
      return this.getCurrentCocoImage()
    },

    // 上一张 COCO 图片
    prevCocoImage() {
      if (this.cocoDataset.images.length === 0) { return null }
      const len = this.cocoDataset.images.length
      this.cocoDataset.imageIndex = (this.cocoDataset.imageIndex - 1 + len) % len
      return this.getCurrentCocoImage()
    },

    // 验证数据集是否完整
    async validateCocoDataset() {
      const manager = getCocoDatasetManager()
      return await manager.validateDataset()
    },

    // 获取数据集统计信息
    async getCocoDatasetStats() {
      const manager = getCocoDatasetManager()
      return await manager.getStatistics()
    },

    // 搜索包含指定类别的图片
    async searchCocoImagesByCategory(categoryName, maxResults = 10) {
      const manager = getCocoDatasetManager()
      return await manager.searchImagesByCategory(categoryName, maxResults)
    },

    // 分析本地 COCO 图片
    async analyzeCocoImage(imagePath) {
      console.log(`[VisionStore] 分析 COCO 图片: ${imagePath}`)
      try {
        const img = new Image()
        img.crossOrigin = 'anonymous'

        // 转换本地路径为可访问的 URL
        let imageUrl = imagePath
        if (typeof window !== 'undefined' && window.__TAURI__) {
          // Tauri 环境：使用 convertFileSrc 转换路径
          const { convertFileSrc } = await import('@tauri-apps/api/core')
          imageUrl = convertFileSrc(imagePath)
        }

        await new Promise((resolve, reject) => {
          img.onload = resolve
          img.onerror = reject
          img.src = imageUrl
        })

        // 创建 canvas 并绘制图片
        const canvas = document.createElement('canvas')
        canvas.width = img.width
        canvas.height = img.height
        const ctx = canvas.getContext('2d')
        ctx.drawImage(img, 0, 0)

        // 执行分析
        const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height)
        const results = await this.performAnalysis(imageData)
        this.addAnalysisResult({ ...results, source: 'coco', imagePath })

        return results
      } catch (error) {
        console.error('[VisionStore] 分析 COCO 图片失败:', error)
        throw error
      }
    },

    // ============ 教学演示相关 ============
    // 演示模式状态
    demoMode: 'idle', // idle | running | paused
    demoCurrentStep: 0,
    demoResults: [],

    // 开始教学演示
    async startTeachingDemo() {
      this.demoMode = 'running'
      this.demoCurrentStep = 0
      this.demoResults = []
      console.log('[VisionStore] 开始教学演示')

      // 确保模型已加载
      if (this.yoloStatus !== 'ready') {
        await this.preloadYoloModel()
      }

      // 加载演示用的 COCO 图片（从数据集中随机选取几张）
      const images = await this.loadCocoDatasetImages(true)
      if (images.length > 0) {
        // 随机选取 5 张用于演示
        const demoImages = this.shuffleArray([...images]).slice(0, 5)
        for (const img of demoImages) {
          if (this.demoMode !== 'running') { break }

          const result = await this.analyzeCocoImage(img.fullPath || img.path)
          this.demoResults.push({
            ...img,
            result,
            timestamp: Date.now()
          })
          this.demoCurrentStep++
        }
      }

      this.demoMode = 'idle'
      console.log('[VisionStore] 教学演示完成')
      return this.demoResults
    },

    // 停止教学演示
    stopTeachingDemo() {
      this.demoMode = 'idle'
      console.log('[VisionStore] 教学演示已停止')
    },

    // 打乱数组顺序
    shuffleArray(array) {
      for (let i = array.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [array[i], array[j]] = [array[j], array[i]]
      }
      return array
    },

    // ============ 批量测试相关 ============
    // 批量测试状态
    batchTestMode: 'idle', // idle | running | paused | completed
    batchTestProgress: 0,
    batchTestTotal: 0,
    batchTestResults: [],

    // 开始批量测试
    async startBatchTest(options = {}) {
      const {
        maxImages = 100,  // 最大测试图片数
        showProgress = true  // 是否显示进度
      } = options

      this.batchTestMode = 'running'
      this.batchTestProgress = 0
      this.batchTestResults = []

      console.log(`[VisionStore] 开始批量测试（最多 ${maxImages} 张图片）`)

      // 确保模型已加载
      if (this.yoloStatus !== 'ready') {
        await this.preloadYoloModel()
      }

      // 加载 COCO 数据集
      const images = await this.loadCocoDatasetImages(true)
      if (images.length === 0) {
        console.warn('[VisionStore] 未找到 COCO 数据集图片')
        this.batchTestMode = 'idle'
        return this.batchTestResults
      }

      // 限制测试数量
      const testImages = images.slice(0, maxImages)
      this.batchTestTotal = testImages.length

      let correctCount = 0
      let totalDetections = 0

      for (let i = 0; i < testImages.length; i++) {
        if (this.batchTestMode !== 'running') { break }

        const img = testImages[i]
        try {
          const result = await this.analyzeCocoImage(img.fullPath || img.path)

          // 统计检测结果
          const detectedLabels = result.objects?.map(o => o.label) || []
          const hasObjects = detectedLabels.length > 0

          // 检测成功率：成功检测到物体即计为通过（无 COCO 标注数据时使用检测率代替准确率）
          const isCorrect = hasObjects && (result.objects?.[0]?.confidence || 0) > 0.3

          this.batchTestResults.push({
            imageName: img.name,
            result,
            detectedCount: detectedLabels.length,
            isCorrect,
            confidence: result.objects?.[0]?.confidence || 0
          })

          if (isCorrect) { correctCount++ }
          totalDetections += detectedLabels.length
        } catch (e) {
          this.batchTestResults.push({
            imageName: img.name,
            error: e.message,
            isCorrect: false
          })
        }

        this.batchTestProgress = i + 1

        // 每 10 张输出一次日志
        if ((i + 1) % 10 === 0) {
          console.log(`[VisionStore] 批量测试进度: ${i + 1}/${this.batchTestTotal}`)
        }
      }

      this.batchTestMode = 'completed'
      const detectionRate = this.batchTestTotal > 0 ? (correctCount / this.batchTestTotal * 100).toFixed(1) : 0
      console.log(`[VisionStore] 批量测试完成: 检测到 ${totalDetections} 个物体, 检测率 ${detectionRate}%`)

      return {
        total: this.batchTestTotal,
        correct: correctCount,
        accuracy: detectionRate,
        accuracyNote: '检测率（无标注数据时基于检测成功率计算）',
        totalDetections,
        results: this.batchTestResults
      }
    },

    // 停止批量测试
    stopBatchTest() {
      this.batchTestMode = 'idle'
      console.log('[VisionStore] 批量测试已停止')
    },

    // 获取批量测试统计
    getBatchTestStats() {
      const results = this.batchTestResults
      const correct = results.filter(r => r.isCorrect).length
      return {
        total: results.length,
        correct,
        accuracy: results.length > 0 ? (correct / results.length * 100).toFixed(1) : 0,
        totalDetections: results.reduce((sum, r) => sum + (r.detectedCount || 0), 0)
      }
    },

    // ============ 参考图片对照相关 ============
    // 获取指定类别的 COCO 参考图片
    async getReferenceImagesForCategory(category, count = 3) {
      const images = await this.loadCocoDatasetImages(true)
      if (images.length === 0) { return [] }

      // 加载图片并检测，筛选出包含指定类别的图片
      const referenceImages = []
      let checkedCount = 0

      for (const img of images) {
        if (referenceImages.length >= count) { break }

        try {
          const result = await this.analyzeCocoImage(img.fullPath || img.path)
          const hasCategory = result.objects?.some(
            o => o.label.toLowerCase() === category.toLowerCase()
          )

          if (hasCategory) {
            referenceImages.push({
              ...img,
              detectedObjects: result.objects.filter(
                o => o.label.toLowerCase() === category.toLowerCase()
              )
            })
          }
        } catch (e) {
          // 忽略分析失败的图片
        }

        checkedCount++
        // 最多检查 200 张图片
        if (checkedCount >= 200) { break }
      }

      console.log(`[VisionStore] 找到 ${referenceImages.length} 张 ${category} 参考图片`)
      return referenceImages
    },

    // ============ 实操视频考试评分相关 ============
    // 考试状态
    examMode: 'idle', // idle | recording | analyzing | completed
    examResults: [],
    examScore: 0,

    // 开始考试录制
    startExam(examConfig = {}) {
      const {
        duration = 60,  // 考试时长（秒）
        requiredObjects = [],  // 需要检测的物体列表
        minConfidence = 0.5  // 最小置信度
      } = examConfig

      this.examMode = 'recording'
      this.examResults = []
      this.examScore = 0

      console.log(`[VisionStore] 开始考试: 时长 ${duration}秒, 需检测 ${requiredObjects.length} 种物体`)

      return {
        duration,
        requiredObjects,
        minConfidence,
        startTime: Date.now()
      }
    },

    // 添加考试帧结果
    addExamFrameResult(frameResult) {
      if (this.examMode !== 'recording') { return }

      this.examResults.push({
        ...frameResult,
        timestamp: Date.now()
      })
    },

    // 分析并评分考试结果
    analyzeExamResults(examConfig = {}) {
      const {
        requiredObjects = [],
        minConfidence = 0.5
      } = examConfig

      this.examMode = 'analyzing'
      console.log(`[VisionStore] 分析考试结果: ${this.examResults.length} 帧`)

      // 统计每种物体被检测到的次数
      const objectDetectionCount = {}
      const objectDetectionFrames = {}

      for (const frame of this.examResults) {
        for (const obj of frame.objects || []) {
          if (obj.confidence >= minConfidence) {
            objectDetectionCount[obj.label] = (objectDetectionCount[obj.label] || 0) + 1
            if (!objectDetectionFrames[obj.label]) {
              objectDetectionFrames[obj.label] = []
            }
            objectDetectionFrames[obj.label].push(frame.timestamp)
          }
        }
      }

      // 计算每种物体的得分
      let totalScore = 0
      const objectScores = []

      for (const required of requiredObjects) {
        const detected = objectDetectionCount[required] || 0
        const totalFrames = this.examResults.length
        const detectionRate = totalFrames > 0 ? detected / totalFrames : 0

        // 得分规则：检测到 30% 以上的帧给满分，否则按比例扣分
        const threshold = 0.3
        let score = 0
        if (detectionRate >= threshold) {
          score = 100
        } else {
          score = Math.round((detectionRate / threshold) * 100)
        }

        objectScores.push({
          object: required,
          detected,
          totalFrames,
          detectionRate: (detectionRate * 100).toFixed(1),
          score
        })

        totalScore += score
      }

      // 平均分
      const finalScore = requiredObjects.length > 0
        ? Math.round(totalScore / requiredObjects.length)
        : 0

      this.examScore = finalScore
      this.examMode = 'completed'

      const analysis = {
        totalFrames: this.examResults.length,
        score: finalScore,
        objectScores,
        detectedObjects: Object.keys(objectDetectionCount),
        detectionDetails: objectDetectionCount
      }

      console.log(`[VisionStore] 考试评分完成: ${finalScore}分`, analysis)

      return analysis
    },

    // 获取考试评分详情
    getExamGradeDetails() {
      return {
        mode: this.examMode,
        score: this.examScore,
        totalFrames: this.examResults.length,
        results: this.examResults
      }
    },

    // 重置考试
    resetExam() {
      this.examMode = 'idle'
      this.examResults = []
      this.examScore = 0
      console.log('[VisionStore] 考试已重置')
    },

    // 获取 YOLO 模型状态
    getYoloStatus() {
      return this.yoloStatus
    },

    // 更新人脸检测结果
    setFaces(faces) {
      this.faces = faces
    },

    // 更新物体检测结果
    setObjects(objects) {
      this.objects = objects
    },

    // 更新专注度分数
    setAttentionScore(score) {
      this.attentionScore = Math.round(score)
      this.analysisHistory.push({
        score,
        timestamp: Date.now()
      })
      // 保留最近30秒的历史
      const thirtySecondsAgo = Date.now() - 30000
      this.analysisHistory = this.analysisHistory.filter(h => h.timestamp > thirtySecondsAgo)
    },

    // 更新情绪分析结果
    setEmotions(emotions) {
      this.emotions = emotions
    },

    // 计算最终得分
    calculateFinalScore() {
      if (this.analysisHistory.length === 0) {
        this.finalScore = 0
        return
      }
      // 基于专注度历史计算平均得分
      const avgScore = this.analysisHistory.reduce((sum, h) => sum + h.score, 0) / this.analysisHistory.length
      this.finalScore = Math.round(avgScore)
    },

    // 初始化摄像头
    async initCamera(constraints = { video: true, audio: false }) {
      try {
        this.cameraStream = await navigator.mediaDevices.getUserMedia(constraints)
        return this.cameraStream
      } catch (error) {
        console.error('[VisionStore] 摄像头初始化失败:', error)
        throw error
      }
    },

    // 停止摄像头
    stopCamera() {
      if (this.cameraStream) {
        this.cameraStream.getTracks().forEach(track => track.stop())
        this.cameraStream = null
      }
    },

    // 从视频元素捕获帧
    captureFrameFromVideo(videoElement) {
      if (!videoElement) { return null }

      const canvas = document.createElement('canvas')
      canvas.width = videoElement.videoWidth || 640
      canvas.height = videoElement.videoHeight || 480
      const ctx = canvas.getContext('2d')

      try {
        ctx.drawImage(videoElement, 0, 0, canvas.width, canvas.height)
        return canvas
      } catch (error) {
        console.error('[VisionStore] 帧捕获失败:', error)
        return null
      }
    },

    // 分析单帧图像
    async analyzeFrame(frame) {
      this.startAnalysis()

      try {
        const results = await this.performAnalysis(frame)
        this.addAnalysisResult(results)
        return results
      } catch (error) {
        console.error('[VisionStore] 分析失败:', error)
        throw error
      } finally {
        this.stopAnalysis()
      }
    },

    // 执行分析（核心逻辑）
    async performAnalysis(input) {
      const results = {
        faces: [],
        objects: [],
        attention: 0,
        emotions: [],
        timestamp: new Date().toISOString()
      }

      // 如果输入是 Canvas 或 Image，直接分析
      // 如果输入是视频元素，先捕获帧
      let imageData
      if (input instanceof HTMLVideoElement) {
        const canvas = this.captureFrameFromVideo(input)
        if (canvas) {
          imageData = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height)
        }
      } else if (input instanceof HTMLCanvasElement) {
        imageData = input.getContext('2d').getImageData(0, 0, input.width, input.height)
      } else if (input instanceof ImageData) {
        imageData = input
      } else {
        throw new Error('不支持的输入类型')
      }

      // 人脸检测
      if (this.config.faceDetect) {
        results.faces = await this.detectFaces(imageData)
        this.setFaces(results.faces)
      }

      // 物体检测
      if (this.config.objectDetect) {
        results.objects = await this.detectObjects(imageData)
        this.setObjects(results.objects)
      }

      // 专注度监测
      if (this.config.attentionMonitor) {
        results.attention = await this.analyzeAttention(results.faces, imageData)
        this.setAttentionScore(results.attention)
      }

      // 情绪分析
      if (this.config.emotionAnalysis && results.faces.length > 0) {
        results.emotions = await this.analyzeEmotions(results.faces)
        this.setEmotions(results.emotions)
      }

      // 更新最终得分
      this.calculateFinalScore()

      return results
    },

    // 人脸检测 - 使用 Face Detection API
    async detectFaces(imageData) {
      const faces = []

      // 尝试使用浏览器原生 Face Detection API
      if ('FaceDetector' in window) {
        try {
          const detector = new FaceDetector({ fastMode: true, maxDetectedFaces: 10 })
          const canvas = document.createElement('canvas')
          canvas.width = imageData.width
          canvas.height = imageData.height
          canvas.getContext('2d').putImageData(imageData, 0, 0)
          const detectedFaces = await detector.detect(canvas)

          for (const face of detectedFaces) {
            faces.push({
              boundingBox: {
                x: face.boundingBox.x,
                y: face.boundingBox.y,
                width: face.boundingBox.width,
                height: face.boundingBox.height
              },
              confidence: face.score || 0.9
            })
          }
        } catch (e) {
          console.warn('[VisionStore] FaceDetector API 失败:', e)
        }
      }

      // 未检测到人脸时返回空数组，不生成模拟数据
      if (faces.length === 0) {
        console.debug('[VisionStore] 未检测到人脸')
      }

      return faces
    },

    // 物体检测 - 优先 Rust 后端，降级 JS ONNX
    async detectObjects(imageData) {
      const objects = []

      try {
        const canvas = document.createElement('canvas')
        canvas.width = imageData.width
        canvas.height = imageData.height
        canvas.getContext('2d').putImageData(imageData, 0, 0)

        const adaptiveStore = useAdaptiveParamsStore()
        const adaptiveThreshold = adaptiveStore.yoloThresholdValue
        const threshold = adaptiveThreshold || this.config.yoloThreshold || 0.5

        // === 优先尝试 Rust 后端推理 ===
        if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
          try {
            const { invoke } = window.__TAURI_INTERNALS__
            const dataUrl = canvas.toDataURL('image/jpeg', 0.85)
            const imageBase64 = dataUrl.split(',')[1]

            const modelLoaded = await invoke('is_pose_model_loaded')
            if (!modelLoaded) {
              const { resourceDir, join } = await import('@tauri-apps/api/path')
              const modelDir = await join(await resourceDir(), 'models')
              await invoke('load_pose_models', { modelDir })
              console.log('[VisionStore] Rust YOLOX 模型已加载')
            }

            const rustResults = await invoke('detect_objects_command', { imageBase64 })

            for (const item of rustResults) {
              if (item.confidence >= threshold) {
                objects.push({
                  label: item.label,
                  confidence: item.confidence,
                  bbox: {
                    x: item.bbox.x,
                    y: item.bbox.y,
                    width: item.bbox.width,
                    height: item.bbox.height
                  }
                })
              }
            }

            console.log(`[VisionStore] Rust YOLOX 检测到 ${objects.length} 个物体 (threshold=${threshold.toFixed(2)})`)

            try {
              getParamCalibrator().updateConfidenceDist(objects.map(o => o.confidence))
            } catch (_) { /* 校准失败不影响推理 */ }

            try {
              const olClient = getOnlineLearningClient()
              if (olClient.enabled && olClient.hasDifficultSample(objects)) {
                const b64 = canvas.toDataURL('image/jpeg', 0.85).split(',')[1]
                olClient.uploadDifficultSample(b64, objects, {
                  width: imageData.width,
                  height: imageData.height,
                  mode: 'detection',
                })
              }
            } catch (_) { /* 在线学习旁路失败不影响推理 */ }

            return objects
          } catch (rustErr) {
            console.warn('[VisionStore] Rust 后端检测失败，降级到 JS ONNX:', rustErr.message)
          }
        }

        // === 降级：JS ONNX 推理 ===
        const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
        const imageUrl = URL.createObjectURL(blob)

        const detector = await getYoloDetector()

        const results = await detector(imageUrl, {
          threshold,
          percentage: true
        })

        URL.revokeObjectURL(imageUrl)

        for (const item of results) {
          objects.push({
            label: item.label,
            confidence: item.score,
            bbox: {
              x: (item.box.xc / 100) * imageData.width - (item.box.width / 100) * imageData.width / 2,
              y: (item.box.yc / 100) * imageData.height - (item.box.height / 100) * imageData.height / 2,
              width: (item.box.width / 100) * imageData.width,
              height: (item.box.height / 100) * imageData.height
            }
          })
        }

        try {
          getParamCalibrator().updateConfidenceDist(objects.map(o => o.confidence))
        } catch (_) { /* 校准失败不影响推理 */ }

        try {
          const olClient = getOnlineLearningClient()
          if (olClient.enabled && olClient.hasDifficultSample(objects)) {
            const b64 = canvas.toDataURL('image/jpeg', 0.85).split(',')[1]
            olClient.uploadDifficultSample(b64, objects, {
              width: imageData.width,
              height: imageData.height,
              mode: 'detection',
            })
          }
        } catch (_) { /* 在线学习旁路失败不影响推理 */ }

        console.log(`[VisionStore] JS YOLO 检测到 ${objects.length} 个物体 (threshold=${threshold.toFixed(2)})`)
      } catch (error) {
        console.error('[VisionStore] YOLO 检测失败:', error)
        return []
      }

      return objects
    },

    // 专注度分析 - 基于姿态关键点的真实数据
    async analyzeAttention(faces, imageData) {
      let score = 50 // 基础分数

      // 人脸数量影响分数
      if (faces.length === 1) {
        score += 20 // 单人专注
      } else if (faces.length > 1) {
        score -= 10 // 多人可能注意力分散
      }

      // 使用真实关键点数据替代随机模拟
      if (this.currentKeypoints && this.currentKeypoints.length >= 5) {
        const kpts = this.currentKeypoints

        // --- 眼睛开合度 ---
        const leftEye = kpts[1]
        const rightEye = kpts[2]
        const leftEar = kpts[3]
        const rightEar = kpts[4]

        let eyeOpenness = 0.8 // 默认值
        if (leftEye?.confidence > 0.3 && rightEye?.confidence > 0.3) {
          const eyeDist = Math.abs(rightEye.x - leftEye.x)
          let earDist = eyeDist * 1.5
          if (leftEar?.confidence > 0.3 && rightEar?.confidence > 0.3) {
            earDist = Math.max(Math.abs(rightEar.x - leftEar.x), 1)
          }
          const ratio = earDist > 1 ? Math.min(eyeDist / earDist, 1.0) : 0.5
          eyeOpenness = ratio * (leftEye.confidence + rightEye.confidence) / 2
        }
        this.eyeOpenness = eyeOpenness

        // --- 头部偏航角 ---
        const nose = kpts[0]
        let headYaw = 0
        if (nose?.confidence > 0.3 && leftEye?.confidence > 0.3 && rightEye?.confidence > 0.3) {
          const eyeMidX = (leftEye.x + rightEye.x) / 2
          const eyeDist = Math.abs(rightEye.x - leftEye.x)
          if (eyeDist > 1) {
            headYaw = ((nose.x - eyeMidX) / eyeDist) * 90
          }
        }
        this.headYaw = headYaw

        // 旁路：采集关键点用于自适应基线校准
        let adaptiveScore = null
        try {
          const calibrator = getParamCalibrator()
          calibrator.updateAttentionBaseline(kpts)
          adaptiveScore = calibrator.getAttentionScore(eyeOpenness, headYaw)
        } catch (_) { /* 校准失败不影响推理 */ }

        if (adaptiveScore !== null) {
          // 自适应基线打分（基于个人统计分布）
          score = adaptiveScore
          if (faces.length === 1) { score += 5 }
        } else {
          // 回退：硬编码阈值
          if (eyeOpenness < 0.3) {
            score -= 20
          } else if (eyeOpenness < 0.5) {
            score -= 10
          } else if (eyeOpenness > 0.7) {
            score += 10
          }

          const absYaw = Math.abs(headYaw)
          if (absYaw < 15) {
            score += 15
          } else if (absYaw < 35) {
            score += 5
          } else if (absYaw < 60) {
            score -= 15
          } else {
            score -= 25
          }
        }

        // --- 身体朝向 ---
        const leftShoulder = kpts[5]
        const rightShoulder = kpts[6]
        if (leftShoulder?.confidence > 0.3 && rightShoulder?.confidence > 0.3) {
          const shoulderWidth = Math.abs(rightShoulder.x - leftShoulder.x)
          if (nose?.confidence > 0.3) {
            this.bodyFacing = shoulderWidth > 20 ? 'front' : 'front_side'
          } else {
            this.bodyFacing = shoulderWidth > 20 ? 'back' : 'back_side'
            score -= 10 // 背对镜头
          }
        }

        console.log(`[VisionStore] 专注度(关键点): eyeOpen=${eyeOpenness.toFixed(2)}, yaw=${headYaw.toFixed(1)}, facing=${this.bodyFacing}, score=${score}`)
      } else {
        // 无关键点数据时，使用固定中性值（不使用随机估算）
        this.eyeOpenness = 0.8
        this.headYaw = 0
        console.warn('[VisionStore] 无关键点数据，专注度使用固定中性值')
      }

      // 确保分数在 0-100 范围内
      return Math.max(0, Math.min(100, score))
    },

    // 情绪分析
    async analyzeEmotions(faces) {
      const emotions = []

      // 情绪分析需要专门的情绪识别模型
      // 当前版本未集成情绪识别模型，返回基于专注度分析的推断结果
      for (const face of faces) {
        // 基于人脸置信度和已有专注度数据给出基础情绪推断
        const attentionScore = this.attentionScore || 50
        let dominantEmotion = '专注'
        const faceEmotions = []

        if (attentionScore > 70) {
          faceEmotions.push({ emotion: '专注', confidence: 0.7 })
          dominantEmotion = '专注'
        } else if (attentionScore > 40) {
          faceEmotions.push({ emotion: '专注', confidence: 0.4 })
          faceEmotions.push({ emotion: '困惑', confidence: 0.3 })
          dominantEmotion = '专注'
        } else {
          faceEmotions.push({ emotion: '疲劳', confidence: 0.5 })
          faceEmotions.push({ emotion: '困惑', confidence: 0.3 })
          dominantEmotion = '疲劳'
        }

        emotions.push({
          faceIndex: emotions.length,
          emotions: faceEmotions,
          dominantEmotion
        })
      }

      return emotions
    },

    // ============ 模型热重载（L3） ============

    async reloadYoloModel() {
      yoloDetector = null
      this.yoloStatus = 'idle'
      console.log('[VisionStore] YOLO 模型已重置，下次推理将重新加载')
    },

    async reloadPoseModel(modelDir) {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        const result = await invoke('reload_pose_model', { modelDir })
        console.log('[VisionStore] 姿态模型热重载成功:', result)
        return result
      } catch (e) {
        console.error('[VisionStore] 姿态模型热重载失败:', e)
        throw e
      }
    },

    async reloadTrackerModel(modelPath) {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        const result = await invoke('reload_tracker_model', { modelPath })
        console.log('[VisionStore] 跟踪模型热重载成功:', result)
        return result
      } catch (e) {
        console.error('[VisionStore] 跟踪模型热重载失败:', e)
        throw e
      }
    },

    async getModelVersions(modelName) {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        return await invoke('get_model_versions', { name: modelName })
      } catch (e) {
        console.warn('[VisionStore] 获取模型版本失败:', e)
        return []
      }
    },

    async rollbackModel(modelName, version) {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        return await invoke('rollback_model', { name: modelName, toVersion: version })
      } catch (e) {
        console.error('[VisionStore] 模型回滚失败:', e)
        throw e
      }
    },

    // ============ 姿态估计 ============

    // 调用 Rust 后端的 pose 推理命令
    async detectPose(imageData) {
      const poses = []

      try {
        const canvas = document.createElement('canvas')
        canvas.width = imageData.width
        canvas.height = imageData.height
        canvas.getContext('2d').putImageData(imageData, 0, 0)

        const dataUrl = canvas.toDataURL('image/jpeg', 0.85)
        const imageBase64 = dataUrl.split(',')[1]

        let result = null
        let usedFallback = false

        if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
          try {
            const { invoke } = window.__TAURI_INTERNALS__

            const modelLoaded = await invoke('is_pose_model_loaded')
            if (!modelLoaded) {
              const { resourceDir, join } = await import('@tauri-apps/api/path')
              const modelDir = await join(await resourceDir(), 'models')
              await invoke('load_pose_models', { modelDir })
              console.log('[VisionStore] Rust pose 模型已加载')
            }

            result = await invoke('detect_pose', { imageBase64 })
          } catch (rustErr) {
            console.warn('[VisionStore] Rust 后端 pose 推理失败，降级到 JS MediaPipe Pose:', rustErr.message)
            usedFallback = true
          }
        } else {
          console.warn('[VisionStore] Tauri 后端不可用，降级到 JS MediaPipe Pose')
          usedFallback = true
        }

        if (usedFallback) {
          const mpResults = await detectPoseWithMediaPipe(canvas)
          result = {
            success: true,
            detections: mpResults
          }
        }

        if (!result || !result.success) {
          throw new Error(result?.message || 'Pose 推理返回失败')
        }

        for (const pose of result.detections || []) {
          const keypoints = (pose.keypoints || []).map(kp => ({
            x: kp.x,
            y: kp.y,
            confidence: kp.confidence,
            name: kp.name,
            visible: kp.confidence > 0.3
          }))

          poses.push({
            confidence: pose.confidence,
            bbox: {
              x: pose.bbox.x,
              y: pose.bbox.y,
              width: pose.bbox.width,
              height: pose.bbox.height
            },
            keypoints,
            eyeOpenness: pose.eye_openness,
            headYaw: pose.head_yaw,
            bodyFacing: pose.body_facing
          })
        }

        this.poses = poses
        if (poses.length > 0) {
          this.currentKeypoints = poses[0].keypoints
          this.eyeOpenness = poses[0].eyeOpenness ?? 1.0
          this.headYaw = poses[0].headYaw ?? 0
          this.bodyFacing = poses[0].bodyFacing ?? 'unknown'
        } else {
          this.currentKeypoints = null
        }

        // 旁路 L4：低置信度姿态样本上报到在线学习服务
        try {
          const olClient = getOnlineLearningClient()
          if (olClient.enabled) {
            const lowConfPoses = poses.filter(p => (p.confidence || 0) >= 0.3 && (p.confidence || 0) <= 0.7)
            if (lowConfPoses.length > 0) {
              olClient.uploadDifficultSample(imageBase64, lowConfPoses, {
                width: imageData.width,
                height: imageData.height,
                mode: 'poseAnalysis',
              })
            }
          }
        } catch (_) { /* 在线学习旁路失败不影响推理 */ }

        console.log(`[VisionStore] Pose 检测到 ${poses.length} 个人体`)

        if (this.poseRules.length > 0) {
          this.evaluateCurrentPose()
        }
      } catch (error) {
        console.error('[VisionStore] Pose 检测失败:', error)
      }

      return poses
    },

    // 设置姿态检测开关
    setPoseEnabled(enabled) {
      this.poseEnabled = enabled
      if (!enabled) {
        this.poses = []
        this.currentKeypoints = null
        this.eyeOpenness = 1.0
        this.headYaw = 0
        this.bodyFacing = 'unknown'
      }
    },

    // 清除姿态数据
    clearPoses() {
      this.poses = []
      this.currentKeypoints = null
      this.eyeOpenness = 1.0
      this.headYaw = 0
      this.bodyFacing = 'unknown'
      this.poseRuleResults = []
      this.matchedRules = []
    },

    // ============ 姿态规则引擎 ============

    // 从 localStorage 加载规则配置
    loadPoseRules() {
      this.poseRules = loadPoseRules()
      console.log(`[VisionStore] 已加载 ${this.poseRules.length} 条姿态规则`)
      return this.poseRules
    },

    // 保存规则配置到 localStorage
    savePoseRules() {
      savePoseRules(this.poseRules)
    },

    // 新增规则
    addPoseRule(name) {
      const newRule = createNewPoseRule(name)
      this.poseRules.push(newRule)
      this.savePoseRules()
      return newRule
    },

    // 删除规则
    removePoseRule(ruleId) {
      this.poseRules = this.poseRules.filter(r => r.id !== ruleId)
      this.savePoseRules()
    },

    // 更新规则
    updatePoseRule(ruleId, updates) {
      const rule = this.poseRules.find(r => r.id === ruleId)
      if (rule) {
        Object.assign(rule, updates)
        this.savePoseRules()
      }
    },

    // 导出规则
    exportPoseRules() {
      return exportPoseRules(this.poseRules)
    },

    // 导入规则
    importPoseRules(jsonStr) {
      this.poseRules = importPoseRules(jsonStr)
      this.savePoseRules()
      return this.poseRules
    },

    // 重置为预设模板
    resetToPresets() {
      this.poseRules = getPresetRules()
      this.savePoseRules()
      return this.poseRules
    },

    // 评估所有规则（基于当前关键点数据）
    evaluateCurrentPose() {
      if (!this.currentKeypoints || this.currentKeypoints.length < 17) {
        this.poseRuleResults = []
        this.matchedRules = []
        return []
      }

      const adaptiveStore = useAdaptiveParamsStore()
      const adaptiveThresholds = adaptiveStore.params.poseRuleThresholds
      this.poseRuleResults = evaluatePoseAllRules(this.poseRules, this.currentKeypoints, adaptiveThresholds)

      // 旁路：采集规则值用于自适应阈值学习
      try {
        const calibrator = getParamCalibrator()
        for (const result of this.poseRuleResults) {
          if (result.disabled || !result.details) { continue }
          for (const detail of result.details) {
            if (detail.value != null && detail.value !== 0) {
              calibrator.learnRuleThreshold(result.id, detail.value)
            }
          }
        }
      } catch (_) { /* 学习失败不影响评估 */ }

      this.matchedRules = this.poseRuleResults.filter(r => r.matched)

      if (this.matchedRules.length > 0) {
        const names = this.matchedRules.map(r => r.name).join(', ')
        console.log(`[VisionStore] 匹配规则: ${names}`)
      }

      return this.poseRuleResults
    },

    // TensorFlow.js 在离线环境中不可用，返回 null 使用降级检测
    async loadModel() {
      if (window.tf) { return window.tf }
      console.warn('[VisionStore] TensorFlow.js 不可用（离线模式），使用降级检测')
      return null
    },

    // ============ 在线增量学习（L4） ============

    getOnlineLearningClient() {
      return getOnlineLearningClient()
    },

    async enableOnlineLearning(serverUrl) {
      const client = getOnlineLearningClient()
      if (serverUrl) { client.setServerUrl(serverUrl) }
      const result = await client.ensureServerAvailable()
      if (result.available) {
        await client.startLearning()
        client.setEnabled(true)
        console.log('[VisionStore] 在线学习已启用, 模型已加载:', result.modelLoaded)
      } else {
        console.warn('[VisionStore] 在线学习服务不可用:', client.lastError)
      }
      return result.available
    },

    async disableOnlineLearning() {
      const client = getOnlineLearningClient()
      await client.stopLearning()
      client.setEnabled(false)
      console.log('[VisionStore] 在线学习已禁用')
    },

    getOnlineLearningStats() {
      return getOnlineLearningClient().getStats()
    },

    async triggerOnlineTrainStep() {
      return await getOnlineLearningClient().triggerTrainStep()
    },

    async exportOnlineModel(outputPath) {
      return await getOnlineLearningClient().exportModel(outputPath)
    },

    async setOnlineLearningConfig(config) {
      return await getOnlineLearningClient().setConfig(config)
    },

    async resetOnlineLearningBuffer() {
      return await getOnlineLearningClient().resetBuffer()
    },
  }
})
