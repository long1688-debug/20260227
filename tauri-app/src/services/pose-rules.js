/**
 * 可配置姿态规则引擎
 *
 * 核心理念：新增一个操作场景（如"抬头"、"举手"、"转身"），
 * 只需在前端界面配置一条 JSON 规则，不需要碰 Rust 代码或重训模型。
 *
 * 规则 JSON 格式示例：
 * {
 *   id: "rule-001",
 *   name: "抬头检测",
 *   description: "检测头部是否后仰超过阈值",
 *   enabled: true,
 *   rules: [
 *     {
 *       type: "angle",              // angle | distance | visibility
 *       points: [0, 1, 2],          // 关键点索引 (COCO 17点)
 *       // angle: 三点夹角 (points[1]为顶点)
 *       // distance: 两点归一化距离 (points[0]-points[1])
 *       // visibility: 关键点置信度 (points[0])
 *       operator: ">",              // > | < | >= | <= | ==
 *       threshold: 150,             // 阈值
 *       normalizeBy: "shoulder",    // 归一化参考: shoulder | torso | none (仅 distance)
 *       label: "抬头"               // 判定结果标签
 *     }
 *   ],
 *   logic: "all"                    // all (AND) | any (OR) - 多条 rule 的逻辑关系
 * }
 */

// ============ COCO 17 关键点定义 ============

export const COCO_KEYPOINTS = [
  { index: 0, name: 'nose', label: '鼻子', color: '#FF6B6B' },
  { index: 1, name: 'left_eye', label: '左眼', color: '#4ECDC4' },
  { index: 2, name: 'right_eye', label: '右眼', color: '#4ECDC4' },
  { index: 3, name: 'left_ear', label: '左耳', color: '#45B7D1' },
  { index: 4, name: 'right_ear', label: '右耳', color: '#45B7D1' },
  { index: 5, name: 'left_shoulder', label: '左肩', color: '#FFA07A' },
  { index: 6, name: 'right_shoulder', label: '右肩', color: '#FFA07A' },
  { index: 7, name: 'left_elbow', label: '左肘', color: '#98D8C8' },
  { index: 8, name: 'right_elbow', label: '右肘', color: '#98D8C8' },
  { index: 9, name: 'left_wrist', label: '左腕', color: '#F7DC6F' },
  { index: 10, name: 'right_wrist', label: '右腕', color: '#F7DC6F' },
  { index: 11, name: 'left_hip', label: '左髋', color: '#BB8FCE' },
  { index: 12, name: 'right_hip', label: '右髋', color: '#BB8FCE' },
  { index: 13, name: 'left_knee', label: '左膝', color: '#85C1E9' },
  { index: 14, name: 'right_knee', label: '右膝', color: '#85C1E9' },
  { index: 15, name: 'left_ankle', label: '左踝', color: '#82E0AA' },
  { index: 16, name: 'right_ankle', label: '右踝', color: '#82E0AA' },
]

// COCO 骨架连接关系 (索引对)
export const COCO_SKELETON = [
  [0, 1], [0, 2], [1, 3], [2, 4],
  [5, 6], [5, 7], [7, 9], [6, 8], [8, 10],
  [5, 11], [6, 12], [11, 12],
  [11, 13], [13, 15], [12, 14], [14, 16],
]

// 规则类型枚举
export const RULE_TYPES = {
  ANGLE: 'angle',
  DISTANCE: 'distance',
  VISIBILITY: 'visibility',
}

// 比较操作符
export const OPERATORS = {
  '>': '大于',
  '<': '小于',
  '>=': '大于等于',
  '<=': '小于等于',
  '==': '等于',
}

// ============ 规则评估引擎 ============

/**
 * 计算三点夹角（度）
 * @param {Object} a - 点 A {x, y}
 * @param {Object} b - 点 B（顶点）{x, y}
 * @param {Object} c - 点 C {x, y}
 * @returns {number} 角度 [0, 180]
 */
