/**
 * 偏差计算引擎
 *
 * 核心理念：实时计算学生当前姿态与专家标准动作的偏差
 * 支持毫秒级比对，生成精确的修正提示
 *
 * 偏差类型：
 * - 角度偏差：关节角度差异
 * - 距离偏差：关键点间相对距离差异
 * - 位置偏差：关键点绝对位置差异
 * - 时间偏差：动作执行速度差异
 */

import { COCO_KEYPOINTS, calculateAngle, calculateDistance } from './pose-rules'

/**
 * 偏差计算结果
 */
export class DeviationResult {
  constructor() {
    this.timestamp = Date.now()
    this.stepId = null
    this.stepName = null
    this.overallScore = 0
    this.deviationDetails = []
    this.correctionHints = []
    this.isWithinTolerance = true
    this.criticalDeviations = []
  }
}

/**
 * 单点偏差详情
 */
export class PointDeviation {
  constructor(keypointName, deviationType, expected, actual, tolerance) {
    this.keypointName = keypointName
    this.deviationType = deviationType
    this.expected = expected
    this.actual = actual
    this.tolerance = tolerance
    this.deviation = Math.abs(actual - expected)
    this.isWithinTolerance = this.deviation <= tolerance
    this.severity = this.calculateSeverity()
  }

  calculateSeverity() {
    if (!this.isWithinTolerance) {
      const ratio = this.deviation / this.tolerance
      if (ratio > 2) {return 'critical'}
      if (ratio > 1.5) {return 'high'}
      if (ratio > 1) {return 'medium'}
    }
    return 'low'
  }
}

/**
 * 修正提示
 */
export class CorrectionHint {
  constructor(keypointName, message, severity, action) {
    this.keypointName = keypointName
    this.message = message
    this.severity = severity
    this.action = action
    this.timestamp = Date.now()
  }
}

/**
 * 偏差计算引擎
 */
export class DeviationCalculator {
  /**
   * 计算当前姿态与标准姿态的偏差
   *
   * @param {Array} currentKeypoints - 当前学生关键点 (17个)
   * @param {Object} standardStep - 标准动作步骤
   * @returns {DeviationResult} 偏差计算结果
   */
  calculateDeviation(currentKeypoints, standardStep) {
    const result = new DeviationResult()
    result.stepId = standardStep.id
    result.stepName = standardStep.name

    if (!currentKeypoints || currentKeypoints.length < 17) {
      result.correctionHints.push(new CorrectionHint(
        'all',
        '关键点数据不足，无法进行偏差分析',
        'critical',
        'check_camera'
      ))
      return result
    }

    const standardKeypoints = standardStep.standardPose.keypoints
    const tolerance = standardStep.standardPose.tolerance
    const evaluation = standardStep.evaluation

    // 1. 计算关键点位置偏差
    this.calculatePositionDeviation(currentKeypoints, standardKeypoints, tolerance, result)

    // 2. 计算关节角度偏差
    this.calculateAngleDeviation(currentKeypoints, standardKeypoints, evaluation, tolerance, result)

    // 3. 计算关键点间距离偏差
    this.calculateDistanceDeviation(currentKeypoints, standardKeypoints, evaluation, tolerance, result)

    // 4. 计算总体得分
    result.overallScore = this.calculateOverallScore(result)

    // 5. 生成修正提示
    this.generateCorrectionHints(result, evaluation)

    // 6. 识别关键偏差
    result.criticalDeviations = result.deviationDetails.filter(d => d.severity === 'critical' || d.severity === 'high')

    // 7. 判断是否在容差范围内
    result.isWithinTolerance = result.criticalDeviations.length === 0

    return result
  }

  /**
   * 计算关键点位置偏差
   */
  calculatePositionDeviation(current, standard, tolerance, result) {
    const positionTolerance = tolerance.position || 20

    for (let i = 0; i < Math.min(current.length, standard.length); i++) {
      const currentKp = current[i]
      const standardKp = standard[i]

      if (currentKp.confidence < 0.3 || standardKp.confidence < 0.3) {
        continue
      }

      const kpName = COCO_KEYPOINTS[i]?.name || `keypoint-${i}`

      // X轴偏差
      const xDeviation = new PointDeviation(
        kpName,
        'position_x',
        standardKp.x,
        currentKp.x,
        positionTolerance
      )
      result.deviationDetails.push(xDeviation)

      // Y轴偏差
      const yDeviation = new PointDeviation(
        kpName,
        'position_y',
        standardKp.y,
        currentKp.y,
        positionTolerance
      )
      result.deviationDetails.push(yDeviation)
    }
  }

