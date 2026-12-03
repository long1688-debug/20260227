/**
 * Composite Event & Temporal Trajectory Extension
 * 复合事件与时序轨迹扩展
 *
 * 功能：
 * 1. 复合事件判断：支持"设备出现+操作姿势"的组合判断
 * 2. 时序轨迹记录：为每个步骤维护动作轨迹时间序列
 * 3. 握持姿势规则模板：为常见实训器材定义握持姿势规则集
 * 4. 仪器操作规则模板库：为每种仪器操作定义标准动作规则集
 */

// ============================================================
// 复合事件判断引擎
// ============================================================

export class CompositeEventEngine {
  constructor() {
    this.compositeEventDefs = new Map()
    this.activeCompositeEvents = new Map()
  }

  /**
   * 注册复合事件定义
   * compositeEvent格式：
   * {
   *   id: 'use_test_tube',
   *   name: '使用试管',
   *   subEvents: [
   *     { type: 'object_detection', parameters: { objectClass: 'test_tube' }, minConfidence: 0.8 },
   *     { type: 'pose_detection', parameters: { poseName: 'holding' }, minConfidence: 0.7 }
   *   ],
   *   logic: 'AND', // AND | OR
   *   timeWindow: 2000, // 子事件需在2秒内同时出现
   *   minDuration: 500 // 持续500ms才算有效
   * }
   */
  registerCompositeEvent(def) {
    this.compositeEventDefs.set(def.id, def)
    this.activeCompositeEvents.set(def.id, {
      subEventStates: def.subEvents.map(() => ({ detected: false, timestamp: null })),
      startTime: null,
      confirmed: false
    })
  }

  /**
   * 处理检测到的事件，判断是否触发复合事件
   */
  processEvent(event) {
    const triggeredCompositeEvents = []

    this.compositeEventDefs.forEach((def, defId) => {
      const activeState = this.activeCompositeEvents.get(defId)
      const now = Date.now()

      def.subEvents.forEach((subEventDef, index) => {
        if (this._matchSubEvent(event, subEventDef)) {
          activeState.subEventStates[index].detected = true
          activeState.subEventStates[index].timestamp = now
        }
      })

      activeState.subEventStates.forEach((state, index) => {
        if (state.detected && state.timestamp && (now - state.timestamp > def.timeWindow)) {
          state.detected = false
          state.timestamp = null
        }
      })

      const allDetected = def.logic === 'AND'
        ? activeState.subEventStates.every(s => s.detected)
        : activeState.subEventStates.some(s => s.detected)

      if (allDetected) {
        if (!activeState.startTime) {
          activeState.startTime = now
        }

        if (now - activeState.startTime >= def.minDuration && !activeState.confirmed) {
          activeState.confirmed = true
          triggeredCompositeEvents.push({
            id: defId,
            name: def.name,
            type: 'composite',
            confidence: 0.85,
            parameters: { compositeId: defId },
            timestamp: now,
            subEvents: def.subEvents.map((se, i) => ({
              ...se,
              detected: activeState.subEventStates[i].detected
            }))
          })
        }
      } else {
        activeState.startTime = null
        activeState.confirmed = false
      }
    })

    return triggeredCompositeEvents
  }

  _matchSubEvent(event, subEventDef) {
    if (event.type !== subEventDef.type) {return false}

    if (subEventDef.type === 'object_detection') {
      return event.parameters?.objectClass === subEventDef.parameters?.objectClass &&
        (event.confidence || 0) >= (subEventDef.minConfidence || 0.8)
    }

    if (subEventDef.type === 'pose_detection') {
      return event.parameters?.poseName === subEventDef.parameters?.poseName &&
        (event.confidence || 0) >= (subEventDef.minConfidence || 0.7)
    }

    if (subEventDef.type === 'gesture') {
      return event.parameters?.gestureName === subEventDef.parameters?.gestureName &&
        (event.confidence || 0) >= (subEventDef.minConfidence || 0.7)
    }

    if (subEventDef.type === 'tool_usage') {
      return event.parameters?.toolName === subEventDef.parameters?.toolName &&
        (event.confidence || 0) >= (subEventDef.minConfidence || 0.8)
    }

    return false
  }

