import { defineStore } from 'pinia'
import { readFile, writeFile, mkdir } from '@tauri-apps/plugin-fs'
import { appDataDir, join } from '@tauri-apps/api/path'

// ============ 本地字幕文件存储辅助函数 ============

/**
 * 获取字幕数据文件路径（${appDataDir}/data/subtitles.json）
 * 同时确保 data 目录存在
 */
async function getSubtitlesFilePath() {
  const baseDir = await appDataDir()
  const dataDir = await join(baseDir, 'data')
  // 确保目录存在（已存在时忽略错误）
  await mkdir(dataDir, { recursive: true }).catch(() => { })
  return await join(dataDir, 'subtitles.json')
}

/**
 * 读取本地字幕数据（文件不存在或解析失败时返回空数组）
 */
async function readAllSubtitles() {
  try {
    const filePath = await getSubtitlesFilePath()
    const bytes = await readFile(filePath)
    const text = new TextDecoder().decode(bytes)
    const data = JSON.parse(text)
    return Array.isArray(data) ? data : []
  } catch (error) {
    // 文件不存在或解析失败，返回空数组
    return []
  }
}

/**
 * 写入本地字幕数据
 */
async function writeAllSubtitles(subtitles) {
  const filePath = await getSubtitlesFilePath()
  const text = JSON.stringify(subtitles, null, 2)
  await writeFile(filePath, new TextEncoder().encode(text))
}