  /**
   * 计算关节角度偏差
   */
  calculateAngleDeviation(current, standard, evaluation, tolerance, result) {
    const angleTolerance = tolerance.angle || 10

    if (!evaluation || !evaluation.expectedAngles) {
      return
    }

    // 根据COCO关键点定义计算常见关节角度
    const angleDefinitions = {
      'right_elbow': [6, 8, 10],  // 右肩-右肘-右腕
      'left_elbow': [5, 7, 9],    // 左肩-左肘-左腕
      'right_knee': [12, 14, 16], // 右髋-右膝-右踝
      'left_knee': [11, 13, 15],  // 左髋-左膝-左踝
      'right_shoulder': [0, 6, 8], // 鼻子-右肩-右肘
      'left_shoulder': [0, 5, 7],  // 鼻子-左肩-左肘
    }

    for (const [jointName, expected] of Object.entries(evaluation.expectedAngles)) {
      const pointIndices = angleDefinitions[jointName]
      if (!pointIndices) {
        continue
      }

      const [p1, p2, p3] = pointIndices

      // 检查关键点置信度
      if (
        current[p1]?.confidence < 0.3 ||
        current[p2]?.confidence < 0.3 ||
        current[p3]?.confidence < 0.3
      ) {
        continue
      }

      // 计算当前角度
      const currentAngle = calculateAngle(current[p1], current[p2], current[p3])

      // 计算期望角度（取中间值）
      const expectedAngle = (expected.min + expected.max) / 2

      // 创建偏差
      const deviation = new PointDeviation(
        jointName,
        'angle',
        expectedAngle,
        currentAngle,
        angleTolerance
      )

      // 额外检查是否超出期望范围
      if (currentAngle < expected.min || currentAngle > expected.max) {
        deviation.severity = deviation.severity === 'low' ? 'medium' : deviation.severity
        deviation.isWithinTolerance = false
      }

      result.deviationDetails.push(deviation)
    }
  }

  /**
   * 计算关键点间距离偏差
   */
  calculateDistanceDeviation(current, standard, evaluation, tolerance, result) {
    const distanceTolerance = tolerance.distance || 0.15

    if (!evaluation || !evaluation.criticalPoints) {
      return
    }

    // 计算关键点名称到索引的映射
    const nameToIndex = {}
    COCO_KEYPOINTS.forEach((kp, idx) => {
      nameToIndex[kp.name] = idx
    })

    // 计算关键点对之间的距离
    const criticalPoints = evaluation.criticalPoints
    for (let i = 0; i < criticalPoints.length - 1; i++) {
      const point1Name = criticalPoints[i]
      const point2Name = criticalPoints[i + 1]

      const idx1 = nameToIndex[point1Name]
      const idx2 = nameToIndex[point2Name]

      if (idx1 === undefined || idx2 === undefined) {
        continue
      }

      if (
        current[idx1]?.confidence < 0.3 ||
        current[idx2]?.confidence < 0.3
      ) {
        continue
      }

      // 计算当前距离（归一化到肩宽）
      const currentDist = this.calculateNormalizedDistance(current, idx1, idx2)

      // 计算标准距离
      const standardDist = this.calculateNormalizedDistance(standard, idx1, idx2)

      const deviation = new PointDeviation(
        `${point1Name}-${point2Name}`,
        'distance',
        standardDist,
        currentDist,
        distanceTolerance
      )

      result.deviationDetails.push(deviation)
    }
  }

  /**
   * 计算归一化距离（相对于肩宽）
   */
  calculateNormalizedDistance(keypoints, idx1, idx2) {
    const shoulderWidth = calculateDistance(keypoints[5], keypoints[6])
    if (shoulderWidth < 1) {
      return 0
    }

    const distance = calculateDistance(keypoints[idx1], keypoints[idx2])
    return distance / shoulderWidth
  }

  /**
   * 计算总体得分
   */
  calculateOverallScore(result) {
    if (result.deviationDetails.length === 0) {
      return 100
    }

    let totalWeight = 0
    let weightedScore = 0

    for (const deviation of result.deviationDetails) {
      let score = 100

      if (!deviation.isWithinTolerance) {
        const ratio = deviation.deviation / deviation.tolerance
        score = Math.max(0, 100 - (ratio - 1) * 50)
      }

      // 根据严重程度加权
      const weight = {
        'critical': 3,
        'high': 2,
        'medium': 1.5,
        'low': 1
      }[deviation.severity] || 1

      totalWeight += weight
      weightedScore += score * weight
    }

    return totalWeight > 0 ? weightedScore / totalWeight : 100
  }