export function calculateAngle(a, b, c) {
  const v1x = a.x - b.x
  const v1y = a.y - b.y
  const v2x = c.x - b.x
  const v2y = c.y - b.y

  const dot = v1x * v2x + v1y * v2y
  const mag1 = Math.sqrt(v1x * v1x + v1y * v1y)
  const mag2 = Math.sqrt(v2x * v2x + v2y * v2y)

  if (mag1 < 1e-6 || mag2 < 1e-6) { return 0 }

  const cos = Math.max(-1, Math.min(1, dot / (mag1 * mag2)))
  return (Math.acos(cos) * 180) / Math.PI
}

/**
 * 计算两点间欧几里得距离
 * @param {Object} a - 点 A {x, y}
 * @param {Object} b - 点 B {x, y}
 * @returns {number} 距离（像素）
 */
export function calculateDistance(a, b) {
  return Math.sqrt((a.x - b.x) ** 2 + (a.y - b.y) ** 2)
}

/**
 * 获取归一化参考距离
 * @param {Array} keypoints - 17 个关键点
 * @param {string} ref - 归一化参考类型
 * @returns {number} 归一化分母
 */
function getNormalizeFactor(keypoints, ref) {
  switch (ref) {
    case 'shoulder': {
      const ls = keypoints[5]
      const rs = keypoints[6]
      if (ls?.confidence > 0.3 && rs?.confidence > 0.3) {
        return Math.max(calculateDistance(ls, rs), 1)
      }
      return 1
    }
    case 'torso': {
      const ls = keypoints[5]
      const lh = keypoints[11]
      if (ls?.confidence > 0.3 && lh?.confidence > 0.3) {
        return Math.max(calculateDistance(ls, lh), 1)
      }
      const rs = keypoints[6]
      const rh = keypoints[12]
      if (rs?.confidence > 0.3 && rh?.confidence > 0.3) {
        return Math.max(calculateDistance(rs, rh), 1)
      }
      return 1
    }
    default:
      return 1
  }
}

/**
 * 比较操作
 * @param {number} value - 实际值
 * @param {string} operator - 比较操作符
 * @param {number} threshold - 阈值
 * @returns {boolean}
 */
function compare(value, operator, threshold) {
  switch (operator) {
    case '>': return value > threshold
    case '<': return value < threshold
    case '>=': return value >= threshold
    case '<=': return value <= threshold
    case '==': return Math.abs(value - threshold) < 0.01
    default: return false
  }
}

/**
 * 评估单条子规则
 * @param {Object} rule - 子规则定义
 * @param {Array} keypoints - 17 个关键点 [{x, y, confidence, name}]
 * @returns {Object} { matched: boolean, value: number, label: string, reason: string }
 */
export function evaluateSingleRule(rule, keypoints, adaptiveThreshold = null) {
  const result = {
    matched: false,
    value: 0,
    label: rule.label || '',
    reason: '',
  }

  if (!keypoints || keypoints.length < 17) {
    result.reason = '关键点数据不足'
    return result
  }

  const effectiveThreshold = adaptiveThreshold ?? rule.threshold

  // 检查所需关键点的置信度
  const minConfidence = 0.3
  const requiredPoints = rule.points || []
  for (const idx of requiredPoints) {
    if (idx >= keypoints.length || keypoints[idx].confidence < minConfidence) {
      result.reason = `关键点 ${COCO_KEYPOINTS[idx]?.label || idx} 置信度过低`
      return result
    }
  }

  switch (rule.type) {
    case RULE_TYPES.ANGLE: {
      if (requiredPoints.length < 3) {
        result.reason = '角度判定需要 3 个关键点'
        return result
      }
      const [a, b, c] = requiredPoints.map(i => keypoints[i])
      const angle = calculateAngle(a, b, c)
      result.value = angle
      result.matched = compare(angle, rule.operator, effectiveThreshold)
      result.reason = `角度 ${angle.toFixed(1)}deg ${rule.operator} ${effectiveThreshold.toFixed(1)}deg`
      break
    }

    case RULE_TYPES.DISTANCE: {
      if (requiredPoints.length < 2) {
        result.reason = '距离判定需要 2 个关键点'
        return result
      }
      const [a, b] = requiredPoints.map(i => keypoints[i])
      let dist = calculateDistance(a, b)
      if (rule.normalizeBy && rule.normalizeBy !== 'none') {
        const factor = getNormalizeFactor(keypoints, rule.normalizeBy)
        dist = dist / factor
      }
      result.value = dist
      result.matched = compare(dist, rule.operator, effectiveThreshold)
      result.reason = `距离 ${dist.toFixed(2)} ${rule.operator} ${effectiveThreshold.toFixed(2)}`
      break
    }

    case RULE_TYPES.VISIBILITY: {
      if (requiredPoints.length < 1) {
        result.reason = '可见度判定需要至少 1 个关键点'
        return result
      }
      const kp = keypoints[requiredPoints[0]]
      const conf = kp.confidence
      result.value = conf
      result.matched = compare(conf, rule.operator, effectiveThreshold)
      result.reason = `置信度 ${conf.toFixed(2)} ${rule.operator} ${effectiveThreshold.toFixed(2)}`
      break
    }

    default:
      result.reason = `未知规则类型: ${rule.type}`
  }

  return result
}

