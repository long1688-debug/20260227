// 语音识别和字幕生成服务

import { LocalSubtitleGenerator } from './offlineSpeechRecognition';

/**
 * 增强版语音识别服务类
 * 支持更多配置选项和优化
 */
export class SpeechRecognitionService {
  constructor(options = {}) {
    this.recognition = null;
    this.isRecognizing = false;
    this.onResult = options.onResult || (() => { });
    this.onError = options.onError || (() => { });
    this.onEnd = options.onEnd || (() => { });
    this.lang = options.lang || 'zh-CN';
    this.continuous = options.continuous !== false;
    this.interimResults = options.interimResults !== false;
    this.maxAlternatives = options.maxAlternatives || 1;
    this.useLegacyMode = options.useLegacyMode || false; // 使用旧版模式以提高兼容性

    this.init();
  }

  init() {
    if ('webkitSpeechRecognition' in window || 'SpeechRecognition' in window) {
      const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;
      this.recognition = new SpeechRecognition();
      this.recognition.continuous = this.continuous;
      this.recognition.interimResults = this.interimResults;
      this.recognition.lang = this.lang;
      this.recognition.maxAlternatives = this.maxAlternatives;

      this.setupEventListeners();
    } else {
      console.warn('浏览器不支持语音识别');
    }
  }

  setupEventListeners() {
    if (!this.recognition) {return;}

    this.recognition.onresult = (event) => {
      let interimTranscript = '';
      let finalTranscript = '';
      let confidence = 0;

      for (let i = event.resultIndex; i < event.results.length; i++) {
        const result = event.results[i];
        const transcript = result[0].transcript;

        // 获取置信度（0-1之间）
        if (result[0].confidence) {
          confidence = result[0].confidence;
        }

        if (result.isFinal) {
          finalTranscript += transcript;
        } else {
          interimTranscript += transcript;
        }
      }

      this.onResult({
        final: finalTranscript,
        interim: interimTranscript,
        isFinal: !!finalTranscript,
        confidence: confidence // 添加置信度信息
      });
    };

    this.recognition.onerror = (event) => {
      console.error('语音识别错误:', event.error);
      this.onError({
        error: event.error,
        message: this.getErrorMessage(event.error)
      });
    };

    this.recognition.onstart = () => {
      console.log('[语音识别] 识别已开始');
    };

    this.recognition.onspeechstart = () => {
      console.log('[语音识别] 检测到语音开始');
    };

    this.recognition.onspeechend = () => {
      console.log('[语音识别] 检测到语音结束');
    };

    this.recognition.onend = () => {
      console.log('[语音识别] 识别已结束');
      if (this.isRecognizing) {
        // 如果仍在识别状态，重新启动
        try {
          this.recognition.start();
          console.log('[语音识别] 自动重启识别');
        } catch (error) {
          console.warn('[语音识别] 重启识别失败:', error);
        }
      }
      this.onEnd();
    };
  }

  getErrorMessage(error) {
    const errorMessages = {
      'no-speech': '未检测到语音，请检查麦克风连接和音量',
      'audio-capture': '无法捕获音频，请检查麦克风权限',
      'not-allowed': '麦克风权限被拒绝，请在浏览器设置中允许麦克风访问',
      'network': '网络错误，请检查网络连接',
      'aborted': '识别已中止',
      'not-allowed': '麦克风权限被拒绝'
    };
    return errorMessages[error] || `未知错误: ${error}`;
  }

  start() {
    if (!this.recognition) {
      throw new Error('浏览器不支持语音识别');
    }

    if (this.isRecognizing) {
      return false;
    }

    try {
      this.recognition.start();
      this.isRecognizing = true;
      console.log('[语音识别] 启动成功');
      return true;
    } catch (error) {
      console.error('[语音识别] 启动失败:', error);
      return false;
    }
  }

  stop() {
    if (!this.recognition || !this.isRecognizing) {
      return false;
    }

    try {
      this.recognition.stop();
      this.isRecognizing = false;
      console.log('[语音识别] 已停止');
      return true;
    } catch (error) {
      console.error('[语音识别] 停止失败:', error);
      return false;
    }
  }

  setLanguage(lang) {
    this.lang = lang;
    if (this.recognition) {
      this.recognition.lang = lang;
      console.log(`[语音识别] 语言已切换为: ${lang}`);
    }
  }

  destroy() {
    this.stop();
    this.recognition = null;
    console.log('[语音识别] 服务已销毁');
  }
}

