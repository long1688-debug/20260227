/**
 * 专家动作库服务
 *
 * 核心理念：存储标准操作动作的骨架数据，用于实时比对学生操作
 * 支持毫秒级偏差计算和修正提示生成
 *
 * 数据结构：
 * - 场景分类（实验操作、体育动作、舞蹈编排等）
 * - 标准动作定义（关键点坐标、容差范围、步骤序列）
 * - 修正提示规则（偏差阈值、提示方式、语音指导）
 */

import { COCO_KEYPOINTS } from './pose-rules'

// 本地存储键名
const STORAGE_KEY = 'expert_action_library'
const ACTIVE_SCENARIO_KEY = 'active_expert_scenario'

/**
 * 专家动作库数据结构
 */
export class ExpertActionLibrary {
  constructor() {
    this.library = this.loadLibrary()
    this.activeScenario = this.loadActiveScenario()
  }

  /**
   * 从 localStorage 加载专家库
   */
  loadLibrary() {
    try {
      const data = localStorage.getItem(STORAGE_KEY)
      if (data) {
        return JSON.parse(data)
      }
    } catch (e) {
      console.error('[ExpertLibrary] 加载专家库失败:', e)
    }
    return this.getDefaultLibrary()
  }

  /**
   * 保存专家库到 localStorage
   */
  saveLibrary() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.library))
      console.log(`[ExpertLibrary] 已保存 ${Object.keys(this.library).length} 个场景`)
    } catch (e) {
      console.error('[ExpertLibrary] 保存专家库失败:', e)
    }
  }

  /**
   * 加载当前激活场景
   */
  loadActiveScenario() {
    try {
      return localStorage.getItem(ACTIVE_SCENARIO_KEY) || null
    } catch (e) {
      return null
    }
  }

  /**
   * 设置当前激活场景
   */
  setActiveScenario(scenarioId) {
    this.activeScenario = scenarioId
    try {
      localStorage.setItem(ACTIVE_SCENARIO_KEY, scenarioId)
    } catch (e) {
      console.error('[ExpertLibrary] 保存激活场景失败:', e)
    }
  }

  /**
   * 获取默认专家库（预置场景模板）
   */
  getDefaultLibrary() {
    return {
      'lab-titration': {
        id: 'lab-titration',
        name: '化学滴定操作',
        category: '实验操作',
        description: '标准化学滴定操作流程，包含握瓶、滴定、摇瓶三个关键步骤',
        enabled: true,
        createdAt: Date.now(),
        steps: [
          {
            id: 'step-1',
            name: '握瓶姿势',
            description: '右手握滴定管，左手握锥形瓶',
            duration: 3000,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 150 },
                left_eye: { x: 300, y: 140 },
                right_eye: { x: 340, y: 140 },
                left_shoulder: { x: 250, y: 200 },
                right_shoulder: { x: 390, y: 200 },
                left_elbow: { x: 200, y: 280 },
                right_elbow: { x: 440, y: 280 },
                left_wrist: { x: 180, y: 350 },
                right_wrist: { x: 460, y: 350 },
                left_hip: { x: 270, y: 400 },
                right_hip: { x: 370, y: 400 },
                left_knee: { x: 260, y: 500 },
                right_knee: { x: 380, y: 500 },
                left_ankle: { x: 250, y: 600 },
                right_ankle: { x: 390, y: 600 },
              }),
              tolerance: {
                angle: 10,
                distance: 0.15,
                position: 20
              }
            },
            evaluation: {
              criticalPoints: ['right_wrist', 'left_wrist', 'right_elbow'],
              expectedAngles: {
                'right_elbow': { min: 60, max: 120 },
                'left_elbow': { min: 45, max: 90 }
              }
            }
          },
          {
            id: 'step-2',
            name: '滴定速度控制',
            description: '控制滴定速度，保持匀速滴加',
            duration: 5000,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 150 },
                left_eye: { x: 300, y: 140 },
                right_eye: { x: 340, y: 140 },
                left_shoulder: { x: 250, y: 200 },
                right_shoulder: { x: 390, y: 200 },
                left_elbow: { x: 210, y: 270 },
                right_elbow: { x: 430, y: 290 },
                left_wrist: { x: 190, y: 340 },
                right_wrist: { x: 450, y: 360 },
                left_hip: { x: 270, y: 400 },
                right_hip: { x: 370, y: 400 },
                left_knee: { x: 260, y: 500 },
                right_knee: { x: 380, y: 500 },
                left_ankle: { x: 250, y: 600 },
                right_ankle: { x: 390, y: 600 },
              }),
              tolerance: {
                angle: 8,
                distance: 0.12,
                position: 15
              }
            },
            evaluation: {
              criticalPoints: ['right_wrist', 'right_elbow'],
              expectedAngles: {
                'right_elbow': { min: 70, max: 110 }
              }
            }
          },
          {
            id: 'step-3',
            name: '摇瓶动作',
            description: '左手匀速摇动锥形瓶',
            duration: 4000,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 150 },
                left_eye: { x: 300, y: 140 },
                right_eye: { x: 340, y: 140 },
                left_shoulder: { x: 250, y: 200 },
                right_shoulder: { x: 390, y: 200 },
                left_elbow: { x: 190, y: 280 },
                right_elbow: { x: 440, y: 280 },
                left_wrist: { x: 170, y: 360 },
                right_wrist: { x: 460, y: 350 },
                left_hip: { x: 270, y: 400 },
                right_hip: { x: 370, y: 400 },
                left_knee: { x: 260, y: 500 },
                right_knee: { x: 380, y: 500 },
                left_ankle: { x: 250, y: 600 },
                right_ankle: { x: 390, y: 600 },
              }),
              tolerance: {
                angle: 12,
                distance: 0.18,
                position: 25
              }
            },
            evaluation: {
              criticalPoints: ['left_wrist', 'left_elbow', 'left_shoulder'],
              expectedAngles: {
                'left_elbow': { min: 50, max: 100 }
              }
            }
          }
        ],
        scoring: {
          weights: {
            'step-1': 0.3,
            'step-2': 0.4,
            'step-3': 0.3
          },
          passThreshold: 75
        }
      },
      'lab-pipette': {
        id: 'lab-pipette',
        name: '移液管操作',
        category: '实验操作',
        description: '标准移液管使用流程',
        enabled: true,
        createdAt: Date.now(),
        steps: [
          {
            id: 'step-1',
            name: '吸液姿势',
            description: '垂直握持移液管，缓慢吸液',
            duration: 3000,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 150 },
                left_eye: { x: 300, y: 140 },
                right_eye: { x: 340, y: 140 },
                left_shoulder: { x: 250, y: 200 },
                right_shoulder: { x: 390, y: 200 },
                left_elbow: { x: 220, y: 280 },
                right_elbow: { x: 420, y: 270 },
                left_wrist: { x: 200, y: 350 },
                right_wrist: { x: 440, y: 340 },
                left_hip: { x: 270, y: 400 },
                right_hip: { x: 370, y: 400 },
                left_knee: { x: 260, y: 500 },
                right_knee: { x: 380, y: 500 },
                left_ankle: { x: 250, y: 600 },
                right_ankle: { x: 390, y: 600 },
              }),
              tolerance: {
                angle: 5,
                distance: 0.1,
                position: 15
              }
            },
            evaluation: {
              criticalPoints: ['right_wrist', 'right_elbow', 'nose'],
              expectedAngles: {
                'right_elbow': { min: 80, max: 100 }
              }
            }
          }
        ],
        scoring: {
          weights: {
            'step-1': 1.0
          },
          passThreshold: 80
        }
      },
      'sport-basketball-shoot': {
        id: 'sport-basketball-shoot',
        name: '篮球投篮姿势',
        category: '体育动作',
        description: '标准篮球投篮动作分解',
        enabled: true,
        createdAt: Date.now(),
        steps: [
          {
            id: 'step-1',
            name: '准备姿势',
            description: '双脚分开与肩同宽，膝盖微屈',
            duration: 2000,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 180 },
                left_eye: { x: 300, y: 170 },
                right_eye: { x: 340, y: 170 },
                left_shoulder: { x: 250, y: 230 },
                right_shoulder: { x: 390, y: 230 },
                left_elbow: { x: 230, y: 300 },
                right_elbow: { x: 410, y: 300 },
                left_wrist: { x: 220, y: 370 },
                right_wrist: { x: 420, y: 370 },
                left_hip: { x: 270, y: 380 },
                right_hip: { x: 370, y: 380 },
                left_knee: { x: 260, y: 480 },
                right_knee: { x: 380, y: 480 },
                left_ankle: { x: 250, y: 580 },
                right_ankle: { x: 390, y: 580 },
              }),
              tolerance: {
                angle: 15,
                distance: 0.2,
                position: 30
              }
            },
            evaluation: {
              criticalPoints: ['left_knee', 'right_knee', 'left_hip', 'right_hip'],
              expectedAngles: {
                'left_knee': { min: 120, max: 150 },
                'right_knee': { min: 120, max: 150 }
              }
            }
          },
          {
            id: 'step-2',
            name: '投篮出手',
            description: '手臂伸直，手腕下压',
            duration: 1500,
            standardPose: {
              keypoints: this.createStandardKeypoints({
                nose: { x: 320, y: 160 },
                left_eye: { x: 300, y: 150 },
                right_eye: { x: 340, y: 150 },
                left_shoulder: { x: 250, y: 210 },
                right_shoulder: { x: 390, y: 210 },
                left_elbow: { x: 240, y: 280 },
                right_elbow: { x: 430, y: 250 },
                left_wrist: { x: 230, y: 350 },
                right_wrist: { x: 450, y: 200 },
                left_hip: { x: 270, y: 360 },
                right_hip: { x: 370, y: 360 },
                left_knee: { x: 260, y: 460 },
                right_knee: { x: 380, y: 460 },
                left_ankle: { x: 250, y: 560 },
                right_ankle: { x: 390, y: 560 },
              }),
              tolerance: {
                angle: 12,
                distance: 0.15,
                position: 25
              }
            },
            evaluation: {
              criticalPoints: ['right_wrist', 'right_elbow', 'right_shoulder'],
              expectedAngles: {
                'right_elbow': { min: 150, max: 180 },
                'right_shoulder': { min: 60, max: 90 }
              }
            }
          }
        ],
        scoring: {
          weights: {
            'step-1': 0.4,
            'step-2': 0.6
          },
          passThreshold: 70
        }
      }
    }
  }

  /**
   * 创建标准关键点数组
   */
  createStandardKeypoints(pointMap) {
    const keypoints = []
    for (let i = 0; i < COCO_KEYPOINTS.length; i++) {
      const kp = COCO_KEYPOINTS[i]
      const point = pointMap[kp.name]
      if (point) {
        keypoints.push({
          x: point.x,
          y: point.y,
          confidence: 1.0,
          name: kp.name
        })
      } else {
        keypoints.push({
          x: 0,
          y: 0,
          confidence: 0,
          name: kp.name
        })
      }
    }
    return keypoints
  }

  /**
   * 获取所有场景列表
   */
  getScenarios() {
    return Object.values(this.library).filter(s => s.enabled)
  }

  /**
   * 获取指定场景
   */
  getScenario(scenarioId) {
    return this.library[scenarioId] || null
  }

  /**
   * 获取当前激活场景
   */
  getActiveScenario() {
    if (!this.activeScenario) {
      return null
    }
    return this.library[this.activeScenario] || null
  }

  /**
   * 添加新场景
   */
  addScenario(scenario) {
    const id = scenario.id || `scenario-${Date.now()}`
    this.library[id] = {
      ...scenario,
      id,
      createdAt: Date.now(),
      enabled: true
    }
    this.saveLibrary()
    return this.library[id]
  }

  /**
   * 更新场景
   */
  updateScenario(scenarioId, updates) {
    if (!this.library[scenarioId]) {
      return null
    }
    this.library[scenarioId] = {
      ...this.library[scenarioId],
      ...updates,
      updatedAt: Date.now()
    }
    this.saveLibrary()
    return this.library[scenarioId]
  }

  /**
   * 删除场景
   */
  deleteScenario(scenarioId) {
    if (this.activeScenario === scenarioId) {
      this.activeScenario = null
    }
    delete this.library[scenarioId]
    this.saveLibrary()
  }

  /**
   * 导出场景为JSON
   */
  exportScenario(scenarioId) {
    const scenario = this.library[scenarioId]
    if (!scenario) {
      return null
    }
    return JSON.stringify(scenario, null, 2)
  }

  /**
   * 从JSON导入场景
   */
  importScenario(jsonStr) {
    try {
      const scenario = JSON.parse(jsonStr)
      if (!scenario.id || !scenario.name || !scenario.steps) {
        throw new Error('场景数据格式错误')
      }
      return this.addScenario(scenario)
    } catch (e) {
      console.error('[ExpertLibrary] 导入场景失败:', e)
      throw e
    }
  }

  /**
   * 导出整个专家库
   */
  exportLibrary() {
    return JSON.stringify(this.library, null, 2)
  }

  /**
   * 导入整个专家库
   */
  importLibrary(jsonStr) {
    try {
      const library = JSON.parse(jsonStr)
      this.library = { ...this.library, ...library }
      this.saveLibrary()
      return this.library
    } catch (e) {
      console.error('[ExpertLibrary] 导入专家库失败:', e)
      throw e
    }
  }
}

/**
 * 单例实例
 */
let expertLibraryInstance = null

export function getExpertLibrary() {
  if (!expertLibraryInstance) {
    expertLibraryInstance = new ExpertActionLibrary()
  }
  return expertLibraryInstance
}

export default getExpertLibrary