  reset() {
    this.activeCompositeEvents.forEach((state, id) => {
      state.subEventStates.forEach(s => { s.detected = false; s.timestamp = null })
      state.startTime = null
      state.confirmed = false
    })
  }
}

// ============================================================
// 时序轨迹记录器
// ============================================================

export class TemporalTrajectoryRecorder {
  constructor() {
    this.trajectories = new Map() // stepId -> TrajectoryData
    this.maxTrajectoryLength = 300 // 最多保存300帧（约30秒@10fps）
  }

  /**
   * 记录一帧的检测结果到轨迹
   */
  recordFrame(stepId, frameData) {
    if (!this.trajectories.has(stepId)) {
      this.trajectories.set(stepId, {
        stepId,
        frames: [],
        startTime: Date.now(),
        objectDetections: [],
        poseKeypoints: [],
        events: []
      })
    }

    const trajectory = this.trajectories.get(stepId)
    const timestamp = Date.now()

    const frame = {
      timestamp,
      relativeTime: timestamp - trajectory.startTime,
      objects: frameData.objects || [],
      poses: frameData.poses || [],
      events: frameData.events || []
    }

    trajectory.frames.push(frame)

    if (frameData.objects?.length > 0) {
      trajectory.objectDetections.push({
        timestamp,
        objects: frameData.objects
      })
    }

    if (frameData.poses?.length > 0) {
      trajectory.poseKeypoints.push({
        timestamp,
        poses: frameData.poses
      })
    }

    if (frameData.events?.length > 0) {
      trajectory.events.push({
        timestamp,
        events: frameData.events
      })
    }

    if (trajectory.frames.length > this.maxTrajectoryLength) {
      trajectory.frames.shift()
    }

    return trajectory
  }

  /**
   * 获取步骤的完整轨迹
   */
  getTrajectory(stepId) {
    return this.trajectories.get(stepId) || null
  }

  /**
   * 获取轨迹摘要（关键时间点的检测结果）
   */
  getTrajectorySummary(stepId) {
    const trajectory = this.trajectories.get(stepId)
    if (!trajectory) {return null}

    const summary = {
      stepId,
      duration: trajectory.frames.length > 0
        ? trajectory.frames[trajectory.frames.length - 1].relativeTime
        : 0,
      frameCount: trajectory.frames.length,
      objectTypes: new Set(),
      poseTypes: new Set(),
      eventTypes: new Set(),
      keyMoments: []
    }

    trajectory.frames.forEach(frame => {
      frame.objects?.forEach(obj => summary.objectTypes.add(obj.class))
      frame.poses?.forEach(pose => summary.poseTypes.add(pose.name || 'unknown'))
      frame.events?.forEach(evt => summary.eventTypes.add(evt.type))
    })

    summary.objectTypes = Array.from(summary.objectTypes)
    summary.poseTypes = Array.from(summary.poseTypes)
    summary.eventTypes = Array.from(summary.eventTypes)

    if (trajectory.events.length > 0) {
      trajectory.events.forEach(evt => {
        summary.keyMoments.push({
          timestamp: evt.timestamp,
          relativeTime: evt.timestamp - trajectory.startTime,
          events: evt.events
        })
      })
    }

    return summary
  }

  /**
   * 比较两个轨迹（学生轨迹 vs 标准轨迹）
   */
  compareTrajectories(studentTrajectory, standardTrajectory) {
    if (!studentTrajectory || !standardTrajectory) {
      return { similarity: 0, differences: [] }
    }

    const differences = []
    let totalComparisons = 0
    let matchedComparisons = 0

    const studentEvents = studentTrajectory.events || []
    const standardEvents = standardTrajectory.events || []

    standardEvents.forEach((stdEvt, index) => {
      totalComparisons++
      const studentEvt = studentEvents[index]

      if (studentEvt && studentEvt.events[0]?.type === stdEvt.events[0]?.type) {
        matchedComparisons++
      } else {
        differences.push({
          index,
          expected: stdEvt.events[0]?.type || 'none',
          actual: studentEvt?.events[0]?.type || 'none',
          timestamp: stdEvt.timestamp
        })
      }
    })

    const similarity = totalComparisons > 0 ? matchedComparisons / totalComparisons : 0

    return { similarity, differences }
  }

