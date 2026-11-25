/**
 * 事件识别器
 *
 * 将视频帧的检测结果转换为SOP事件
 * 支持目标检测、姿态估计、手势识别、语音识别等
 */

import { getYoloDetector } from '@/stores/visionStore'
import { PoseEstimator } from './poseEstimator'
import { evaluateAllRules, getPresetRules, calculateAngle, COCO_KEYPOINTS } from './pose-rules'

// MediaPipe Pose 33 关键点 → COCO 17 关键点索引映射
const MP_POSE_TO_COCO = [
  0,  // 0  nose          → MP 0
  2,  // 1  left_eye      → MP 2
  5,  // 2  right_eye     → MP 5
  7,  // 3  left_ear      → MP 7
  8,  // 4  right_ear     → MP 8
  11, // 5  left_shoulder → MP 11
  12, // 6  right_shoulder → MP 12
  13, // 7  left_elbow    → MP 13
  14, // 8  right_elbow   → MP 14
  15, // 9  left_wrist    → MP 15
  16, // 10 right_wrist   → MP 16
  23, // 11 left_hip      → MP 23
  24, // 12 right_hip     → MP 24
  25, // 13 left_knee     → MP 25
  26, // 14 right_knee    → MP 26
  27, // 15 left_ankle    → MP 27
  28, // 16 right_ankle   → MP 28
]

export class EventRecognizer {
  constructor(options = {}) {
    this.videoElement = options.videoElement || null
    this.yoloDetector = null
    this.poseEstimator = null
    this.isInitialized = false
    this.detectionCache = new Map() // 缓存最近的检测结果
    this.cacheTimeout = 100 // 缓存100ms
  }

  /**
   * 初始化识别器
   */
  async initialize() {
    if (this.isInitialized) {return}

    try {
      console.log('[EventRecognizer] 初始化YOLO检测器...')
      this.yoloDetector = await getYoloDetector()
      this.isInitialized = true
      console.log('[EventRecognizer] 初始化完成')
    } catch (error) {
      console.error('[EventRecognizer] 初始化失败:', error)
      throw error
    }
  }

  /**
   * 识别事件
   * @param {Object} frame - 视频帧 { canvas, video, timestamp }
   * @param {Object} eventDefinition - SOP事件定义
   * @returns {Object|null} 识别结果
   */
  async recognizeEvent(frame, eventDefinition) {
    if (!this.isInitialized) {
      await this.initialize()
    }

    const { type, parameters = {} } = eventDefinition

    // 检查缓存
    const cacheKey = `${eventDefinition.id}_${frame.timestamp}`
    if (this.detectionCache.has(cacheKey)) {
      const cached = this.detectionCache.get(cacheKey)
      if (Date.now() - cached.timestamp < this.cacheTimeout) {
        return cached.result
      }
    }

    let result = null

    switch (type) {
      case 'object_detection':
        result = await this.recognizeObjectDetection(frame, parameters)
        break

      case 'pose_estimation':
      case 'pose_detection':
        result = await this.recognizePoseEstimation(frame, parameters)
        break

      case 'gesture_recognition':
        result = await this.recognizeGesture(frame, parameters)
        break

      case 'voice_recognition':
        result = await this.recognizeVoice(parameters)
        break

      default:
        console.warn('[EventRecognizer] 未知事件类型:', type)
        result = null
    }

    // 缓存结果
    this.detectionCache.set(cacheKey, {
      result,
      timestamp: Date.now()
    })

    // 清理过期缓存
    this.cleanCache()

    return result
  }

  /**
   * 目标检测识别
   */
  async recognizeObjectDetection(frame, parameters) {
    if (!this.yoloDetector) {
      console.error('[EventRecognizer] YOLO检测器未初始化')
      return null
    }

    try {
      const { objects = [], minConfidence = 0.5 } = parameters

      // 运行YOLO检测
      const detections = await this.yoloDetector(frame.canvas, {
        threshold: minConfidence
      })

      // 匹配所需的目标
      const matchedObjects = []
      for (const requiredObj of objects) {
        const detected = detections.find(d => {
          // 支持精确匹配和模糊匹配
          if (d.label === requiredObj) {return true}
          if (d.label.toLowerCase().includes(requiredObj.toLowerCase())) {return true}
          if (requiredObj.toLowerCase().includes(d.label.toLowerCase())) {return true}
          return false
        })

        if (detected) {
          matchedObjects.push({
            label: detected.label,
            confidence: detected.score,
            bbox: detected.bbox
          })
        }
      }

      const detected = matchedObjects.length > 0

      return {
        detected,
        objects: matchedObjects,
        confidence: matchedObjects.length > 0
          ? Math.max(...matchedObjects.map(o => o.confidence))
          : 0,
        allDetections: detections.slice(0, 10) // 返回前10个检测结果
      }
    } catch (error) {
      console.error('[EventRecognizer] 目标检测失败:', error)
      return null
    }
  }

