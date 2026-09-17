export class LocalKnowledgeBase {
  constructor() {
    this.db = null;
    this.qaPairs = new Map();
    this.isInitialized = false;
  }

  async init() {
    await this.loadKnowledgeBase();
    this.isInitialized = true;
  }

  async loadKnowledgeBase() {
    this.qaPairs = new Map([
      [
        '如何提高学生注意力',
        '建议采用以下方法：1) 设置明确的学习目标；2) 使用互动式教学；3) 适当休息和运动；4) 创设有趣的学习环境。'
      ],
      [
        '如何设计课堂互动',
        '课堂互动设计要点：1) 提前准备问题；2) 使用小组讨论；3) 运用游戏化元素；4) 及时反馈和鼓励。'
      ],
      [
        '如何评估学生学习效果',
        '评估方法包括：1) 形成性评估；2) 总结性评估；3) 同伴互评；4) 自我评估。建议综合运用多种评估方式。'
      ],
      [
        '如何处理课堂纪律问题',
        '处理纪律问题：1) 建立明确的课堂规则；2) 及时制止不当行为；3) 采用正面引导；4) 与家长沟通合作。'
      ],
      [
        '如何激发学生学习兴趣',
        '激发兴趣的方法：1) 联系实际生活；2) 使用多媒体资源；3) 设置挑战性任务；4) 给予自主选择权。'
      ],
      [
        '什么是形成性评估',
        '形成性评估是在教学过程中进行的持续性评估，目的是及时发现问题并调整教学策略。包括课堂观察、提问、小测验等方式。'
      ],
      [
        '什么是差异化教学',
        '差异化教学是根据学生的不同需求、能力和学习风格，调整教学内容、过程和产品的教学策略。'
      ],
      [
        '怎么准备一堂好课',
        '备课要点：1) 明确教学目标；2) 分析学情；3) 设计教学流程；4) 准备教学资源；5) 预设问题和应对策略。'
      ],
      [
        '怎么进行教学反思',
        '教学反思步骤：1) 回顾教学过程；2) 分析成功和不足；3) 收集学生反馈；4) 制定改进计划；5) 实施并跟踪效果。'
      ],
      [
        '怎么使用多媒体教学',
        '多媒体教学建议：1) 选择合适的媒体形式；2) 控制使用时间；3) 与教学目标结合；4) 注意版权问题；5) 准备备用方案。'
      ]
    ]);

    console.log(`知识库已加载，共 ${this.qaPairs.size} 条问答对`);
  }

  async search(question) {
    if (!this.isInitialized) {
      return null;
    }

    const normalizedQuestion = question.toLowerCase().trim();

    for (const [key, value] of this.qaPairs) {
      if (this.isSimilar(normalizedQuestion, key.toLowerCase())) {
        return value;
      }
    }

    return null;
  }

  isSimilar(str1, str2) {
    if (str1 === str2) return true;

    if (str1.includes(str2) || str2.includes(str1)) {
      return true;
    }

    const words1 = str1.split(/\s+/);
    const words2 = str2.split(/\s+/);

    let matchCount = 0;
    for (const word of words1) {
      if (words2.some(w => w.includes(word) || word.includes(w))) {
        matchCount++;
      }
    }

    return matchCount / Math.max(words1.length, words2.length) > 0.5;
  }

  async addQA(question, answer) {
    this.qaPairs.set(question.toLowerCase(), answer);
    console.log('已添加新的问答对');
  }

  async removeQA(question) {
    this.qaPairs.delete(question.toLowerCase());
    console.log('已删除问答对');
  }

  getQAList() {
    return Array.from(this.qaPairs.entries());
  }

  async exportData() {
    const data = Array.from(this.qaPairs.entries());
    return JSON.stringify(data, null, 2);
  }

  async importData(jsonData) {
    try {
      const data = JSON.parse(jsonData);
      for (const [question, answer] of data) {
        this.qaPairs.set(question.toLowerCase(), answer);
      }
      console.log(`已导入 ${data.length} 条问答对`);
    } catch (error) {
      console.error('导入数据失败:', error);
      throw error;
    }
  }
}