/**
 * 字幕管理服务类
 */
export class SubtitleService {
  constructor() {
    this.subtitles = [];
    this.currentTime = 0;
    this.listeners = [];
  }

  addSubtitle(subtitle) {
    const newSubtitle = {
      id: Date.now(),
      startTime: subtitle.startTime || this.formatTime(this.currentTime),
      endTime: subtitle.endTime || this.formatTime(this.currentTime + 5),
      text: subtitle.text || '',
      ...subtitle
    };
    this.subtitles.push(newSubtitle);
    this.notifyListeners('add', newSubtitle);
    return newSubtitle;
  }

  updateSubtitle(id, updates) {
    const index = this.subtitles.findIndex(s => s.id === id);
    if (index > -1) {
      this.subtitles[index] = { ...this.subtitles[index], ...updates };
      this.notifyListeners('update', this.subtitles[index]);
    }
  }

  removeSubtitle(id) {
    const index = this.subtitles.findIndex(s => s.id === id);
    if (index > -1) {
      const removed = this.subtitles.splice(index, 1)[0];
      this.notifyListeners('remove', removed);
    }
  }

  getSubtitleAtTime(time) {
    return this.subtitles.find(subtitle => {
      return time >= this.parseTime(subtitle.startTime) && time <= this.parseTime(subtitle.endTime);
    });
  }

  getAllSubtitles() {
    return [...this.subtitles];
  }

  clearSubtitles() {
    this.subtitles = [];
    this.notifyListeners('clear', null);
  }

  exportSRT() {
    let srtContent = '';
    this.subtitles.forEach((subtitle, index) => {
      srtContent += `${index + 1}\n`;
      srtContent += `${subtitle.startTime} --> ${subtitle.endTime}\n`;
      srtContent += `${subtitle.text}\n\n`;
    });
    return srtContent;
  }

  importSRT(srtContent) {
    this.subtitles = [];
    const lines = srtContent.split('\n');
    let currentSubtitle = null;
    let index = 1;

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i].trim();

      if (line === String(index)) {
        // 序号行
        if (currentSubtitle) {
          this.subtitles.push(currentSubtitle);
        }
        currentSubtitle = { id: Date.now() + index, startTime: '', endTime: '', text: '' };
        index++;
      } else if (line.includes('-->')) {
        // 时间行
        const times = line.split('-->');
        if (times.length === 2 && currentSubtitle) {
          currentSubtitle.startTime = times[0].trim();
          currentSubtitle.endTime = times[1].trim();
        }
      } else if (line && currentSubtitle) {
        // 文本行
        currentSubtitle.text += (currentSubtitle.text ? '\n' : '') + line;
      }
    }

    if (currentSubtitle) {
      this.subtitles.push(currentSubtitle);
    }

    return this.subtitles;
  }

  exportVTT() {
    let vttContent = 'WEBVTT\n\n';
    this.subtitles.forEach((subtitle) => {
      vttContent += `${subtitle.startTime} --> ${subtitle.endTime}\n`;
      vttContent += `${subtitle.text}\n\n`;
    });
    return vttContent;
  }

  importVTT(vttContent) {
    // VTT 格式与 SRT 类似，但时间格式不同
    this.importSRT(vttContent.replace('WEBVTT\n\n', ''));
    return this.subtitles;
  }

  saveToStorage(key) {
    const data = JSON.stringify(this.subtitles);
    localStorage.setItem(key, data);
  }

  loadFromStorage(key) {
    const data = localStorage.getItem(key);
    if (data) {
      try {
        this.subtitles = JSON.parse(data);
        return this.subtitles;
      } catch (error) {
        console.error('加载字幕失败:', error);
      }
    }
    return [];
  }

  formatTime(seconds) {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);
    const milliseconds = Math.floor((seconds % 1) * 1000);

    return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')},${String(milliseconds).padStart(3, '0')}`;
  }

  parseTime(timeString) {
    // 解析时间字符串为秒
    const parts = timeString.replace(',', '.').split(':');
    const hours = parseInt(parts[0]) || 0;
    const minutes = parseInt(parts[1]) || 0;
    const seconds = parseFloat(parts[2]) || 0;

    return hours * 3600 + minutes * 60 + seconds;
  }

  addListener(callback) {
    this.listeners.push(callback);
  }

  removeListener(callback) {
    const index = this.listeners.indexOf(callback);
    if (index > -1) {
      this.listeners.splice(index, 1);
    }
  }

  notifyListeners(event, data) {
    this.listeners.forEach(callback => {
      callback(event, data);
    });
  }

  mergeAdjacentSubtitles(gapThreshold = 1) {
    const merged = [];
    let previous = null;

    for (const subtitle of this.subtitles) {
      if (previous) {
        const prevEnd = this.parseTime(previous.endTime);
        const currStart = this.parseTime(subtitle.startTime);

        if (currStart - prevEnd <= gapThreshold) {
          // 合并字幕
          previous.endTime = subtitle.endTime;
          previous.text += ' ' + subtitle.text;
          continue;
        }
      }

      merged.push(subtitle);
      previous = subtitle;
    }

    this.subtitles = merged;
    this.notifyListeners('merge', null);
    return this.subtitles;
  }

  splitLongSubtitles(maxLength = 50) {
    const split = [];

    for (const subtitle of this.subtitles) {
      const text = subtitle.text.trim();
      if (text.length <= maxLength) {
        split.push(subtitle);
        continue;
      }

      // 拆分长字幕
      const words = text.split('');
      const middle = Math.ceil(words.length / 2);
      const firstHalf = words.slice(0, middle).join('');
      const secondHalf = words.slice(middle).join('');

      const startTime = this.parseTime(subtitle.startTime);
      const endTime = this.parseTime(subtitle.endTime);
      const duration = (endTime - startTime) / 2;

      split.push({
        ...subtitle,
        id: subtitle.id + '_1',
        text: firstHalf,
        endTime: this.formatTime(startTime + duration)
      });

      split.push({
        ...subtitle,
        id: subtitle.id + '_2',
        text: secondHalf,
        startTime: this.formatTime(startTime + duration)
      });
    }

    this.subtitles = split;
    this.notifyListeners('split', null);
    return this.subtitles;
  }
}

