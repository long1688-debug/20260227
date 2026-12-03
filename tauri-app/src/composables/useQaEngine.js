import { ref, computed, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

// 动态加载所有知识库文件
// 原实现使用 Webpack 的 require.context，Vite/ESM 环境 require 未定义 →
// 模块加载阶段抛 ReferenceError，导致整个 Vue 应用无法挂载（登录页纯黑屏）。
// 改用 Vite 官方的 import.meta.glob（eager 同步加载，行为与原来一致）。
const knowledgeModules = import.meta.glob('./knowledge-bases/*.js', { eager: true })
const allKnowledgeBases = {}
Object.values(knowledgeModules).forEach((module) => {
  const exports = Object.keys(module)
  exports.forEach(exp => {
    if (Array.isArray(module[exp])) {
      allKnowledgeBases[exp] = new Map(module[exp])
    } else if (module[exp] && typeof module[exp] === 'object' && module[exp] instanceof Map) {
      allKnowledgeBases[exp] = module[exp]
    }
  })
})

// 获取特定知识库
const VOCATIONAL_KNOWLEDGE_PAIRS = allKnowledgeBases['VOCATIONAL_KNOWLEDGE_PAIRS'] || new Map()
const SPECIALIZED_KNOWLEDGE_PAIRS = allKnowledgeBases['SPECIALIZED_KNOWLEDGE_PAIRS'] || new Map()
const LEISURE_HEALTH_PAIRS = allKnowledgeBases['leisureHealthKnowledgeBase'] || new Map()

// 合并所有专业知识库（排除已单独引用的）
const ALL_VOCATIONAL_PAIRS = new Map([
  ...VOCATIONAL_KNOWLEDGE_PAIRS,
  ...LEISURE_HEALTH_PAIRS,
  ...Object.entries(allKnowledgeBases).reduce((acc, [key, map]) => {
    if (key !== 'VOCATIONAL_KNOWLEDGE_PAIRS' && key !== 'SPECIALIZED_KNOWLEDGE_PAIRS' && key !== 'leisureHealthKnowledgeBase' && map instanceof Map) {
      return [...acc, ...map]
    }
    return acc
  }, [])
])

// 综合知识库：通用教学问答 + 中高职专业知识库（18个专业大类）+ 重点扩展专业知识
const QA_PAIRS = new Map([
  // 通用教学问答（20个）
  // 教学方法类（7个）
  ['如何提高学生课堂参与度', '提高学生课堂参与度的方法：\n1. 使用互动式教学，多提问\n2. 小组合作学习\n3. 游戏化教学元素\n4. 及时反馈和鼓励\n5. 创设真实情境任务\n6. 使用多媒体教学资源\n7. 设置挑战性任务'],
  ['什么是形成性评价', '形成性评价是在教学过程中进行的评价，目的是了解学生的学习进展，及时调整教学策略。与终结性评价不同，它更注重过程而非结果。\n\n常用方法：\n- 课堂观察\n- 学习日志\n- 同伴互评\n- 自我反思'],
  ['如何设计有效的课堂提问', '有效课堂提问设计：\n1. 问题要有层次性（记忆、理解、应用、分析）\n2. 给学生思考时间\n3. 鼓励开放性回答\n4. 追问和引导\n5. 联系学生实际\n6. 使用等待时间（3-5秒）\n7. 避免是/否问题'],
  ['什么是差异化教学', '差异化教学是根据学生的不同需求、兴趣和能力，调整教学内容、过程和产品的教学策略。包括：\n1. 内容差异化\n2. 过程差异化\n3. 产品差异化\n4. 学习环境差异化'],
  ['什么是项目式学习', '项目式学习（PBL）是一种以学生为中心的教学方法，学生通过长时间探究真实、复杂的问题来学习知识和技能。\n\n核心要素：\n- 真实问题\n- 持续探究\n- 学生选择\n- 反思\n- 公开展示'],
  ['什么是翻转课堂', '翻转课堂是一种教学模式，学生在课前通过视频等资源学习新知识，课堂时间用于讨论、练习和深化理解。\n\n优势：\n- 个性化学习节奏\n- 更多互动时间\n- 深度学习机会\n- 教师更多指导'],
  ['如何进行有效的教学反思', '有效教学反思的方法：\n1. 写教学日志\n2. 同行观察和反馈\n3. 录像分析\n4. 学生反馈调查\n5. 行动研究\n6. 专业学习社群\n7. 定期回顾和改进'],

  // 课堂管理类（3个）
  ['有哪些好的课堂管理技巧', '课堂管理技巧：\n1. 建立明确的规则和期望\n2. 积极的师生关系\n3. 有效的过渡管理\n4. 及时处理问题行为\n5. 使用非语言信号\n6. 保持一致性\n7. 正面强化好行为'],
  ['如何处理学生问题行为', '处理学生问题行为的方法：\n1. 保持冷静，不要情绪化\n2. 私下沟通，避免当众批评\n3. 了解行为背后的原因\n4. 使用积极的纪律策略\n5. 给予学生选择权\n6. 与家长合作沟通\n7. 必要时寻求专业支持'],
  ['如何建立良好的师生关系', '建立良好师生关系的方法：\n1. 尊重每个学生\n2. 积极倾听学生\n3. 公平公正对待\n4. 关心学生生活\n5. 及时反馈和鼓励\n6. 保持适当边界\n7. 做学生的榜样'],

  // 评价方法类（3个）
  ['如何进行有效的课堂评价', '有效课堂评价方法：\n1. 形成性评价\n2. 同伴互评\n3. 自我评价\n4. 表现性评价\n5. 档案袋评价\n6. 量规评价\n7. 观察记录'],
  ['如何使用量规进行评价', '量规使用指南：\n1. 明确评价标准\n2. 设计清晰的等级描述\n3. 提前与学生分享\n4. 学生参与制定\n5. 用于自评和互评\n6. 提供具体反馈\n7. 根据反馈改进'],
  ['如何进行同伴互评', '同伴互评的实施：\n1. 明确互评目的\n2. 提供评价标准\n3. 培训学生互评技巧\n4. 匿名互评减少偏见\n5. 给予具体反馈\n6. 反思互评过程\n7. 教师监督和指导'],

  // 学生发展类（4个）
  ['如何激发学生学习兴趣', '激发学生学习兴趣的方法：\n1. 联系生活实际\n2. 创设问题情境\n3. 多样化教学方法\n4. 给予自主选择权\n5. 及时正面反馈\n6. 使用故事和案例\n7. 设置适当挑战'],
  ['如何培养学生的批判性思维', '培养批判性思维的方法：\n1. 提出开放性问题\n2. 鼓励质疑和辩论\n3. 分析不同观点\n4. 教授逻辑推理\n5. 反思和元认知训练\n6. 使用思维工具\n7. 创设真实问题情境'],
  ['如何帮助学生设定学习目标', '帮助学生设定学习目标的方法：\n1. 使用SMART原则\n2. 目标要具体可测量\n3. 学生参与目标制定\n4. 分解大目标为小目标\n5. 定期检查进度\n6. 及时调整目标\n7. 庆祝达成目标'],
  ['如何进行学习策略指导', '学习策略指导方法：\n1. 教授时间管理技巧\n2. 使用记忆策略\n3. 教授阅读理解策略\n4. 培养笔记整理能力\n5. 教授问题解决策略\n6. 培养自我监控能力\n7. 鼓励反思和总结'],

  // 技术操作类（3个）
  ['如何使用互动白板', '互动白板使用指南：\n1. 熟悉基本操作\n2. 使用触控笔书写\n3. 插入多媒体资源\n4. 使用拖拽功能\n5. 保存和导出内容\n6. 使用批注功能\n7. 配合教学软件使用'],
  ['如何录制课程', '课程录制指南：\n1. 准备好录制设备\n2. 检查音频和视频\n3. 规划录制内容\n4. 使用录制软件\n5. 注意光线和背景\n6. 录制后检查质量\n7. 编辑和导出视频'],
  ['如何使用在线教学平台', '在线教学平台使用：\n1. 注册和登录\n2. 创建课程\n3. 上传教学资源\n4. 发布作业和测试\n5. 使用讨论区互动\n6. 查看学习数据\n7. 开展直播教学'],

  // 中高职专业知识库（18个专业大类）
  ...ALL_VOCATIONAL_PAIRS,

  // 重点扩展专业知识库（新能源汽车、烹饪、医疗护理、康养）
  ...SPECIALIZED_KNOWLEDGE_PAIRS
])

export function useQaEngine() {
  const modelStatus = ref('loading') // loading, ready, error
  const isProcessing = ref(false)
  const modelInfo = ref(null)
  const conversationHistory = ref([])
  const streamingText = ref('')
  const isStreaming = ref(false)
// 最近一次 query 的回答来源：kb（知识库）/ online（在线模型）/ model（本地模型）/ fallback（兜底文案）
const lastAnswerSource = ref('kb')

// ==================== 在线模型配置 ====================
const ONLINE_MODEL_STORAGE_KEY = 'qa-online-model-config'

const defaultOnlineConfig = {
  enabled: false,
  apiUrl: 'https://api.deepseek.com/v1',
  apiKey: '',
  modelName: 'deepseek-chat',
  temperature: 0.3
}

const onlineConfig = ref({ ...defaultOnlineConfig })
const onlineAvailable = ref(false)

const loadOnlineConfig = () => {
  try {
    const raw = localStorage.getItem(ONLINE_MODEL_STORAGE_KEY)
    if (raw) {
      const saved = JSON.parse(raw)
      onlineConfig.value = { ...defaultOnlineConfig, ...saved }
    }
  } catch (e) {
    console.warn('[QA Engine] 加载在线模型配置失败:', e)
  }
}

const saveOnlineConfig = (config) => {
  try {
    onlineConfig.value = { ...defaultOnlineConfig, ...config }
    localStorage.setItem(ONLINE_MODEL_STORAGE_KEY, JSON.stringify(onlineConfig.value))
  } catch (e) {
    console.warn('[QA Engine] 保存在线模型配置失败:', e)
  }
}

loadOnlineConfig()

// 检测网络是否可用（轻量探测，3秒超时）
const checkOnlineAvailability = async () => {
  if (!onlineConfig.value.enabled || !onlineConfig.value.apiKey) {
    onlineAvailable.value = false
    return false
  }
  try {
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 3000)
    const url = onlineConfig.value.apiUrl.replace(/\/+$/, '') + '/models'
    await fetch(url, {
      method: 'GET',
      headers: { 'Authorization': `Bearer ${onlineConfig.value.apiKey}` },
      signal: controller.signal
    })
    clearTimeout(timer)
    onlineAvailable.value = true
    return true
  } catch (e) {
    onlineAvailable.value = false
    return false
  }
}

// 在线模型调用（OpenAI 兼容格式）
const queryWithOnlineModel = async (question, onStreamUpdate = null) => {
  const cfg = onlineConfig.value
  const url = cfg.apiUrl.replace(/\/+$/, '') + '/chat/completions'

  const systemPrompt = '你是实训教学系统的AI教学助手，使用简体中文回答教师提出的教学相关问题。回答规则：1.必须使用简体中文；2.直接给出答案，先说结论再简要解释；3.语言简洁精炼；4.不寒暄不客套；5.只回答用户问的内容；6.不确定的知识明确说明，不编造。'

  const body = {
    model: cfg.modelName,
    messages: [
      { role: 'system', content: systemPrompt },
      { role: 'user', content: question }
    ],
    temperature: cfg.temperature,
    stream: !!onStreamUpdate
  }

  if (onStreamUpdate) {
    // 流式输出
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${cfg.apiKey}`
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(30000)
    })

    if (!response.ok) {
      throw new Error(`在线模型返回 HTTP ${response.status}`)
    }

    const reader = response.body.getReader()
    const decoder = new TextDecoder()
    let fullText = ''
    let buffer = ''

    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      buffer += decoder.decode(value, { stream: true })
      const lines = buffer.split('\n')
      buffer = lines.pop() || ''

      for (const line of lines) {
        const trimmed = line.trim()
        if (!trimmed || !trimmed.startsWith('data:')) continue
        const data = trimmed.slice(5).trim()
        if (data === '[DONE]') continue
        try {
          const parsed = JSON.parse(data)
          const delta = parsed.choices?.[0]?.delta?.content || ''
          fullText += delta
          if (onStreamUpdate) onStreamUpdate(fullText)
        } catch (e) {
          // 跳过非 JSON 行
        }
      }
    }
    return fullText
  } else {
    // 非流式
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${cfg.apiKey}`
      },
      body: JSON.stringify({ ...body, stream: false }),
      signal: AbortSignal.timeout(30000)
    })

    if (!response.ok) {
      const errText = await response.text().catch(() => '')
      throw new Error(`在线模型返回 HTTP ${response.status}: ${errText.slice(0, 100)}`)
    }

    const data = await response.json()
    return data.choices?.[0]?.message?.content || ''
  }
}

  const statusText = computed(() => {
    switch (modelStatus.value) {
      case 'loading': return '小模型加载中...'
      case 'ready': return 'AI 小模型就绪'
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
      console.log('[QA Engine] 尝试启动 TinyLlama 小模型...')

      // 调用 Tauri 命令加载小模型
      const result = await invoke('qa_load_model')

      if (result.success) {
        modelStatus.value = 'ready'
        modelInfo.value = {
          message: result.answer
        }
        console.log('[QA Engine] TinyLlama 小模型加载成功:', result.answer)

        return true
      }
      throw new Error(result.error || '模型加载失败')

    } catch (error) {
      console.warn('[QA Engine] 小模型加载失败，使用本地知识库:', error.message)
      modelStatus.value = 'error'
      return false
    }
  }

  // ==================== 本地知识库模糊匹配 ====================

// 去掉空白与常见中英文标点，提升中文匹配稳定性
const normalizeForMatch = (text) => String(text || '')
  .toLowerCase()
  .replace(/[\s\u3000，。！？、；：“”‘’"'（）()《》【】,.!?;:\-—\/]/g, '')

// 常见教学近义词：归一到同一写法，避免「课堂互动 / 课堂参与度」这类同义提问漏命中
const SYNONYM_GROUPS = [
  ['参与度', '互动性', '参与感', '课堂互动'],
  ['形成性评价', '过程性评价', '过程评价'],
  ['终结性评价', '总结性评价'],
  ['项目式学习', '项目化学习', 'pbl'],
  ['翻转课堂', '反转课堂'],
  ['分层教学', '差异化教学', '因材施教'],
  ['课堂管理', '课堂纪律', '课堂秩序'],
  ['学习兴趣', '学习动机', '求知欲'],
  ['提问技巧', '提问策略', '有效提问'],
  ['小组合作', '合作学习', '小组讨论'],
  ['教学反思', '课后反思'],
  ['核心素养', '核心能力'],
  ['课程标准', '教学大纲'],
  ['微课', '微课程'],
  ['慕课', 'mooc'],
  ['学情分析', '学生分析']
]

// 长词优先，避免短词先替换把长词拆碎
const SYNONYM_RULES = SYNONYM_GROUPS
  .flatMap((group) => {
    const canonical = group[0]
    return group.slice(1).map((term) => ({ term, canonical }))
  })
  .sort((a, b) => b.term.length - a.term.length)

const canonicalText = (text) => {
  let s = normalizeForMatch(text)
  for (const { term, canonical } of SYNONYM_RULES) {
    if (s.includes(term)) {
      s = s.split(term).join(canonical)
    }
  }
  return s
}

// 中文按双字（bigram）切分，比单字重叠更能区分相近问题
const toBigrams = (text) => {
  const set = new Set()
  if (!text) { return set }
  if (text.length <= 1) {
    set.add(text)
    return set
  }
  for (let i = 0; i < text.length - 1; i++) { set.add(text.slice(i, i + 2)) }
  return set
}

// 相似度：完全一致 1；包含关系 0.78~0.95；其余用 bigram 覆盖率 + Jaccard
const scoreWithBigrams = (q, qBigrams, k, kBigrams) => {
  if (!q || !k) { return 0 }
  if (q === k) { return 1 }
  if (k.includes(q) || q.includes(k)) {
    const ratio = Math.min(q.length, k.length) / Math.max(q.length, k.length)
    return 0.78 + 0.17 * ratio
  }
  if (!qBigrams.size || !kBigrams.size) { return 0 }
  let inter = 0
  for (const b of qBigrams) {
    if (kBigrams.has(b)) { inter++ }
  }
  // 提问通常比知识库标题长：先看"提问有多少被标题覆盖"，再看双向 Jaccard
  const coverage = inter / qBigrams.size
  const jaccard = inter / (qBigrams.size + kBigrams.size - inter)
  return 0.65 * coverage + 0.35 * jaccard
}

// ==================== 补充知识库（模型回答沉淀，本地存储） ====================
const SUPPLEMENTAL_KB_KEY = 'qa-supplemental-kb-v1'
const SUPPLEMENTAL_KB_LIMIT = 500

const readSupplementalKB = () => {
  try {
    const raw = localStorage.getItem(SUPPLEMENTAL_KB_KEY)
    if (!raw) { return [] }
    const arr = JSON.parse(raw)
    if (!Array.isArray(arr)) { return [] }
    return arr.filter((e) => e && String(e.question || '').trim() && String(e.answer || '').trim())
  } catch (e) {
    console.warn('[QA Engine] 读取补充知识库失败:', e)
    return []
  }
}

const supplementalEntries = ref(readSupplementalKB())

const toKnowledgeEntry = (question, answer) => {
  const q = String(question || '').trim()
  const normalized = normalizeForMatch(q)
  const canonical = canonicalText(q)
  return {
    question: q,
    answer: String(answer || ''),
    normalized,
    canonical,
    normalizedBigrams: toBigrams(normalized),
    canonicalBigrams: toBigrams(canonical)
  }
}

// 合并全部内置知识库条目（问题 → 答案），按问题去重
const KNOWLEDGE_ENTRIES = (() => {
  const merged = new Map()
  const pushAll = (map) => {
    if (!map || typeof map.entries !== 'function') { return }
    for (const [question, answer] of map.entries()) {
      const key = String(question || '').trim()
      if (!key || merged.has(key)) { continue }
      merged.set(key, String(answer ?? ''))
    }
  }
  pushAll(QA_PAIRS)
  pushAll(ALL_VOCATIONAL_PAIRS)
  pushAll(SPECIALIZED_KNOWLEDGE_PAIRS)
  return [...merged.entries()].map(([question, answer]) => toKnowledgeEntry(question, answer))
})()

const supplementalProcessed = computed(() =>
  supplementalEntries.value.map((e) => toKnowledgeEntry(e.question, e.answer))
)

const searchableEntries = computed(() => KNOWLEDGE_ENTRIES.concat(supplementalProcessed.value))

// 知识库条目总数（内置 + 补充）
const knowledgeCount = computed(() => searchableEntries.value.length)
const supplementalCount = computed(() => supplementalEntries.value.length)

const persistSupplementalKB = () => {
  try {
    localStorage.setItem(
      SUPPLEMENTAL_KB_KEY,
      JSON.stringify(supplementalEntries.value.slice(-SUPPLEMENTAL_KB_LIMIT))
    )
  } catch (e) {
    console.warn('[QA Engine] 保存补充知识库失败:', e)
  }
}

// 把模型回答沉淀为本地补充知识（重复问题不再添加）
const addSupplementalEntry = (question, answer) => {
  const q = String(question || '').trim()
  const a = String(answer || '').trim()
  if (!q || !a) { return false }

  const cq = canonicalText(q)
  const duplicated = searchableEntries.value.some((entry) => entry.canonical === cq)
  if (duplicated) { return false }

  supplementalEntries.value.push({ question: q, answer: a, createdAt: Date.now() })
  persistSupplementalKB()
  console.log('[QA Engine] 已写入补充知识库:', q)
  return true
}

// 删除一条补充知识（供后续管理入口使用）
const removeSupplementalEntry = (question) => {
  const cq = canonicalText(question)
  const next = supplementalEntries.value.filter((e) => canonicalText(e.question) !== cq)
  if (next.length === supplementalEntries.value.length) { return false }
  supplementalEntries.value = next
  persistSupplementalKB()
  return true
}

// 模糊匹配：返回按匹配度降序的候选（默认前 5 条，score 低于 0.32 的不返回）
const searchKnowledge = (question, limit = 5) => {
  const normalizedQuery = normalizeForMatch(question)
  if (!normalizedQuery) { return [] }
  const canonicalQuery = canonicalText(question)
  const normalizedBigrams = toBigrams(normalizedQuery)
  const canonicalBigrams = toBigrams(canonicalQuery)

  const scored = []
  for (const entry of searchableEntries.value) {
    // 原文与同义词归一化各算一次，取较高分
    const score = Math.max(
      scoreWithBigrams(normalizedQuery, normalizedBigrams, entry.normalized, entry.normalizedBigrams),
      scoreWithBigrams(canonicalQuery, canonicalBigrams, entry.canonical, entry.canonicalBigrams)
    )
    if (score >= 0.32) {
      scored.push({ question: entry.question, answer: entry.answer, score })
    }
  }
  scored.sort((a, b) => b.score - a.score)
  return scored.slice(0, limit)
}

// 单条最佳命中（>= 0.5 才认为可信）
const findSimilarQuestion = (question) => {
  const [best] = searchKnowledge(question, 1)
  return best && best.score >= 0.5 ? best.answer : null
}

  const query = async (question, onStreamUpdate = null) => {
    if (!question || !question.trim()) {
      return '请输入您的问题'
    }

    isProcessing.value = true
    streamingText.value = ''

    try {
      // 1. 知识库优先：命中（相似度 >= 0.5）直接返回本地答案
      const kbAnswer = findSimilarQuestion(question)
      if (kbAnswer) {
        lastAnswerSource.value = 'kb'
        return kbAnswer
      }

      // 2. 知识库未命中 → 尝试在线模型（联网+启用+有Key）
      if (onlineConfig.value.enabled && onlineConfig.value.apiKey) {
        try {
          const onlineAnswer = await queryWithOnlineModel(question, onStreamUpdate)
          if (onlineAnswer && onlineAnswer.trim()) {
            lastAnswerSource.value = 'online'
            // 将在线模型回答沉淀到补充知识库
            addSupplementalEntry(question, onlineAnswer)
            return onlineAnswer
          }
        } catch (onlineError) {
          console.warn('[QA Engine] 在线模型调用失败，回退本地:', onlineError.message)
        }
      }

      // 3. 在线模型不可用 → 尝试本地模型
      if (modelStatus.value === 'ready') {
        return await queryWithModel(question, onStreamUpdate)
      }

      // 4. 全部不可用 → 兜底引导
      lastAnswerSource.value = 'fallback'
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
      // 调用 Tauri 命令进行小模型推理
      const result = await invoke('qa_query', {
        request: { question }
      })

      if (result.success && result.answer) {
        lastAnswerSource.value = 'model'
        return result.answer
      }

      // 如果模型推理失败，回退到本地知识库
      lastAnswerSource.value = 'fallback'
      const answer = findSimilarQuestion(question)
      return answer || '知识库暂未收录这个问题，AI 也未能给出可靠回答。可以换个问法，或把标准答案补充到知识库后再问我。'

    } catch (error) {
      console.error('[QA Engine] 小模型推理失败:', error)
      lastAnswerSource.value = 'fallback'
      return findSimilarQuestion(question) || '抱歉，处理您的问题时出现错误。请稍后重试。'
    }
  }

  // 清空对话历史
  const clearHistory = async () => {
    conversationHistory.value = []
    console.log('[QA Engine] 对话历史已清空')
  }

  // 组件挂载时立即建立流式事件监听（原先只定义未调用，导致 Rust 的
  // qa-stream-token / qa-stream-done 事件无人接收，流式输出失效）
  onMounted(() => {
    void setupStreamListeners()
  })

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
    clearHistory,
    searchKnowledge,
    knowledgeCount,
    supplementalCount,
    addSupplementalEntry,
    removeSupplementalEntry,
    lastAnswerSource,
    onlineConfig,
    onlineAvailable,
    saveOnlineConfig,
    checkOnlineAvailability
  }
}