  /**
   * 姿态估计识别
   *
   * 支持三种参数形式（按优先级）：
   *  1. parameters.rules         - 显式姿态规则配置（pose-rules 的规则 JSON 数组）
   *  2. parameters.poseName      - 预设姿态名称（如 '举手检测'），匹配 getPresetRules()
   *  3. parameters.requiredAngles- 旧格式：{ 角度名: [p1, p2, p3] | { points, operator, threshold } }
   *  均未提供时使用全部预设规则（任意预设姿态命中即视为 detected）
   */
  async recognizePoseEstimation(frame, parameters = {}) {
    // 获取视频元素：优先帧上的 video，其次构造时传入的 videoElement
    const videoElement = frame?.video || this.videoElement

    if (!videoElement) {
      console.warn('[EventRecognizer] 姿态估计需要 video 元素')
      return {
        detected: false,
        confidence: 0,
        poseName: parameters.poseName || null,
        reason: '缺少 video 元素'
      }
    }

    try {
      // 懒初始化 PoseEstimator
      if (!this.poseEstimator) {
        this.poseEstimator = new PoseEstimator()
      }
      await this.poseEstimator.initialize()

      // 运行 MediaPipe Pose
      const results = await this.poseEstimator.processFrame(videoElement)
      if (!results?.poseLandmarks || results.poseLandmarks.length === 0) {
        return {
          detected: false,
          confidence: 0,
          poseName: parameters.poseName || null,
          reason: '未检测到人体姿态'
        }
      }

      // MediaPipe 33 关键点 → COCO 17 关键点
      const keypoints = this._toCocoKeypoints(results.poseLandmarks)

      // 解析姿态规则配置
      const ruleConfigs = this._resolvePoseRules(parameters)

      // 评估所有规则
      const ruleResults = evaluateAllRules(ruleConfigs, keypoints)
      const matchedRules = ruleResults.filter(r => r.matched)

      const detected = matchedRules.length > 0
      const confidence = detected
        ? Math.max(...matchedRules.map(r => r.score)) / 100
        : 0

      return {
        detected,
        confidence,
        poseName: parameters.poseName || null,
        landmarks: keypoints,
        angles: this._extractAngles(keypoints),
        ruleResults,
        matchedRuleNames: matchedRules.map(r => r.name),
        reason: detected
          ? `姿态匹配: ${matchedRules.map(r => r.name).join(', ')}`
          : '姿态未匹配'
      }
    } catch (error) {
      console.error('[EventRecognizer] 姿态估计失败:', error)
      return {
        detected: false,
        confidence: 0,
        poseName: parameters.poseName || null,
        reason: `姿态估计失败: ${error.message || error}`
      }
    }
  }

  /**
   * MediaPipe Pose 33 关键点 → COCO 17 关键点
   */
  _toCocoKeypoints(poseLandmarks) {
    return MP_POSE_TO_COCO.map((mpIdx, cocoIdx) => {
      const mp = poseLandmarks[mpIdx]
      const base = COCO_KEYPOINTS[cocoIdx] || { name: `kp_${cocoIdx}`, label: `关键点${cocoIdx}` }
      const visibility = mp?.visibility ?? 0
      return {
        x: mp?.x ?? 0,
        y: mp?.y ?? 0,
        z: mp?.z ?? 0,
        visibility,
        confidence: visibility,
        name: base.name,
      }
    })
  }

  /**
   * 解析姿态规则配置
   */
  _resolvePoseRules(parameters) {
    const { rules, poseName, requiredAngles } = parameters

    // 1. 显式传入规则配置
    if (Array.isArray(rules) && rules.length > 0) {
      return rules
    }

    // 2. 按姿态名称匹配预设规则
    if (poseName) {
      const matched = getPresetRules().filter(p => p.name === poseName || p.id === poseName)
      if (matched.length > 0) {return matched}
      // poseName 仅为事件信号标识（如 'detected'）时，退化为全部预设
    }

    // 3. 旧格式 requiredAngles：{ 角度名: [p1,p2,p3] | { points, operator, threshold } }
    if (requiredAngles && typeof requiredAngles === 'object') {
      const entries = Object.entries(requiredAngles)
      if (entries.length > 0) {
        const subRules = entries.map(([name, cfg]) => {
          if (Array.isArray(cfg)) {
            // 仅提供三点索引：要求这些关键点可见
            return {
              type: 'visibility',
              points: cfg.slice(0, 3),
              operator: '>=',
              threshold: 0.3,
              label: name
            }
          }
          const points = (cfg?.points || cfg?.indices || []).slice(0, 3)
          if (points.length >= 3 && cfg.operator && cfg.threshold !== undefined) {
            return {
              type: 'angle',
              points,
              operator: cfg.operator,
              threshold: cfg.threshold,
              label: name
            }
          }
          return {
            type: 'visibility',
            points,
            operator: '>=',
            threshold: 0.3,
            label: name
          }
        })

        return [{
          id: 'event-required-angles',
          name: '指定关节角度',
          enabled: true,
          rules: subRules,
          logic: 'all'
        }]
      }
    }

    // 4. 默认：全部预设规则
    return getPresetRules()
  }

