import { ref, computed, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// 本地知识库（增强版）
const QA_PAIRS = new Map([
  ['如何提高学生课堂参与度', '提高学生课堂参与度的方法：\n1. 使用互动式教学，多提问\n2. 小组合作学习\n3. 游戏化教学元素\n4. 及时反馈和鼓励\n5. 创设真实情境任务\n6. 使用多媒体教学资源\n7. 设置挑战性任务'],
  ['什么是形成性评价', '形成性评价是在教学过程中进行的评价，目的是了解学生的学习进展，及时调整教学策略。与终结性评价不同，它更注重过程而非结果。\n\n常用方法：\n- 课堂观察\n- 学习日志\n- 同伴互评\n- 自我反思'],
  ['如何设计有效的课堂提问', '有效课堂提问设计：\n1. 问题要有层次性（记忆、理解、应用、分析）\n2. 给学生思考时间\n3. 鼓励开放性回答\n4. 追问和引导\n5. 联系学生实际\n6. 使用等待时间（3-5秒）\n7. 避免是/否问题'],
  ['有哪些好的课堂管理技巧', '课堂管理技巧：\n1. 建立明确的规则和期望\n2. 积极的师生关系\n3. 有效的过渡管理\n4. 及时处理问题行为\n5. 使用非语言信号\n6. 保持一致性\n7. 正面强化好行为'],
  ['如何激发学生学习兴趣', '激发学生学习兴趣的方法：\n1. 联系生活实际\n2. 创设问题情境\n3. 多样化教学方法\n4. 给予自主选择权\n5. 及时正面反馈\n6. 使用故事和案例\n7. 设置适当挑战'],
  ['什么是差异化教学', '差异化教学是根据学生的不同需求、兴趣和能力，调整教学内容、过程和产品的教学策略。包括：\n1. 内容差异化\n2. 过程差异化\n3. 产品差异化\n4. 学习环境差异化'],
  ['如何进行有效的课堂评价', '有效课堂评价方法：\n1. 形成性评价\n2. 同伴互评\n3. 自我评价\n4. 表现性评价\n5. 档案袋评价\n6. 量规评价\n7. 观察记录'],
  ['如何培养学生的批判性思维', '培养批判性思维的方法：\n1. 提出开放性问题\n2. 鼓励质疑和辩论\n3. 分析不同观点\n4. 教授逻辑推理\n5. 反思和元认知训练\n6. 使用思维工具\n7. 创设真实问题情境'],
  ['什么是项目式学习', '项目式学习（PBL）是一种以学生为中心的教学方法，学生通过长时间探究真实、复杂的问题来学习知识和技能。\n\n核心要素：\n- 真实问题\n- 持续探究\n- 学生选择\n- 反思\n- 公开展示'],
  ['如何设计有效的教学活动', '设计有效教学活动的原则：\n1. 明确学习目标\n2. 考虑学生先备知识\n3. 多样化活动形式\n4. 提供及时反馈\n5. 促进合作学习\n6. 联系真实情境\n7. 鼓励自主学习'],
  ['什么是翻转课堂', '翻转课堂是一种教学模式，学生在课前通过视频等资源学习新知识，课堂时间用于讨论、练习和深化理解。\n\n优势：\n- 个性化学习节奏\n- 更多互动时间\n- 深度学习机会\n- 教师更多指导'],
  ['如何进行有效的教学反思', '有效教学反思的方法：\n1. 写教学日志\n2. 同行观察和反馈\n3. 录像分析\n4. 学生反馈调查\n5. 行动研究\n6. 专业学习社群\n7. 定期回顾和改进']
])

export function useQaEngine() {
  const modelStatus = ref('loading') // loading, ready, error
  const isProcessing = ref(false)
  const modelInfo = ref(null)
  const conversationHistory = ref([])
  const streamingText = ref('')
  const isStreaming = ref(false)

  const statusText = computed(() => {
    switch (modelStatus.value) {
      case 'loading': return '模型加载中...'
      case 'ready': return 'AI 模型就绪'
      case 'error': return '使用本地知识库'
      default: return ''
    }
  })

  // 监听流式输出事件
  let unlistenToken = null
  let unlistenDone = null

  const setupStreamListeners = async () => {
    unlistenToken = await listen('qa-stream-token', (event) => {
      streamingText.value = event.payload.partial_text
      isStreaming.value = true
    })

    unlistenDone = await listen('qa-stream-done', (event) => {
      streamingText.value = event.payload.partial_text
      isStreaming.value = false
    })
  }

  const cleanupStreamListeners = () => {
    if (unlistenToken) {
      unlistenToken()
      unlistenToken = null
    }
    if (unlistenDone) {
      unlistenDone()
      unlistenDone = null
    }
  }

  const initModel = async () => {
    try {
      console.log('[QA Engine] 尝试启动 Ollama 本地引擎...')

      // 调用 Tauri 命令加载模型
      const result = await invoke('qa_load_model')

      if (result.success) {
        modelStatus.value = 'ready'
        modelInfo.value = {
          message: result.answer
        }
        console.log('[QA Engine] AI 模型加载成功:', result.answer)

        // 设置流式监听
        await setupStreamListeners()

        return true
      } else {
        throw new Error(result.error || '模型加载失败')
      }
    } catch (error) {
      console.warn('[QA Engine] 模型加载失败，使用本地知识库:', error.message)
      modelStatus.value = 'error'
      return false
    }
  }

  const findSimilarQuestion = (question) => {
    const lowerQuestion = question.toLowerCase()

    for (const [key, value] of QA_PAIRS.entries()) {
      const lowerKey = key.toLowerCase()

      // 简单相似度计算：检查关键词重叠
      const questionWords = lowerQuestion.split('')
      const keyWords = lowerKey.split('')

      let matchCount = 0
      for (const char of questionWords) {
        if (keyWords.includes(char)) {
          matchCount++
        }
      }

      const similarity = matchCount / Math.max(questionWords.length, keyWords.length)

      if (similarity > 0.5) {
        return value
      }
    }

    return null
  }

  const query = async (question, onStreamUpdate = null) => {
    if (!question || !question.trim()) {
      return '请输入您的问题'
    }

    isProcessing.value = true
    streamingText.value = ''

    try {
      // 如果模型就绪，使用模型推理
      if (modelStatus.value === 'ready') {
        return await queryWithModel(question, onStreamUpdate)
      }

      // 否则使用本地知识库
      const answer = findSimilarQuestion(question)
      if (answer) {
        return answer
      }

      return '这是一个很好的问题！目前我使用本地知识库回答。下载 AI 模型后，我可以提供更智能的回答。\n\n您可以尝试问我：\n- 如何提高学生课堂参与度？\n- 什么是形成性评价？\n- 如何设计有效的课堂提问？'

    } catch (error) {
      console.error('[QA Engine] 查询失败:', error)
      return '抱歉，处理您的问题时出现错误。请稍后重试。'
    } finally {
      isProcessing.value = false
    }
  }

  const queryWithModel = async (question, onStreamUpdate = null) => {
    try {
      // 调用 Tauri 命令进行流式推理
      const result = await invoke('qa_query_stream', {
        request: { question }
      })

      if (result.success && result.answer) {
        return result.answer
      }

      // 如果模型推理失败，回退到本地知识库
      const answer = findSimilarQuestion(question)
      return answer || `关于"${question}"，这是一个很好的教学问题。

作为 AI 教学助手，我可以为您提供以下建议：

1. 结合具体教学情境分析问题
2. 考虑学生的年龄特点和认知水平
3. 参考教育教学理论和实践案例
4. 与同行交流经验和心得

（注：当前使用本地知识库模式回答）`

    } catch (error) {
      console.error('[QA Engine] 模型推理失败:', error)
      return findSimilarQuestion(question) || '抱歉，处理您的问题时出现错误。请稍后重试。'
    }
  }

  // 设置系统提示词
  const setSystemPrompt = async (prompt) => {
    try {
      const result = await invoke('qa_set_system_prompt', {
        request: { prompt }
      })
      console.log('[QA Engine] 系统提示词已更新')
      return result.success
    } catch (error) {
      console.error('[QA Engine] 设置系统提示词失败:', error)
      return false
    }
  }

  // 清空对话历史
  const clearHistory = async () => {
    try {
      const result = await invoke('qa_clear_history', {
        request: {}
      })
      conversationHistory.value = []
      console.log('[QA Engine] 对话历史已清空')
      return result.success
    } catch (error) {
      console.error('[QA Engine] 清空历史失败:', error)
      return false
    }
  }

  // 获取对话历史
  const getHistory = async () => {
    try {
      const history = await invoke('qa_get_history')
      conversationHistory.value = history
      return history
    } catch (error) {
      console.error('[QA Engine] 获取历史失败:', error)
      return []
    }
  }

  // 组件卸载时清理
  onUnmounted(() => {
    cleanupStreamListeners()
  })

  return {
    modelStatus,
    isProcessing,
    isStreaming,
    streamingText,
    conversationHistory,
    statusText,
    initModel,
    query,
    setSystemPrompt,
    clearHistory,
    getHistory
  }
}