  /**
   * 清除指定步骤的轨迹
   */
  clearTrajectory(stepId) {
    this.trajectories.delete(stepId)
  }

  /**
   * 清除所有轨迹
   */
  clearAll() {
    this.trajectories.clear()
  }
}

// ============================================================
// 握持姿势规则模板
// ============================================================

export class GripPostureTemplates {
  static getTemplates() {
    return [
      {
        id: 'grip_test_tube',
        name: '试管握持姿势',
        toolName: 'test_tube',
        rules: [
          {
            type: 'angle',
            points: [5, 7, 9],
            operator: '>',
            threshold: 30,
            label: '手臂抬起',
            description: '左肩-左肘-左腕角度应大于30°'
          },
          {
            type: 'angle',
            points: [6, 8, 10],
            operator: '>',
            threshold: 30,
            label: '手臂抬起',
            description: '右肩-右肘-右腕角度应大于30°'
          },
          {
            type: 'distance',
            points: [9, 10],
            operator: '<',
            threshold: 0.15,
            normalizeBy: 'shoulder',
            label: '双手靠近',
            description: '双手距离应小于肩宽的15%'
          }
        ],
        logic: 'any',
        description: '试管握持：单手或双手持握，手臂抬起'
      },
      {
        id: 'grip_beaker',
        name: '烧杯握持姿势',
        toolName: 'beaker',
        rules: [
          {
            type: 'angle',
            points: [5, 7, 9],
            operator: '>',
            threshold: 45,
            label: '手臂抬起',
            description: '左肩-左肘-左腕角度应大于45°'
          },
          {
            type: 'angle',
            points: [6, 8, 10],
            operator: '>',
            threshold: 45,
            label: '手臂抬起',
            description: '右肩-右肘-右腕角度应大于45°'
          }
        ],
        logic: 'any',
        description: '烧杯握持：单手握住烧杯，手臂明显抬起'
      },
      {
        id: 'grip_dropper',
        name: '滴管握持姿势',
        toolName: 'dropper',
        rules: [
          {
            type: 'angle',
            points: [5, 7, 9],
            operator: '>',
            threshold: 60,
            label: '手臂高举',
            description: '左肩-左肘-左腕角度应大于60°'
          },
          {
            type: 'angle',
            points: [6, 8, 10],
            operator: '>',
            threshold: 60,
            label: '手臂高举',
            description: '右肩-右肘-右腕角度应大于60°'
          }
        ],
        logic: 'any',
        description: '滴管握持：手臂高举，使用滴管滴液'
      },
      {
        id: 'grip_graduated_cylinder',
        name: '量筒握持姿势',
        toolName: 'graduated_cylinder',
        rules: [
          {
            type: 'angle',
            points: [5, 7, 9],
            operator: '>',
            threshold: 30,
            label: '手臂抬起',
            description: '左肩-左肘-左腕角度应大于30°'
          },
          {
            type: 'visibility',
            points: [9],
            operator: '>',
            threshold: 0.7,
            label: '手腕可见',
            description: '左手腕应可见（置信度>0.7）'
          }
        ],
        logic: 'all',
        description: '量筒握持：手臂抬起且手腕可见'
      },
      {
        id: 'grip_multimeter',
        name: '万用表握持姿势',
        toolName: 'multimeter',
        rules: [
          {
            type: 'angle',
            points: [6, 8, 10],
            operator: '>',
            threshold: 30,
            label: '右手抬起',
            description: '右肩-右肘-右腕角度应大于30°'
          },
          {
            type: 'visibility',
            points: [10],
            operator: '>',
            threshold: 0.7,
            label: '右手腕可见',
            description: '右手腕应可见（置信度>0.7）'
          }
        ],
        logic: 'all',
        description: '万用表握持：右手持握万用表表笔'
      }
    ]
  }

  static getTemplateByTool(toolName) {
    return this.getTemplates().find(t => t.toolName === toolName)
  }
}

// ============================================================
// 仪器操作规则模板库
// ============================================================