  /**
   * 提取常用关节角度
   */
  _extractAngles(keypoints) {
    const angleDefs = {
      leftElbow: [7, 5, 9],
      rightElbow: [8, 6, 10],
      leftShoulder: [7, 5, 11],
      rightShoulder: [8, 6, 12],
      leftKnee: [11, 13, 15],
      rightKnee: [12, 14, 16],
      leftHip: [5, 11, 13],
      rightHip: [6, 12, 14],
    }

    const angles = {}
    for (const [name, [a, b, c]] of Object.entries(angleDefs)) {
      const pa = keypoints[a]
      const pb = keypoints[b]
      const pc = keypoints[c]
      if (pa && pb && pc && pa.confidence > 0.3 && pb.confidence > 0.3 && pc.confidence > 0.3) {
        angles[name] = Number(calculateAngle(pa, pb, pc).toFixed(1))
      }
    }
    return angles
  }

  /**
   * 手势识别（基于 MediaPipe Pose 关键点的粗粒度手势判定）
   *
   * 支持手势：raise_left_hand / raise_right_hand / two_hands_up / hand_cross / hand_down
   * parameters.gesture 指定期望手势；未指定时任意手势命中即 detected
   */
  async recognizeGesture(frame, parameters = {}) {
    const videoElement = frame?.video || this.videoElement
    if (!videoElement) {
      return {
        detected: false,
        confidence: 0,
        gesture: parameters.gesture || null,
        reason: '缺少 video 元素'
      }
    }

    try {
      if (!this.poseEstimator) {
        this.poseEstimator = new PoseEstimator()
      }
      await this.poseEstimator.initialize()

      const results = await this.poseEstimator.processFrame(videoElement)
      if (!results?.poseLandmarks || results.poseLandmarks.length === 0) {
        return {
          detected: false,
          confidence: 0,
          gesture: parameters.gesture || null,
          reason: '未检测到人体姿态'
        }
      }

      const lm = results.poseLandmarks
      // MediaPipe Pose 关键点索引：11=左肩 12=右肩 15=左腕 16=右腕
      const ls = lm[11], rs = lm[12], lw = lm[15], rw = lm[16]
      const vis = (p) => (p?.visibility ?? 0)
      const gestures = []

      // 举手：手腕在肩膀上方（y 更小）且可见
      if (vis(lw) > 0.3 && vis(ls) > 0.3 && lw.y < ls.y - 0.05) {gestures.push('raise_left_hand')}
      if (vis(rw) > 0.3 && vis(rs) > 0.3 && rw.y < rs.y - 0.05) {gestures.push('raise_right_hand')}
      if (gestures.includes('raise_left_hand') && gestures.includes('raise_right_hand')) {gestures.push('two_hands_up')}
      // 双手交叉：左手腕 x > 右手腕 x（归一化坐标，正常左<右，交叉则反转）
      if (vis(lw) > 0.3 && vis(rw) > 0.3 && lw.x > rw.x) {gestures.push('hand_cross')}
      // 手放下：两手腕均低于肩膀
      if (vis(lw) > 0.3 && vis(rw) > 0.3 && vis(ls) > 0.3 && vis(rs) > 0.3 && lw.y > ls.y && rw.y > rs.y) {gestures.push('hand_down')}

      const expected = parameters.gesture
      let detected, matched, reason
      if (expected) {
        detected = gestures.includes(expected)
        matched = detected ? [expected] : []
        reason = detected
          ? `手势匹配: ${expected}`
          : `未匹配手势 ${expected}，当前: ${gestures.join(',') || '无'}`
      } else {
        detected = gestures.length > 0
        matched = gestures
        reason = detected ? `检测到手势: ${gestures.join(',')}` : '未检测到手势'
      }

      // 真实置信度：取参与判定关键点的可见性均值 × 动作幅度系数，
      // 替代固定 0.8（关键点模糊/幅度小则置信度低）。
      const used = [ls, rs, lw, rw].filter(Boolean)
      const visibility = used.length > 0
        ? used.reduce((sum, p) => sum + vis(p), 0) / used.length
        : 0
      const amplitude = Math.max(
        ls && lw ? Math.abs(ls.y - lw.y) : 0,
        rs && rw ? Math.abs(rs.y - rw.y) : 0,
        lw && rw ? Math.abs(lw.x - rw.x) : 0
      )
      const strength = Math.min(1, amplitude / 0.3) // 幅度 0.3 归一化坐标视为满置信
      const confidence = detected
        ? Math.round(Math.min(0.98, Math.max(0.3, visibility * (0.6 + 0.4 * strength))) * 100) / 100
        : 0
      return {
        detected,
        confidence,
        gesture: expected || null,
        gestures: matched,
        reason
      }
    } catch (error) {
      console.error('[EventRecognizer] 手势识别失败:', error)
      return {
        detected: false,
        confidence: 0,
        gesture: parameters.gesture || null,
        reason: `手势识别失败: ${error.message || error}`
      }
    }
  }

