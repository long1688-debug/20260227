/**
 * 测试用SOP定义
 *
 * 仅使用目标检测事件，用于验证真实检测功能
 * 不需要姿态识别或手势识别
 */

export const simpleTestSOP = {
  id: 'simple_test_sop_v1',
  name: '简单目标检测测试',
  description: '用于验证真实摄像头检测功能的简化SOP',
  version: '1.0',
  author: 'System',
  category: 'test',
  tags: ['test', 'object-detection', 'simple'],
  timeLimit: 300, // 5分钟
  steps: [
    {
      id: 'step1_detect_person',
      name: '检测人员',
      description: '系统需要检测到画面中有人',
      order: 1,
      weight: 20,
      timeLimit: 60,
      events: [
        {
          id: 'event_person',
          type: 'object_detection',
          signal: '检测到人员',
          description: '在画面中检测到人员',
          parameters: {
            objects: ['person'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      constraints: [],
      expertTips: '请确保人员完整出现在画面中'
    },
    {
      id: 'step2_detect_phone',
      name: '检测手机',
      description: '系统需要检测到手机',
      order: 2,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step1_detect_person'],
      events: [
        {
          id: 'event_phone',
          type: 'object_detection',
          signal: '检测到手机',
          description: '在画面中检测到手机',
          parameters: {
            objects: ['cell phone'],
            minConfidence: 0.4
          },
          confidence: 0.4
        }
      ],
      constraints: [],
      expertTips: '请举起手机，确保清晰可见'
    },
    {
      id: 'step3_detect_bottle',
      name: '检测水瓶',
      description: '系统需要检测到水瓶或杯子',
      order: 3,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step2_detect_phone'],
      events: [
        {
          id: 'event_bottle',
          type: 'object_detection',
          signal: '检测到水瓶',
          description: '在画面中检测到水瓶或杯子',
          parameters: {
            objects: ['bottle', 'cup'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      constraints: [],
      expertTips: '请举起水瓶或杯子'
    },
    {
      id: 'step4_detect_multiple',
      name: '检测多个物体',
      description: '系统需要同时检测到人员和手机',
      order: 4,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step3_detect_bottle'],
      events: [
        {
          id: 'event_person_and_phone',
          type: 'object_detection',
          signal: '同时检测到人员和手机',
          description: '在画面中同时检测到人员和手机',
          parameters: {
            objects: ['person', 'cell phone'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      constraints: [],
      expertTips: '请一手拿手机，确保人员也在画面中'
    },
    {
      id: 'step5_detect_laptop',
      name: '检测笔记本电脑',
      description: '系统需要检测到笔记本电脑',
      order: 5,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step4_detect_multiple'],
      events: [
        {
          id: 'event_laptop',
          type: 'object_detection',
          signal: '检测到笔记本电脑',
          description: '在画面中检测到笔记本电脑',
          parameters: {
            objects: ['laptop'],
            minConfidence: 0.4
          },
          confidence: 0.4
        }
      ],
      constraints: [],
      expertTips: '请打开笔记本电脑，确保屏幕可见'
    }
  ],
  scoring: {
    maxScore: 100,
    passingScore: 60,
    vetoRules: [],
    deductionRules: []
  }
}

/**
 * 办公室场景测试SOP
 */
export const officeTestSOP = {
  id: 'office_test_sop_v1',
  name: '办公室场景测试',
  description: '测试办公室常见物品的检测',
  version: '1.0',
  author: 'System',
  category: 'test',
  tags: ['test', 'office', 'object-detection'],
  timeLimit: 300,
  steps: [
    {
      id: 'step1_chair',
      name: '检测椅子',
      description: '检测到椅子',
      order: 1,
      weight: 20,
      timeLimit: 60,
      events: [
        {
          id: 'event_chair',
          type: 'object_detection',
          signal: '检测到椅子',
          parameters: {
            objects: ['chair'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      expertTips: '请确保椅子在画面中'
    },
    {
      id: 'step2_keyboard',
      name: '检测键盘',
      description: '检测到键盘',
      order: 2,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step1_chair'],
      events: [
        {
          id: 'event_keyboard',
          type: 'object_detection',
          signal: '检测到键盘',
          parameters: {
            objects: ['keyboard'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      expertTips: '请拿起键盘或指向键盘'
    },
    {
      id: 'step3_mouse',
      name: '检测鼠标',
      description: '检测到鼠标',
      order: 3,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step2_keyboard'],
      events: [
        {
          id: 'event_mouse',
          type: 'object_detection',
          signal: '检测到鼠标',
          parameters: {
            objects: ['mouse'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      expertTips: '请拿起鼠标'
    },
    {
      id: 'step4_tv',
      name: '检测电视/显示器',
      description: '检测到电视或显示器',
      order: 4,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step3_mouse'],
      events: [
        {
          id: 'event_tv',
          type: 'object_detection',
          signal: '检测到显示器',
          parameters: {
            objects: ['tv', 'laptop'],
            minConfidence: 0.4
          },
          confidence: 0.4
        }
      ],
      expertTips: '请指向显示器或打开笔记本'
    },
    {
      id: 'step5_book',
      name: '检测书本',
      description: '检测到书本',
      order: 5,
      weight: 20,
      timeLimit: 60,
      dependencies: ['step4_tv'],
      events: [
        {
          id: 'event_book',
          type: 'object_detection',
          signal: '检测到书本',
          parameters: {
            objects: ['book'],
            minConfidence: 0.5
          },
          confidence: 0.5
        }
      ],
      expertTips: '请举起一本书'
    }
  ],
  scoring: {
    maxScore: 100,
    passingScore: 60,
    vetoRules: [],
    deductionRules: []
  }
}

/**
 * 获取所有测试SOP
 */
export const testSOPs = [simpleTestSOP, officeTestSOP]

export default {
  simpleTestSOP,
  officeTestSOP,
  testSOPs
}