  /**
   * 生成修正提示
   */
  generateCorrectionHints(result, evaluation) {
    const criticalDeviations = result.deviationDetails.filter(d => !d.isWithinTolerance)

    // 按严重程度排序
    criticalDeviations.sort((a, b) => {
      const severityOrder = { 'critical': 4, 'high': 3, 'medium': 2, 'low': 1 }
      return severityOrder[b.severity] - severityOrder[a.severity]
    })

    // 生成前5个最重要的修正提示
    for (const deviation of criticalDeviations.slice(0, 5)) {
      const hint = this.createCorrectionHint(deviation, evaluation)
      if (hint) {
        result.correctionHints.push(hint)
      }
    }

    // 如果没有偏差，生成鼓励提示
    if (result.correctionHints.length === 0 && result.overallScore >= 85) {
      result.correctionHints.push(new CorrectionHint(
        'all',
        '动作标准，继续保持！',
        'low',
        'encourage'
      ))
    }
  }

  /**
   * 创建单个修正提示
   */
  createCorrectionHint(deviation, evaluation) {
    const kpName = deviation.keypointName
    const deviationType = deviation.deviationType
    const actual = deviation.actual
    const expected = deviation.expected

    let message = ''
    let action = ''

    if (deviationType === 'angle') {
      const diff = actual - expected
      if (diff > 0) {
        message = `${this.getKeyPointChineseName(kpName)}角度偏大${Math.abs(diff).toFixed(1)}°，请适当减小角度`
        action = 'decrease_angle'
      } else {
        message = `${this.getKeyPointChineseName(kpName)}角度偏小${Math.abs(diff).toFixed(1)}°，请适当增大角度`
        action = 'increase_angle'
      }
    } else if (deviationType === 'position_x') {
      const diff = actual - expected
      if (diff > 0) {
        message = `${this.getKeyPointChineseName(kpName)}偏右${Math.abs(diff).toFixed(0)}px，请向左移动`
        action = 'move_left'
      } else {
        message = `${this.getKeyPointChineseName(kpName)}偏左${Math.abs(diff).toFixed(0)}px，请向右移动`
        action = 'move_right'
      }
    } else if (deviationType === 'position_y') {
      const diff = actual - expected
      if (diff > 0) {
        message = `${this.getKeyPointChineseName(kpName)}偏下${Math.abs(diff).toFixed(0)}px，请向上移动`
        action = 'move_up'
      } else {
        message = `${this.getKeyPointChineseName(kpName)}偏上${Math.abs(diff).toFixed(0)}px，请向下移动`
        action = 'move_down'
      }
    } else if (deviationType === 'distance') {
      const diff = actual - expected
      if (diff > 0) {
        message = `${kpName}间距偏大，请适当靠近`
        action = 'decrease_distance'
      } else {
        message = `${kpName}间距偏小，请适当远离`
        action = 'increase_distance'
      }
    }

    if (!message) {
      return null
    }

    return new CorrectionHint(
      kpName,
      message,
      deviation.severity,
      action
    )
  }

  /**
   * 获取关键点中文名称
   */
  getKeyPointChineseName(keypointName) {
    const nameMap = {
      'nose': '鼻子',
      'left_eye': '左眼',
      'right_eye': '右眼',
      'left_ear': '左耳',
      'right_ear': '右耳',
      'left_shoulder': '左肩',
      'right_shoulder': '右肩',
      'left_elbow': '左肘',
      'right_elbow': '右肘',
      'left_wrist': '左手腕',
      'right_wrist': '右手腕',
      'left_hip': '左髋',
      'right_hip': '右髋',
      'left_knee': '左膝',
      'right_knee': '右膝',
      'left_ankle': '左脚踝',
      'right_ankle': '右脚踝'
    }
    return nameMap[keypointName] || keypointName
  }

  /**
   * 计算动作执行速度偏差
   */
  calculateTimingDeviation(currentStepDuration, standardStepDuration, tolerance = 0.2) {
    const expected = standardStepDuration
    const actual = currentStepDuration
    const deviation = Math.abs(actual - expected) / expected

    return {
      expected,
      actual,
      deviation,
      isWithinTolerance: deviation <= tolerance,
      severity: deviation > tolerance * 2 ? 'high' : (deviation > tolerance ? 'medium' : 'low'),
      message: deviation > tolerance
        ? `动作执行速度${actual > expected ? '过慢' : '过快'}，建议${actual > expected ? '加快' : '放慢'}节奏`
        : '动作节奏良好'
    }
  }
}

/**
 * 创建偏差计算器实例
 */
export function createDeviationCalculator() {
  return new DeviationCalculator()
}

export default DeviationCalculator