  /**
   * 语音识别（Web Speech API，单次识别 + 关键词匹配）
   *
   * parameters.keyword / parameters.keywords 指定期望关键词；
   * parameters.timeout 识别超时（默认 5000ms）；parameters.lang 默认 zh-CN
   * 环境不支持 Web Speech API 时降级返回
   */
  async recognizeVoice(parameters = {}) {
    const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition
    if (!SpeechRecognition) {
      return {
        detected: false,
        confidence: 0,
        reason: '当前环境不支持语音识别（需 Web Speech API）'
      }
    }

    const keywords = []
    if (typeof parameters.keyword === 'string' && parameters.keyword) {keywords.push(parameters.keyword)}
    if (Array.isArray(parameters.keywords)) {keywords.push(...parameters.keywords.filter(k => typeof k === 'string' && k))}
    const timeout = typeof parameters.timeout === 'number' ? parameters.timeout : 5000
    const lang = parameters.lang || 'zh-CN'

    return new Promise((resolve) => {
      const recognition = new SpeechRecognition()
      recognition.lang = lang
      recognition.continuous = false
      recognition.interimResults = false

      let settled = false
      const finish = (result) => {
        if (settled) {return}
        settled = true
        try { recognition.stop() } catch (e) { /* ignore */ }
        resolve(result)
      }

      const timer = setTimeout(() => {
        finish({ detected: false, confidence: 0, reason: '语音识别超时' })
      }, timeout)

      recognition.onresult = (event) => {
        const transcript = Array.from(event.results)
          .map(r => r[0]?.transcript || '')
          .join('')
        const lower = transcript.toLowerCase()
        let matched = null
        for (const kw of keywords) {
          if (lower.includes(String(kw).toLowerCase())) { matched = kw; break }
        }
        // Web Speech 在部分浏览器给出逐结果 confidence（0~1），优先采用；
        // 否则用关键词长度占比作为可解释的估计，不再写死固定值。
        const speechConfidence = Array.from(event.results)
          .map(r => Number(r[0]?.confidence))
          .filter(n => Number.isFinite(n) && n > 0)
        const baseConfidence = speechConfidence.length > 0
          ? speechConfidence.reduce((a, b) => a + b, 0) / speechConfidence.length
          : 0.7
        clearTimeout(timer)
        if (keywords.length === 0) {
          finish({
            detected: transcript.trim().length > 0,
            confidence: baseConfidence,
            transcript,
            reason: transcript ? `识别到: ${transcript}` : '未识别到语音'
          })
        } else if (matched) {
          // 关键词越长、占比越高，匹配越可信
          const coverage = Math.min(1, String(matched).length / Math.max(1, transcript.trim().length))
          finish({
            detected: true,
            confidence: Math.round(Math.min(1, baseConfidence * (0.7 + 0.3 * coverage)) * 100) / 100,
            transcript,
            keyword: matched,
            reason: `命中关键词: ${matched}`
          })
        } else {
          finish({
            detected: false,
            confidence: 0,
            transcript,
            reason: `未命中关键词，识别到: ${transcript || '无'}`
          })
        }
      }

      recognition.onerror = (event) => {
        clearTimeout(timer)
        finish({ detected: false, confidence: 0, reason: `语音识别错误: ${event.error || 'unknown'}` })
      }

      recognition.onend = () => {
        clearTimeout(timer)
        finish({ detected: false, confidence: 0, reason: '语音识别结束，未检测到结果' })
      }

      try {
        recognition.start()
      } catch (e) {
        clearTimeout(timer)
        resolve({ detected: false, confidence: 0, reason: `启动语音识别失败: ${e.message || e}` })
      }
    })
  }

  /**
   * 清理过期缓存
   */
  cleanCache() {
    const now = Date.now()
    for (const [key, value] of this.detectionCache.entries()) {
      if (now - value.timestamp > this.cacheTimeout) {
        this.detectionCache.delete(key)
      }
    }
  }

  /**
   * 销毁识别器
   */
  destroy() {
    this.detectionCache.clear()
    this.yoloDetector = null
    if (this.poseEstimator) {
      this.poseEstimator.destroy()
      this.poseEstimator = null
    }
    this.isInitialized = false
  }
}

export default EventRecognizer