/**
 * 评估一条完整规则（可能包含多个子规则）
 * @param {Object} ruleConfig - 规则配置
 * @param {Array} keypoints - 17 个关键点
 * @returns {Object} { id, name, matched, details: [], score }
 */
export function evaluateRule(ruleConfig, keypoints, adaptiveThresholds = null) {
  if (!ruleConfig.enabled) {
    return { id: ruleConfig.id, name: ruleConfig.name, matched: false, details: [], score: 0, disabled: true }
  }

  const subRules = ruleConfig.rules || []
  const adaptiveThreshold = adaptiveThresholds?.[ruleConfig.id]?.threshold ?? null
  const details = subRules.map(r => evaluateSingleRule(r, keypoints, adaptiveThreshold))

  const logic = ruleConfig.logic || 'all'
  let matched
  if (logic === 'any') {
    matched = details.some(d => d.matched)
  } else {
    matched = details.every(d => d.matched)
  }

  // 计算得分：匹配的子规则比例
  const matchedCount = details.filter(d => d.matched).length
  const score = subRules.length > 0 ? (matchedCount / subRules.length) * 100 : 0

  return {
    id: ruleConfig.id,
    name: ruleConfig.name,
    matched,
    details,
    score,
  }
}

/**
 * 批量评估所有规则
 * @param {Array} ruleConfigs - 规则配置列表
 * @param {Array} keypoints - 17 个关键点
 * @returns {Array} 评估结果列表
 */
export function evaluateAllRules(ruleConfigs, keypoints, adaptiveThresholds = null) {
  return ruleConfigs.map(config => evaluateRule(config, keypoints, adaptiveThresholds))
}

// ============ 规则持久化（localStorage） ============

const STORAGE_KEY = 'pose_rule_configs'

/**
 * 加载本地存储的规则配置
 * @returns {Array} 规则配置列表
 */
export function loadRules() {
  try {
    const data = localStorage.getItem(STORAGE_KEY)
    if (data) {
      return JSON.parse(data)
    }
  } catch (e) {
    console.error('[PoseRules] 加载规则配置失败:', e)
  }
  // 首次使用，加载预设模板
  const presets = getPresetRules()
  saveRules(presets)
  return presets
}

/**
 * 保存规则配置到 localStorage
 * @param {Array} rules - 规则配置列表
 */
export function saveRules(rules) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(rules))
    console.log(`[PoseRules] 已保存 ${rules.length} 条规则`)
  } catch (e) {
    console.error('[PoseRules] 保存规则配置失败:', e)
  }
}

/**
 * 导出规则配置为 JSON 文件
 * @param {Array} rules - 规则配置列表
 * @returns {string} JSON 字符串
 */
export function exportRules(rules) {
  return JSON.stringify(rules, null, 2)
}

/**
 * 从 JSON 字符串导入规则配置
 * @param {string} jsonStr - JSON 字符串
 * @returns {Array} 规则配置列表
 */
export function importRules(jsonStr) {
  try {
    const rules = JSON.parse(jsonStr)
    if (!Array.isArray(rules)) {
      throw new Error('规则配置必须是数组')
    }
    return rules
  } catch (e) {
    console.error('[PoseRules] 导入规则配置失败:', e)
    throw e
  }
}

/**
 * 创建新规则
 * @param {string} name - 规则名称
 * @returns {Object} 空规则模板
 */