export class InstrumentOperationTemplates {
  static getTemplates() {
    return [
      {
        id: 'op_titration',
        name: '滴定操作',
        instrument: 'burette',
        standardActions: [
          {
            name: '持滴管姿势',
            gripTemplateId: 'grip_dropper',
            rules: [
              { type: 'angle', points: [5, 7, 9], operator: '>', threshold: 60, label: '手臂高举' }
            ],
            logic: 'all'
          },
          {
            name: '滴定速度',
            rules: [
              { type: 'distance', points: [9, 10], operator: '<', threshold: 0.1, normalizeBy: 'shoulder', label: '双手靠近' }
            ],
            logic: 'all'
          },
          {
            name: '读数姿势',
            rules: [
              { type: 'angle', points: [0, 1, 2], operator: '<', threshold: 30, label: '视线水平' }
            ],
            logic: 'all'
          }
        ],
        sequence: ['持滴管姿势', '滴定速度', '读数姿势'],
        description: '滴定操作标准流程：持滴管→滴定→读数'
      },
      {
        id: 'op_pouring',
        name: '倾倒操作',
        instrument: 'beaker',
        standardActions: [
          {
            name: '持烧杯姿势',
            gripTemplateId: 'grip_beaker',
            rules: [
              { type: 'angle', points: [5, 7, 9], operator: '>', threshold: 45, label: '手臂抬起' }
            ],
            logic: 'all'
          },
          {
            name: '倾倒角度',
            rules: [
              { type: 'angle', points: [5, 7, 9], operator: '>', threshold: 70, label: '倾倒角度' }
            ],
            logic: 'all'
          },
          {
            name: '缓慢倾倒',
            rules: [
              { type: 'distance', points: [9, 11], operator: '<', threshold: 0.3, normalizeBy: 'torso', label: '手在腰部附近' }
            ],
            logic: 'all'
          }
        ],
        sequence: ['持烧杯姿势', '倾倒角度', '缓慢倾倒'],
        description: '倾倒操作标准流程：持烧杯→调整角度→缓慢倾倒'
      },
      {
        id: 'op_measurement',
        name: '测量操作',
        instrument: 'multimeter',
        standardActions: [
          {
            name: '持万用表姿势',
            gripTemplateId: 'grip_multimeter',
            rules: [
              { type: 'angle', points: [6, 8, 10], operator: '>', threshold: 30, label: '右手抬起' }
            ],
            logic: 'all'
          },
          {
            name: '测量读数',
            rules: [
              { type: 'visibility', points: [10], operator: '>', threshold: 0.7, label: '右手腕可见' }
            ],
            logic: 'all'
          }
        ],
        sequence: ['持万用表姿势', '测量读数'],
        description: '万用表测量操作标准流程：持表笔→测量读数'
      },
      {
        id: 'op_heating',
        name: '加热操作',
        instrument: 'alcohol_burner',
        standardActions: [
          {
            name: '点燃酒精灯',
            rules: [
              { type: 'object_detection', parameters: { objectClass: 'fire' }, minConfidence: 0.7 }
            ]
          },
          {
            name: '加热姿势',
            rules: [
              { type: 'angle', points: [5, 7, 9], operator: '>', threshold: 30, label: '手臂抬起' },
              { type: 'distance', points: [9, 11], operator: '>', threshold: 0.2, normalizeBy: 'torso', label: '手远离身体' }
            ],
            logic: 'all'
          },
          {
            name: '安全距离',
            rules: [
              { type: 'distance', points: [9, 0], operator: '>', threshold: 0.4, normalizeBy: 'torso', label: '手与面部保持距离' }
            ],
            logic: 'all'
          }
        ],
        sequence: ['点燃酒精灯', '加热姿势', '安全距离'],
        description: '加热操作标准流程：点燃→加热→保持安全距离'
      }
    ]
  }

  static getTemplateByInstrument(instrumentName) {
    return this.getTemplates().find(t => t.instrument === instrumentName)
  }

  static getTemplateById(id) {
    return this.getTemplates().find(t => t.id === id)
  }
}

export default {
  CompositeEventEngine,
  TemporalTrajectoryRecorder,
  GripPostureTemplates,
  InstrumentOperationTemplates
}