export const useSubtitleStore = defineStore('subtitle', {
  state: () => ({
    subtitles: [],
    currentSubtitle: '',
    isGenerating: false,
    videoId: null,
    // 控制字幕显示
    showSubtitles: true,
    // 实时字幕相关状态
    isRealtimeSubtitleEnabled: false,
    realtimeSubtitleText: '',
    // 实时字幕译文（由本地大模型翻译得到）
    realtimeTranslatedText: '',
    // 翻译开关与目标语言
    translationEnabled: false,
    targetLanguage: '英语',
    // 是否显示原文（关闭后仅显示译文）
    showOriginalText: true
  }),

  getters: {
    hasSubtitles: (state) => state.subtitles.length > 0,
    subtitleCount: (state) => state.subtitles.length,
    // 当前应展示的原文字幕
    displayOriginal: (state) => {
      if (state.isRealtimeSubtitleEnabled && state.realtimeSubtitleText) {
        return state.realtimeSubtitleText
      }
      return state.currentSubtitle
    },
    // 当前应展示的译文字幕（仅翻译开关打开时有效）
    displayTranslated: (state) => {
      if (!state.translationEnabled) { return '' }
      return state.realtimeTranslatedText
    },
    // 是否只显示译文
    onlyTranslation: (state) => state.translationEnabled && !state.showOriginalText,
    // 是否有可显示的字幕内容
    hasDisplayText: (state) => {
      const original = state.isRealtimeSubtitleEnabled && state.realtimeSubtitleText
        ? state.realtimeSubtitleText
        : state.currentSubtitle
      if (state.translationEnabled && !state.showOriginalText) {
        return !!(state.realtimeTranslatedText || original)
      }
      return !!original
    }
  },

  actions: {
    addSubtitle(subtitle) {
      this.subtitles.push(subtitle)
    },

    clearSubtitles() {
      this.subtitles = []
      this.currentSubtitle = ''
    },

    setCurrentSubtitle(text) {
      this.currentSubtitle = text
    },

    // 实时字幕相关动作
    toggleSubtitles() {
      this.showSubtitles = !this.showSubtitles;
    },

    updateCurrentSubtitle(text) {
      this.currentSubtitle = text;
    },

    /**
     * 设置实时字幕原文（语音识别结果）
     * 双语模式下原文变化即清空旧译文，避免译文与原文错位；
     * 仅显示译文模式下保留上一句译文，避免字幕闪断
     */
    setRealtimeSubtitle(text) {
      const next = text || ''
      if (next !== this.realtimeSubtitleText && this.showOriginalText) {
        this.realtimeTranslatedText = ''
      }
      this.realtimeSubtitleText = next
    },

    /**
     * 设置实时字幕译文
     */
    setRealtimeTranslation(text) {
      this.realtimeTranslatedText = text || ''
    },

    /**
     * 清空实时字幕（原文 + 译文）
     */
    clearRealtimeSubtitle() {
      this.realtimeSubtitleText = ''
      this.realtimeTranslatedText = ''
    },

    /**
     * 开启/关闭字幕翻译
     */
    setTranslationEnabled(enabled) {
      this.translationEnabled = !!enabled
      if (!this.translationEnabled) {
        this.realtimeTranslatedText = ''
      }
    },

    /**
     * 设置翻译目标语言
     */
    setTargetLanguage(lang) {
      if (!lang) { return }
      if (lang !== this.targetLanguage) {
        this.targetLanguage = lang
        this.realtimeTranslatedText = ''
      }
    },

    /**
     * 设置是否显示原文（关闭后仅显示译文）
     */
    setShowOriginalText(show) {
      this.showOriginalText = !!show
    },

    syncSubtitle(currentTime) {
      const subtitle = this.subtitles.find(sub => {
        const startTime = this.parseTime(sub.startTime)
        const endTime = this.parseTime(sub.endTime)
        return currentTime >= startTime && currentTime <= endTime
      })
      this.currentSubtitle = subtitle?.text || ''
    },

    parseTime(timeStr) {
      const [hours, minutes, seconds] = timeStr.split(':').map(Number)
      return hours * 3600 + minutes * 60 + seconds
    },

    exportSubtitles(format = 'srt') {
      if (format === 'srt') {
        return this.subtitles.map((sub, index) => {
          return `${index + 1}\n${sub.startTime} --> ${sub.endTime}\n${sub.text}\n`
        }).join('\n')
      }
      return ''
    },

    // ============ 本地文件存储方法 ============

    /**
     * 从本地文件加载字幕
     */
    async fetchSubtitles(videoId) {
      try {
        console.log('[SubtitleStore] 从本地加载字幕:', videoId)
        this.videoId = videoId
        const all = await readAllSubtitles()
        this.subtitles = all.filter(s => s.videoId === videoId)
        console.log(`[SubtitleStore] 加载了 ${this.subtitles.length} 条字幕`)
      } catch (error) {
        console.warn('[SubtitleStore] 加载字幕失败:', error)
      }
    },

    /**
     * 保存字幕到本地文件
     */
    async saveSubtitles(subtitleData) {
      try {
        console.log('[SubtitleStore] 保存字幕到本地文件')
        const all = await readAllSubtitles()
        // 确保字幕有 id 和 videoId
        const newSubtitle = {
          id: subtitleData.id || Date.now(),
          videoId: subtitleData.videoId || this.videoId,
          ...subtitleData
        }
        all.push(newSubtitle)
        await writeAllSubtitles(all)
        console.log('[SubtitleStore] 字幕保存成功')
      } catch (error) {
        console.error('[SubtitleStore] 保存字幕失败:', error)
        throw error
      }
    },

    /**
     * 更新字幕
     */
    async updateSubtitle(subtitleId, subtitleData) {
      try {
        console.log('[SubtitleStore] 更新字幕:', subtitleId)
        const all = await readAllSubtitles()
        const index = all.findIndex(s => s.id === subtitleId)
        if (index !== -1) {
          all[index] = { ...all[index], ...subtitleData }
          await writeAllSubtitles(all)
        }

        // 更新本地状态
        const localIndex = this.subtitles.findIndex(s => s.id === subtitleId)
        if (localIndex !== -1) {
          this.subtitles[localIndex] = { ...this.subtitles[localIndex], ...subtitleData }
        }

        console.log('[SubtitleStore] 字幕更新成功')
      } catch (error) {
        console.error('[SubtitleStore] 更新字幕失败:', error)
        throw error
      }
    },

    /**
     * 删除字幕
     */
    async deleteSubtitle(subtitleId) {
      try {
        console.log('[SubtitleStore] 删除字幕:', subtitleId)
        const all = await readAllSubtitles()
        const filtered = all.filter(s => s.id !== subtitleId)
        await writeAllSubtitles(filtered)

        // 更新本地状态
        this.subtitles = this.subtitles.filter(s => s.id !== subtitleId)

        console.log('[SubtitleStore] 字幕删除成功')
      } catch (error) {
        console.error('[SubtitleStore] 删除字幕失败:', error)
        throw error
      }
    },

    /**
     * 导出字幕
     */
    async exportSubtitlesFromApi(videoId, format = 'srt') {
      try {
        console.log('[SubtitleStore] 从本地导出字幕:', videoId)
        const all = await readAllSubtitles()
        const subs = all.filter(s => s.videoId === videoId)
        if (format === 'srt') {
          return subs.map((sub, index) => {
            return `${index + 1}\n${sub.startTime} --> ${sub.endTime}\n${sub.text}\n`
          }).join('\n')
        }
        return ''
      } catch (error) {
        console.error('[SubtitleStore] 导出字幕失败:', error)
        throw error
      }
    },

    /**
     * 加载全部字幕（字幕管理用）
     */
    async fetchAllSubtitles() {
      try {
        const all = await readAllSubtitles()
        this.subtitles = all
        console.log(`[SubtitleStore] 加载了全部 ${all.length} 条字幕`)
        return all
      } catch (error) {
        console.warn('[SubtitleStore] 加载全部字幕失败:', error)
        this.subtitles = []
        return []
      }
    },

    /**
     * 清空全部字幕（本地文件 + 内存）
     */
    async clearAllSubtitles() {
      try {
        await writeAllSubtitles([])
        this.subtitles = []
        this.currentSubtitle = ''
        console.log('[SubtitleStore] 已清空全部字幕')
      } catch (error) {
        console.error('[SubtitleStore] 清空字幕失败:', error)
        throw error
      }
    },

    /**
     * 搜索字幕（按关键词 + 日期范围）
     */
    async searchSubtitles(keyword = '', startDate = '', endDate = '') {
      try {
        const all = await readAllSubtitles()
        let results = all

        if (keyword) {
          const lower = keyword.toLowerCase()
          results = results.filter(s =>
            (s.text && s.text.toLowerCase().includes(lower)) ||
            (s.videoId && String(s.videoId).toLowerCase().includes(lower))
          )
        }

        if (startDate) {
          const startTs = new Date(startDate + 'T00:00:00').getTime()
          results = results.filter(s => {
            const ts = s.timestamp || (s.createdAt ? new Date(s.createdAt).getTime() : 0)
            return ts >= startTs
          })
        }

        if (endDate) {
          const endTs = new Date(endDate + 'T23:59:59').getTime()
          results = results.filter(s => {
            const ts = s.timestamp || (s.createdAt ? new Date(s.createdAt).getTime() : 0)
            return ts <= endTs
          })
        }

        this.subtitles = results
        console.log(`[SubtitleStore] 搜索到 ${results.length} 条字幕`)
        return results
      } catch (error) {
        console.error('[SubtitleStore] 搜索字幕失败:', error)
        this.subtitles = []
        return []
      }
    },

    /**
     * 导出全部字幕为指定格式
     */
    async exportAllSubtitles(format = 'srt') {
      try {
        const all = await readAllSubtitles()
        if (format === 'srt') {
          return all.map((sub, index) => {
            return `${index + 1}\n${sub.startTime} --> ${sub.endTime}\n${sub.text}\n`
          }).join('\n')
        }
        if (format === 'txt') {
          return all.map(sub => sub.text || '').join('\n')
        }
        if (format === 'json') {
          return JSON.stringify(all, null, 2)
        }
        return ''
      } catch (error) {
        console.error('[SubtitleStore] 导出全部字幕失败:', error)
        throw error
      }
    }
  }
})