/**
 * 字幕生成器 - 基于离线 Whisper 语音识别
 * 委托 LocalSubtitleGenerator 完成真实的音频转写，不生成任何模拟字幕
 */
export class SubtitleGenerator {
  constructor() {
    this.isGenerating = false;
    this.progress = 0;
    this.progressCallback = null;
  }

  /**
   * 从音频文件生成字幕
   * @param {File|Blob} audioFile - 音频文件
   * @param {Object} options - 选项 { onProgress? }
   * @returns {Promise<Array>} 字幕数组（startTime/endTime/text）
   */
  async generateFromAudio(audioFile, options = {}) {
    if (this.isGenerating) {
      throw new Error('正在生成中');
    }

    this.isGenerating = true;
    this.progress = 0;

    try {
      const generator = new LocalSubtitleGenerator({
        onProgress: (progressInfo) => {
          // progressInfo 可能是 { progress, message } 或数值
          if (typeof progressInfo === 'number') {
            this.progress = progressInfo;
          } else if (progressInfo && typeof progressInfo.progress === 'number') {
            this.progress = progressInfo.progress;
          }
          this.updateProgress();
          if (options.onProgress) {
            options.onProgress(this.progress);
          }
        }
      });

      // 调用真实的 Whisper 转写，返回 segments: [{ start, end, text }]
      const segments = await generator.generateFromFile(audioFile);

      // 转换为字幕格式（startTime/endTime 为 SRT 时间字符串）
      const subtitles = (segments || []).map((seg, index) => ({
        id: Date.now() + index,
        startTime: this.formatSeconds(seg.start || 0),
        endTime: this.formatSeconds(seg.end || (seg.start || 0) + 3),
        text: (seg.text || '').trim()
      }));

      this.progress = 100;
      this.updateProgress();
      return subtitles;
    } catch (error) {
      console.error('[SubtitleGenerator] Whisper 转写失败:', error);
      // 模型不可用或转写失败时返回空数组，不注入模拟字幕
      return [];
    } finally {
      this.isGenerating = false;
      this.progress = 0;
    }
  }

  formatSeconds(seconds) {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);
    const milliseconds = Math.floor((seconds % 1) * 1000);

    return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')},${String(milliseconds).padStart(3, '0')}`;
  }

  onProgress(callback) {
    this.progressCallback = callback;
  }

  updateProgress() {
    if (this.progressCallback) {
      this.progressCallback(this.progress);
    }
  }
}

// 导出单例实例
export const speechRecognition = new SpeechRecognitionService();
export const subtitleService = new SubtitleService();
export const subtitleGenerator = new SubtitleGenerator();