export function createNewRule(name) {
  return {
    id: `rule-${Date.now()}`,
    name: name || '新规则',
    description: '',
    enabled: true,
    rules: [
      {
        type: RULE_TYPES.ANGLE,
        points: [0, 1, 2],
        operator: '>',
        threshold: 90,
        normalizeBy: 'none',
        label: '',
      },
    ],
    logic: 'all',
  }
}

// ============ 预设规则模板 ============

/**
 * 获取预设规则模板
 * 操作者可以直接使用或基于模板修改
 */
export function getPresetRules() {
  return [
    {
      id: 'preset-attention',
      name: '专注度检测',
      description: '通过头部姿态和眼睛关键点判断学生是否专注于屏幕',
      enabled: true,
      rules: [
        {
          type: RULE_TYPES.ANGLE,
          // 鼻子-左肩-右肩的夹角，正面时接近 90 度
          points: [0, 5, 6],
          operator: '>=',
          threshold: 60,
          label: '正面朝向',
        },
        {
          type: RULE_TYPES.VISIBILITY,
          // 左眼可见
          points: [1],
          operator: '>=',
          threshold: 0.5,
          label: '左眼可见',
        },
        {
          type: RULE_TYPES.VISIBILITY,
          // 右眼可见
          points: [2],
          operator: '>=',
          threshold: 0.5,
          label: '右眼可见',
        },
      ],
      logic: 'all',
    },
    {
      id: 'preset-raise-hand',
      name: '举手检测',
      description: '检测手腕是否高于肩膀（举手提问场景）',
      enabled: true,
      rules: [
        {
          type: RULE_TYPES.DISTANCE,
          // 左腕到左肩的垂直距离（y 值差，腕在肩上方时为正）
          points: [9, 5],
          operator: '<',
          threshold: 0,
          normalizeBy: 'shoulder',
          label: '左手举起',
        },
        {
          type: RULE_TYPES.DISTANCE,
          // 右腕到右肩的垂直距离
          points: [10, 6],
          operator: '<',
          threshold: 0,
          normalizeBy: 'shoulder',
          label: '右手举起',
        },
      ],
      logic: 'any',
    },
    {
      id: 'preset-turn-head',
      name: '转头检测',
      description: '检测头部是否转向侧面（偏航角超过阈值）',
      enabled: true,
      rules: [
        {
          type: RULE_TYPES.DISTANCE,
          // 鼻子到左眼的水平距离，归一化
          points: [0, 1],
          operator: '>',
          threshold: 0.3,
          normalizeBy: 'shoulder',
          label: '头部右转',
        },
        {
          type: RULE_TYPES.DISTANCE,
          // 鼻子到右眼的水平距离，归一化
          points: [0, 2],
          operator: '>',
          threshold: 0.3,
          normalizeBy: 'shoulder',
          label: '头部左转',
        },
      ],
      logic: 'any',
    },
    {
      id: 'preset-stand-up',
      name: '站立检测',
      description: '检测髋关节到脚踝的垂直距离是否足够大（站立 vs 坐着）',
      enabled: true,
      rules: [
        {
          type: RULE_TYPES.DISTANCE,
          // 左髋到左踝的距离，归一化到肩宽
          points: [11, 15],
          operator: '>',
          threshold: 2.5,
          normalizeBy: 'shoulder',
          label: '左腿伸直',
        },
        {
          type: RULE_TYPES.DISTANCE,
          // 右髋到右踝的距离
          points: [12, 16],
          operator: '>',
          threshold: 2.5,
          normalizeBy: 'shoulder',
          label: '右腿伸直',
        },
      ],
      logic: 'any',
    },
    {
      id: 'preset-look-down',
      name: '低头检测',
      description: '检测鼻子是否低于肩膀水平线（低头看书或趴着）',
      enabled: true,
      rules: [
        {
          type: RULE_TYPES.DISTANCE,
          // 鼻子 y 坐标大于（低于）肩膀中点 y 坐标
          points: [0, 5],
          operator: '>',
          threshold: 0,
          normalizeBy: 'none',
          label: '鼻子低于左肩',
        },
        {
          type: RULE_TYPES.VISIBILITY,
          points: [0],
          operator: '>=',
          threshold: 0.5,
          label: '鼻子可见',
        },
      ],
      logic: 'all',
    },
  ]
}
