/**
 * 语音助手 Composable
 * 基于 Whisper 实时识别 + 唤醒词检测 + 命令匹配 + 事件分发
 *
 * 工作流程：
 * 1. 启动监听 → 初始化 Whisper + 音频捕获 + 监听 speech_result 事件
 * 2. 收到识别文本 → 检测是否包含唤醒词
 * 3. 包含唤醒词 → 播报 TTS "我在，请说命令" → 进入 10 秒命令等待模式
 * 4. 命令等待模式下识别到命令 → 模糊匹配 9 个命令
 * 5. 匹配成功 → dispatch 对应 voice-xxx 事件（TeacherWindow 已监听）+ TTS 反馈
 * 6. 每次执行命令后自动关闭命令模式，下次必须重新说唤醒词
 * 7. 记录到 recentCommands
 *
 * 🎯 全局单例模式
 */

import { ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { resolveModelType } from '@/utils/whisperModelManager';

// ===== 命令定义 =====
// phrase: 主触发词；aliases: 别名列表；event: 分发给 TeacherWindow 的事件名；
// feedback: TTS 反馈文本
// 命令列表（phrase: 主触发词；aliases: 别名列表；event: 分发给 TeacherWindow 的事件名）
// 别名按用户提供的语音识别容错写法配置
const COMMAND_LIST = [
  {
    id: 'start-stream',
    phrase: '开始直播',
    aliases: ['开播', '启动直播', '开始推流', '开始直', '开始播', '开直播'],
    event: 'voice-start-stream',
    feedback: '直播已开始'
  },
  {
    id: 'stop-stream',
    phrase: '停止直播',
    aliases: ['结束直播', '停止推流', '关掉直播', '停止直', '停止播', '关直播'],
    event: 'voice-stop-stream',
    feedback: '直播已停止'
  },
  {
    id: 'start-recording',
    phrase: '开始录制',
    aliases: ['启动录制', '开始录像', '录制', '开始录'],
    event: 'voice-start-recording',
    feedback: '录制已开始'
  },
  {
    id: 'pause-recording',
    phrase: '暂停录制',
    aliases: ['暂停录像', '先暂停', '暂停录'],
    event: 'voice-pause-recording',
    feedback: '录制已暂停'
  },
  {
    id: 'stop-recording',
    phrase: '停止录制',
    aliases: ['结束录制', '停止录像', '结束录像', '停止录', '停止一键', '停止一'],
    event: 'voice-stop-recording',
    feedback: '录制已停止'
  },
  {
    id: 'next-layout',
    phrase: '切换场景布局',
    aliases: ['切换下一个场景', '切换场景', '下一个场景', '切换布局', '下一个布局', '换场景', '切换场', '切换布'],
    event: 'voice-next-layout',
    feedback: '场景已切换'
  },
  {
    id: 'show-desktop',
    phrase: '展示桌面',
    aliases: ['显示桌面', '共享桌面', '共享屏幕', '屏幕共享', '投屏', '展示桌'],
    event: 'voice-show-desktop',
    feedback: '正在展示桌面'
  },
  {
    id: 'return-teaching',
    phrase: '返回示教',
    aliases: ['回到示教', '示教模式', '返回教学', '回到睡教', '回到示', '回到睡'],
    event: 'voice-return-teaching',
    feedback: '已返回示教模式'
  },
  {
    id: 'quick-record',
    phrase: '一键录制',
    aliases: ['快速录制', '快录', '赶紧录', '一键录'],
    event: 'voice-quick-record',
    feedback: '快速录制已启动'
  },
  {
    id: 'remote-shutdown',
    phrase: '远程关机',
    aliases: ['远程关'],
    event: 'voice-remote-shutdown',
    feedback: '正在远程关机'
  },
  {
    id: 'remote-reboot',
    phrase: '远程重启',
    aliases: ['远程重'],
    event: 'voice-remote-reboot',
    feedback: '正在远程重启'
  },
  {
    id: 'add-annotation-marker',
    phrase: '打点标记',
    aliases: ['打点标', '打点记'],
    event: 'voice-add-annotation-marker',
    feedback: '已添加打点标记'
  }
];

// ===== 全局单例状态 =====
const isListening = ref(false);
const isInitializing = ref(false);
const wakeWord = ref(localStorage.getItem('voiceWakeWord') || '小助手');
const recentCommands = ref([]);
const lastCommand = ref(null);
const lastRecognizedText = ref('');
const recognizeCount = ref(0);
const audioActivity = ref(0); // 音频电平 0-1
const audioDataCount = ref(0); // 收到的音频数据包数
const assistantStatus = ref('空闲'); // 空闲 | 监听中 | 已唤醒 | 执行中 | 等待命令
const wakeWordDetected = ref(false); // 是否检测到唤醒词
const awaitingCommand = ref(false); // 是否正在等待命令输入
const micStatus = ref('未知'); // 麦克风状态：未知 | 正常 | 音量过低 | 无信号
let wakeWordDetectTimer = null; // 唤醒词检测状态清除定时器
let commandModeTimer = null; // 命令模式超时定时器
const COMMAND_MODE_TIMEOUT = 10000; // 命令模式超时时间：10秒
let micCheckTimer = null; // 麦克风检查定时器
let lastAudioLevel = 0; // 上次音频电平
let lowLevelCount = 0; // 连续低电平计数

let speechResultListener = null;
let subtitleResultListener = null;
let audioDataListener = null;
const audioActivityTimer = null;
let whisperInitialized = false;
const MAX_RECENT = 30;

// ===== TTS 反馈 =====
async function speakFeedback(text) {
  let rate = 1.0;
  let volume = 1.0;
  let pitch = 1.0;
  let voice = null;
  let enabled = true;

  try {
    const saved = localStorage.getItem('tts-settings');
    if (saved) {
      const s = JSON.parse(saved);
      if (s.enabled === false) { enabled = false; }
      if (typeof s.rate === 'number') { rate = s.rate; }
      if (typeof s.volume === 'number') { volume = s.volume; }
      if (typeof s.pitch === 'number') { pitch = s.pitch; }
      if (s.voice) { voice = s.voice; }
    }
  } catch (e) { /* 配置读取失败时使用默认值 */ }

  if (!enabled) {
    console.log('[语音助手] 语音播报已关闭，跳过 TTS 反馈');
    return;
  }

  try {
    await invoke('tts_speak', { text, rate, volume, pitch, voice });
  } catch (e) {
    console.warn('[语音助手] TTS 反馈失败:', e);
  }
}

// ===== 通用模糊匹配 =====
/**
 * 通用模糊文本匹配（适应各地口音）
 * 策略优先级：
 *   1. 精确包含
 *   2. 编辑距离容忍（滑动窗口，容忍度按 pattern 长度 25% 计算，最少 1 字）
 *   3. 字符集匹配（pattern 90% 的字在 text 中出现）
 *   4. 核心字连续匹配（pattern 一半字在 text 中连续出现）
 * @param {string} text 识别文本
 * @param {string} pattern 目标词（唤醒词/命令词）
 * @returns {boolean}
 */
function fuzzyMatch(text, pattern) {
  if (!text || !pattern) {return false;}
  const t = text.replace(/[\s，。、！？,.!?]/g, '');
  const p = pattern.replace(/[\s，。、！？,.!?]/g, '');
  if (!t || !p) {return false;}

  // 1. 精确包含
  if (t.includes(p)) {return true;}

  const tLen = t.length;
  const pLen = p.length;
  // 容忍度：短词（<=4字）容忍 50%，长词容忍 25%，最少 1 字，最多 3 字（提高唤醒词识别容错）
  const toleranceRatio = pLen <= 4 ? 0.5 : 0.25;
  const tolerance = Math.max(1, Math.min(3, Math.floor(pLen * toleranceRatio)));

  // 2. 编辑距离匹配（滑动窗口）
  if (tLen >= pLen) {
    for (let i = 0; i <= tLen - pLen; i++) {
      const sub = t.substring(i, i + pLen);
      let diff = 0;
      for (let j = 0; j < pLen; j++) {
        if (sub[j] !== p[j]) {diff++;}
        if (diff > tolerance) {break;}
      }
      if (diff <= tolerance) {
        if (diff > 0) {console.log(`[语音助手] 模糊匹配: "${sub}" ≈ "${p}" (差异 ${diff} 字)`);}
        return true;
      }
    }
  }

  // 2.5. 部分匹配：当文本较短时，检查文本是否是唤醒词的一部分（适应 Whisper 识别不完整）
  // 限制：仅当识别文本 >=3 字且长度差 <=2 时才启用，避免2字误匹配长命令
  if (tLen < pLen && tLen >= 3 && (pLen - tLen) <= 2) {
    // 检查文本是否在 pattern 中连续出现
    if (p.includes(t)) {
      console.log(`[语音助手] 部分匹配: "${t}" 是 "${p}" 的一部分`);
      return true;
    }
    // 检查文本与 pattern 前缀的相似度
    const prefix = p.substring(0, tLen);
    let diff = 0;
    for (let j = 0; j < tLen; j++) {
      if (t[j] !== prefix[j]) {diff++;}
    }
    if (diff <= 1) {
      console.log(`[语音助手] 前缀匹配: "${t}" ≈ "${prefix}" (差异 ${diff} 字)`);
      return true;
    }
  }

  // 2.6. 重复唤醒词模式（如"小何小何"可能被识别为"小何"或"小何何"等不完整形式）
  // 当模式是A+B形式且A==B时，放宽对后半部分的匹配要求
  if (pLen >= 4 && pLen % 2 === 0) {
    const halfLen = pLen / 2;
    const firstHalf = p.substring(0, halfLen);
    const secondHalf = p.substring(halfLen);
    // 如果是重复结构（如"小何小何"）
    if (firstHalf === secondHalf) {
      // 只要前半部分在text中出现即可
      if (t.includes(firstHalf)) {
        console.log(`[语音助手] 重复唤醒词匹配: "${firstHalf}" 在 "${t}" 中`);
        return true;
      }
    }
  }

  // 3. 字符集匹配：pattern 中 75% 的字都在 text 中出现（降低阈值以适应口音）
  if (pLen >= 2) {
    let foundCount = 0;
    for (let j = 0; j < pLen; j++) {
      if (t.includes(p[j])) {foundCount++;}
    }
    const threshold = pLen <= 4 ? 0.75 : 0.9;
    if (foundCount >= Math.ceil(pLen * threshold)) {
      console.log(`[语音助手] 字符集匹配: "${p}" 命中 ${foundCount}/${pLen} 字 in "${t}"`);
      return true;
    }
  }

  // 4. 核心字连续匹配：pattern 前半或后半在 text 中连续出现
  if (pLen >= 4) {
    const half = Math.floor(pLen / 2);
    const part1 = p.substring(0, half);
    const part2 = p.substring(half);
    if (t.includes(part1) || t.includes(part2)) {
      console.log(`[语音助手] 核心字匹配: "${part1}" 或 "${part2}" 在 "${t}" 中`);
      return true;
    }
  }

  return false;
}

// ===== 命令匹配 =====
/**
 * 在识别文本中模糊匹配命令（适应口音）
 * @param {string} text 识别文本（已去除唤醒词）
 * @returns {object|null} 匹配到的命令对象
 */
function matchCommand(text) {
  if (!text) {return null;}

  // 优先匹配 phrase
  for (const cmd of COMMAND_LIST) {
    if (fuzzyMatch(text, cmd.phrase)) {return cmd;}
  }
  // 其次匹配别名
  for (const cmd of COMMAND_LIST) {
    for (const alias of cmd.aliases) {
      if (fuzzyMatch(text, alias)) {return cmd;}
    }
  }
  return null;
}

/**
 * 从识别文本中提取命令部分（去除唤醒词）
 */
function extractCommandText(text, wake) {
  if (!text) {return '';}
  let result = text;
  // 去除唤醒词（可能出现在开头或任意位置）
  const wakePattern = new RegExp(wake, 'gi');
  result = result.replace(wakePattern, '').trim();
  // 去除常见语气词
  result = result.replace(/^(请|帮|帮我|麻烦|一下|帮|麻烦你)/g, '').trim();
  return result;
}

// ===== 记时格式化 =====
function formatTime() {
  const now = new Date();
  const h = String(now.getHours()).padStart(2, '0');
  const m = String(now.getMinutes()).padStart(2, '0');
  const s = String(now.getSeconds()).padStart(2, '0');
  return `${h}:${m}:${s}`;
}

// ===== 记录命令 =====
function recordCommand(cmd, success, recognizedText) {
  recentCommands.value.unshift({
    time: formatTime(),
    command: cmd.phrase,
    recognized: recognizedText,
    success,
    timestamp: Date.now()
  });
  if (recentCommands.value.length > MAX_RECENT) {
    recentCommands.value = recentCommands.value.slice(0, MAX_RECENT);
  }
  lastCommand.value = cmd.id;
  // 3 秒后清除"已执行"标记
  setTimeout(() => {
    if (lastCommand.value === cmd.id) {
      lastCommand.value = null;
    }
  }, 3000);
}

// ===== 执行命令 =====
function executeCommand(cmd, recognizedText) {
  console.log(`[语音助手] 🎯 执行命令: ${cmd.id} (${cmd.phrase})`);
  assistantStatus.value = '执行中';

  // 分发事件给 TeacherWindow
  window.dispatchEvent(new CustomEvent(cmd.event));

  // 记录
  recordCommand(cmd, true, recognizedText);

  // TTS 反馈
  speakFeedback(cmd.feedback);

  // 恢复监听状态
  setTimeout(() => {
    if (isListening.value) {
      assistantStatus.value = '监听中';
    }
  }, 1000);
}

// ===== 处理识别结果 =====
function handleRecognizedText(text) {
  if (!text || !isListening.value) {return;}

  // 去除标点和首尾空格
  const cleanText = text.replace(/[\s，。、！？,.!?]/g, '').trim();
  if (!cleanText) {return;}

  recognizeCount.value++;
  lastRecognizedText.value = text;
  console.log(`[语音助手] 🎤 识别 #${recognizeCount.value}: "${text}" (唤醒词: "${wakeWord.value}")`);

  // 如果处于命令等待模式，直接匹配命令（不需要唤醒词）
  if (awaitingCommand.value) {
    console.log(`[语音助手] 📋 命令模式下识别: "${text}"`);
    const cmd = matchCommand(text);
    if (cmd) {
      // 取消命令模式超时
      if (commandModeTimer) {
        clearTimeout(commandModeTimer);
        commandModeTimer = null;
      }
      awaitingCommand.value = false;
      executeCommand(cmd, text);
      return;
    } 
      console.log(`[语音助手] ❓ 未匹配到命令: "${text}"`);
      // 不播报错误，继续等待命令
      return;
    
  }

  // 模糊检测唤醒词（适应口音）
  const wake = wakeWord.value;
  if (!fuzzyMatch(text, wake)) {
    // 未检测到唤醒词，保留识别文本供用户查看
    console.log(`[语音助手] 未检测到唤醒词「${wake}」`);
    wakeWordDetected.value = false;
    return;
  }

  console.log(`[语音助手] ✨ 检测到唤醒词「${wake}」`);
  assistantStatus.value = '已唤醒';
  wakeWordDetected.value = true;

  // 2秒后清除唤醒词检测状态（不影响命令等待模式）
  if (wakeWordDetectTimer) {clearTimeout(wakeWordDetectTimer);}
  wakeWordDetectTimer = setTimeout(() => {
    wakeWordDetected.value = false;
  }, 2000);

  // 两段式交互：检测到唤醒词 → 播报"我在，请说命令" → 10秒内等待命令
  console.log('[语音助手] 检测到唤醒词，播报反馈并进入命令等待模式');
  speakFeedback('我在，请说命令');

  // 进入命令等待模式
  awaitingCommand.value = true;
  assistantStatus.value = '等待命令';

  // 设置10秒超时
  if (commandModeTimer) {clearTimeout(commandModeTimer);}
  commandModeTimer = setTimeout(() => {
    if (awaitingCommand.value) {
      console.log('[语音助手] ⏰ 命令模式超时');
      awaitingCommand.value = false;
      assistantStatus.value = '监听中';
      speakFeedback('命令模式已关闭');
    }
  }, COMMAND_MODE_TIMEOUT);

  // 唤醒词后若直接跟了命令内容，在当前逻辑中仅记录日志，
  // 等待用户在10秒窗口期内重新说出命令后，由命令模式下的matchCommand处理
  const commandText = extractCommandText(text, wake);
  if (commandText) {
    console.log(`[语音助手] 唤醒词后检测到命令内容"${commandText}"，已忽略，等待用户在10秒内重新说出命令`);
  } else {
    console.log('[语音助手] 唤醒词后无命令内容，等待用户说出命令');
  }
}

// ===== 初始化 Whisper =====
async function initWhisper(retryCount = 0) {
  const MAX_RETRIES = 2;
  try {
    if (whisperInitialized) {
      console.log('[语音助手] Whisper 已初始化');
      return true;
    }

    console.log('[语音助手] 初始化 Whisper... (尝试', retryCount + 1, ')');

    let whisperStatus;
    try {
      whisperStatus = await invoke('get_whisper_status');
    } catch (e) {
      whisperStatus = { initialized: false };
    }

    if (!whisperStatus || !whisperStatus.initialized) {
      await invoke('init_whisper', {
        config: {
          model_type: resolveModelType('small'),
          language: 'zh',
          translate: false,
          sample_rate: 16000,
          model_path: null
        }
      });
    }

    whisperInitialized = true;
    console.log('[语音助手] ✅ Whisper 初始化完成');
    return true;
  } catch (error) {
    const msg = typeof error === 'string' ? error : (error?.message || String(error));
    console.error('[语音助手] Whisper 初始化失败:', msg);
    if (retryCount < MAX_RETRIES) {
      await new Promise(r => setTimeout(r, 1000 * (retryCount + 1)));
      return initWhisper(retryCount + 1);
    }
    return false;
  }
}

// ===== 开始监听 =====
async function startListening() {
  if (isListening.value || isInitializing.value) {
    console.warn('[语音助手] 已在监听或正在初始化');
    return;
  }

  isInitializing.value = true;
  assistantStatus.value = '初始化中';

  try {
    // 步骤 1: 初始化 Whisper
    const ok = await initWhisper();
    if (!ok) {
      assistantStatus.value = '初始化失败';
      isInitializing.value = false;
      return false;
    }

    // 步骤 2: 启动音频捕获（已在运行时继续，不当作错误）
    try {
      await invoke('start_audio_capture');
    } catch (e) {
      const msg = typeof e === 'string' ? e : (e?.message || String(e));
      if (msg.includes('已在运行') || msg.includes('already running')) {
        console.log('[语音助手] 音频捕获已在运行，继续启动识别');
      } else {
        console.error('[语音助手] 音频捕获失败:', msg);
        assistantStatus.value = '麦克风不可用';
        isInitializing.value = false;
        return false;
      }
    }

    // 步骤 3: 监听识别结果
    speechResultListener = await listen('speech_result', (event) => {
      const result = event.payload;
      console.log('[语音助手] 📨 收到 speech_result 事件:', result);
      if (result && result.text) {
        handleRecognizedText(result.text);
      }
    });

    subtitleResultListener = await listen('subtitle_result', (event) => {
      const text = typeof event.payload === 'string' ? event.payload : (event.payload?.text || '');
      if (text) {
        handleRecognizedText(text);
      }
    });

    // 监听音频电平事件（后端限频 ~10fps 发送 { level: rms }）
    audioDataListener = await listen('audio_data', (event) => {
      audioDataCount.value++;
      const payload = event.payload;
      if (payload && typeof payload.level === 'number') {
        audioActivity.value = Math.min(1, payload.level * 5);
        lastAudioLevel = payload.level;

        // 麦克风状态检测
        if (payload.level > 0.05) {
          lowLevelCount = 0;
          if (micStatus.value !== '正常') {
            micStatus.value = '正常';
            console.log('[语音助手] 🎤 麦克风状态: 正常');
          }
        } else {
          lowLevelCount++;
          if (lowLevelCount > 50) { // 约5秒无信号
            micStatus.value = '无信号';
            console.warn('[语音助手] ⚠️ 麦克风状态: 无信号（请检查麦克风连接）');
          } else if (lowLevelCount > 20) { // 约2秒低音量
            micStatus.value = '音量过低';
            console.warn('[语音助手] ⚠️ 麦克风状态: 音量过低（请靠近麦克风或调高音量）');
          }
        }
      }
    });

    // 启动麦克风状态定期检查
    if (micCheckTimer) {clearInterval(micCheckTimer);}
    micCheckTimer = setInterval(() => {
      if (isListening.value && lastAudioLevel < 0.01) {
        console.warn('[语音助手] ⚠️ 麦克风可能未正常工作，请检查设备');
      }
    }, 5000);

    // 步骤 4: 启动语音识别（已在运行时继续，不当作错误）
    try {
      await invoke('start_speech_recognition');
    } catch (e) {
      const msg = typeof e === 'string' ? e : (e?.message || String(e));
      if (msg.includes('已在运行') || msg.includes('already running')) {
        console.log('[语音助手] 语音识别已在运行，继续');
      } else {
        console.error('[语音助手] 语音识别启动失败:', msg);
        try { await invoke('stop_audio_capture'); } catch (_) { }
        assistantStatus.value = '识别启动失败';
        isInitializing.value = false;
        return false;
      }
    }

    isListening.value = true;
    isInitializing.value = false;
    assistantStatus.value = '监听中';
    console.log('[语音助手] 🎉 监听已启动，唤醒词:', wakeWord.value);
    return true;
  } catch (error) {
    console.error('[语音助手] 启动失败:', error);
    isInitializing.value = false;
    assistantStatus.value = '启动失败';
    return false;
  }
}

// ===== 停止监听 =====
async function stopListening() {
  if (!isListening.value) {
    console.log('[语音助手] 未在监听');
    return;
  }

  console.log('[语音助手] 🛑 停止监听...');

  try {
    await invoke('stop_speech_recognition');
  } catch (e) {
    console.warn('[语音助手] 停止识别失败:', e);
  }

  try {
    await invoke('stop_audio_capture');
  } catch (e) {
    console.warn('[语音助手] 停止音频捕获失败:', e);
  }

  if (speechResultListener) {
    speechResultListener();
    speechResultListener = null;
  }
  if (subtitleResultListener) {
    subtitleResultListener();
    subtitleResultListener = null;
  }
  if (audioDataListener) {
    audioDataListener();
    audioDataListener = null;
  }

  isListening.value = false;
  audioActivity.value = 0;
  assistantStatus.value = '空闲';
  awaitingCommand.value = false;
  micStatus.value = '未知';
  if (commandModeTimer) {
    clearTimeout(commandModeTimer);
    commandModeTimer = null;
  }
  if (micCheckTimer) {
    clearInterval(micCheckTimer);
    micCheckTimer = null;
  }
  console.log('[语音助手] ✅ 监听已停止');
}

// ===== 更新唤醒词 =====
function setWakeWord(word) {
  if (!word || !word.trim()) {return;}
  wakeWord.value = word.trim();
  localStorage.setItem('voiceWakeWord', wakeWord.value);
  window.dispatchEvent(new CustomEvent('voice-wake-word-changed', {
    detail: { wakeWord: wakeWord.value }
  }));
  console.log('[语音助手] 唤醒词已更新:', wakeWord.value);
}

// ===== 清空历史 =====
function clearHistory() {
  recentCommands.value = [];
  lastCommand.value = null;
}

// ===== 手动执行命令（点击命令项时）=====
function runCommandById(commandId) {
  const cmd = COMMAND_LIST.find(c => c.id === commandId);
  if (!cmd) {return;}
  executeCommand(cmd, `手动执行：${cmd.phrase}`);
}

/**
 * 🎯 Composable 工厂函数
 */
export function useVoiceAssistant() {
  return {
    // 状态
    isListening,
    isInitializing,
    wakeWord,
    recentCommands,
    lastCommand,
    lastRecognizedText,
    recognizeCount,
    audioActivity,
    audioDataCount,
    assistantStatus,
    wakeWordDetected,
    awaitingCommand,
    micStatus,
    commandList: COMMAND_LIST,

    // 方法
    startListening,
    stopListening,
    setWakeWord,
    clearHistory,
    runCommandById,
    matchCommand
  };
}
