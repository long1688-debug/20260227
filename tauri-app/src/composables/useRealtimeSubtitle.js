/**
 * 实时字幕 Composable
 * 使用 Tauri 后端 Whisper 实现实时语音转文字
 *
 * 🎯 全局单例模式：实时字幕是全局功能，不应在每个视频组件中独立管理
 */

import { ref, computed } from 'vue';
import { ElMessage } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useSubtitleStore } from '@/stores/subtitleStore';

// 🎯 全局状态（单例）
const isRecognizing = ref(false);
let speechResultListener = null;
let isInitialized = false; // 标记是否已初始化

// 注意：store将在函数内部获取，以避免Pinia初始化问题

/**
 * 初始化 Whisper
 * 增强版：添加详细的错误处理和重试机制
 */
const initWhisper = async (retryCount = 0) => {
  const MAX_RETRIES = 2;

  try {
    if (isInitialized) {
      console.log('[实时字幕] Whisper 已初始化，跳过');
      return true;
    }

    console.log('[实时字幕] 正在初始化 Whisper... (尝试', retryCount + 1, '/', MAX_RETRIES + 1, ')');

    // 检查 Whisper 状态
    let whisperStatus;
    try {
      whisperStatus = await invoke('get_whisper_status');
      console.log('[实时字幕] Whisper 状态:', whisperStatus);
    } catch (statusError) {
      console.warn('[实时字幕] 获取 Whisper 状态失败:', statusError);
      whisperStatus = { initialized: false };
    }

    if (!whisperStatus || !whisperStatus.initialized) {
      // 初始化 Whisper
      console.log('[实时字幕] 调用 init_whisper...');
      try {
        await invoke('init_whisper', {
          config: {
          model_type: 'small',
          language: 'zh',
          translate: false,
          sample_rate: 16000,
          model_path: null
          }
        });
        console.log('[实时字幕] init_whisper 成功');
      } catch (initError) {
        const errorMessage = typeof initError === 'string' ? initError : (initError?.message || String(initError));
        console.error('[实时字幕] init_whisper 失败:', errorMessage);

        // 如果是模型未找到错误且还有重试次数，尝试重试
        if ((errorMessage.includes('模型') || errorMessage.includes('model')) && retryCount < MAX_RETRIES) {
          console.log(`[实时字幕] 模型问题，等待后重试 (${retryCount + 1}/${MAX_RETRIES})...`);
          await new Promise(resolve => setTimeout(resolve, 1000 * (retryCount + 1)));
          return initWhisper(retryCount + 1);
        }

        throw initError;
      }
    }

    isInitialized = true;
    console.log('[实时字幕] ✅ Whisper 初始化完成');
    return true;
  } catch (error) {
    const message = typeof error === 'string' ? error : (error?.message || String(error));
    console.error('[实时字幕] ❌ 初始化 Whisper 失败:', message);
    ElMessage.error('初始化 Whisper 失败: ' + message);
    return false;
  }
};

/**
 * 开始实时字幕识别
 * 增强版：添加详细的步骤日志和错误处理
 */
const startRealtimeSubtitle = async () => {
  try {
    if (isRecognizing.value) {
      console.warn('[实时字幕] ⚠️ 识别已在运行');
      ElMessage.warning('实时字幕已在运行中');
      return;
    }

    console.log('[实时字幕] 🚀 开始启动实时字幕...');

    // 步骤 1: 初始化 Whisper
    console.log('[实时字幕] 步骤 1/4: 初始化 Whisper...');
    const initialized = await initWhisper();
    if (!initialized) {
      console.error('[实时字幕] ❌ Whisper 初始化失败，中止启动');
      ElMessage.error('无法初始化语音识别引擎，请检查模型文件是否存在');
      return;
    }
    console.log('[实时字幕] ✅ 步骤 1/4: Whisper 初始化成功');

    // 步骤 2: 启动音频捕获
    console.log('[实时字幕] 步骤 2/4: 启动音频捕获...');
    try {
      await invoke('start_audio_capture');
      console.log('[实时字幕] ✅ 步骤 2/4: 音频捕获已启动');
    } catch (audioError) {
      const audioErrorMsg = typeof audioError === 'string' ? audioError : (audioError?.message || String(audioError));
      console.error('[实时字幕] ❌ 音频捕获启动失败:', audioErrorMsg);

      if (audioErrorMsg.includes('设备') || audioErrorMsg.includes('device') || audioErrorMsg.includes('音频')) {
        ElMessage.error('无法访问麦克风，请检查：\n1. 麦克风是否已连接\n2. 麦克风权限是否已允许\n3. 是否有其他程序占用麦克风');
      } else {
        ElMessage.error('音频捕获失败: ' + audioErrorMsg);
      }
      return;
    }

    // 步骤 3: 监听语音识别结果事件
    console.log('[实时字幕] 步骤 3/4: 设置事件监听...');
    try {
      speechResultListener = await listen('speech_result', (event) => {
        console.log('[实时字幕] 🎤 收到识别结果:', event.payload);
        const result = event.payload;

        if (result && result.text) {
          const subtitleStore = useSubtitleStore();
          subtitleStore.realtimeSubtitleText = result.text;
          console.log('[实时字幕] 📝 字幕更新:', result.text);
        }
      });

      // 同时监听 subtitle_result 事件（兼容视频字幕）
      await listen('subtitle_result', (event) => {
        console.log('[实时字幕] 🎬 收到字幕结果:', event.payload);
        const text = typeof event.payload === 'string' ? event.payload : (event.payload?.text || '');

        if (text) {
          const subtitleStore = useSubtitleStore();
          subtitleStore.realtimeSubtitleText = text;
        }
      });

      console.log('[实时字幕] ✅ 步骤 3/4: 事件监听已设置');
    } catch (listenError) {
      console.error('[实时字幕] ❌ 设置事件监听失败:', listenError);
      // 监听失败不应该阻止启动，继续尝试
    }

    // 步骤 4: 启动语音识别
    console.log('[实时字幕] 步骤 4/4: 启动语音识别...');
    try {
      await invoke('start_speech_recognition');
      console.log('[实时字幕] ✅ 步骤 4/4: 语音识别已启动');
    } catch (recognitionError) {
      const recErrorMsg = typeof recognitionError === 'string' ? recognitionError : (recognitionError?.message || String(recognitionError));
      console.error('[实时字幕] ❌ 语音识别启动失败:', recErrorMsg);

      // 停止已启动的音频捕获
      try {
        await invoke('stop_audio_capture');
      } catch (e) {
        console.warn('[实时字幕] 停止音频捕获失败:', e);
      }

      if (recErrorMsg.includes('未初始化') || recErrorMsg.includes('not initialized')) {
        ElMessage.error('语音识别引擎未正确初始化，请重试');
      } else {
        ElMessage.error('语音识别启动失败: ' + recErrorMsg);
      }
      return;
    }

    isRecognizing.value = true;

    const subtitleStore = useSubtitleStore();
    subtitleStore.isRealtimeSubtitleEnabled = true;

    console.log('[实时字幕] 🎉 实时字幕启动成功！');
    ElMessage.success('✅ 实时字幕已启动，请开始说话');
  } catch (error) {
    const message = typeof error === 'string' ? error : (error?.message || String(error));
    console.error('[实时字幕] 💥 启动过程中发生未知错误:', error);
    ElMessage.error('启动实时字幕失败: ' + message);

    // 尝试清理可能已启动的资源
    try {
      if (isRecognizing.value) {
        await stopRealtimeSubtitle();
      }
    } catch (cleanupError) {
      console.warn('[实时字幕] 清理资源失败:', cleanupError);
    }
  }
};

/**
 * 停止实时字幕识别
 * 增强版：确保所有资源都被正确清理
 */
const stopRealtimeSubtitle = async () => {
  console.log('[实时字幕] 🛑 正在停止实时字幕...');

  // 如果未启动，直接返回，避免重复提示
  if (!isRecognizing.value) {
    console.log('[实时字幕] ℹ️ 实时字幕未在运行');
    return;
  }

  let hasError = false;

  // 步骤 1: 停止语音识别
  console.log('[实时字幕] 步骤 1/3: 停止语音识别...');
  try {
    await invoke('stop_speech_recognition');
    console.log('[实时字幕] ✅ 步骤 1/3: 语音识别已停止');
  } catch (error) {
    console.error('[实时字幕] ⚠️ 停止语音识别失败:', error);
    hasError = true;
  }

  // 步骤 2: 停止音频捕获
  console.log('[实时字幕] 步骤 2/3: 停止音频捕获...');
  try {
    await invoke('stop_audio_capture');
    console.log('[实时字幕] ✅ 步骤 2/3: 音频捕获已停止');
  } catch (error) {
    console.error('[实时字幕] ⚠️ 停止音频捕获失败:', error);
    hasError = true;
  }

  // 步骤 3: 清理事件监听
  console.log('[实时字幕] 步骤 3/3: 清理事件监听...');
  try {
    if (speechResultListener) {
      speechResultListener();
      speechResultListener = null;
      console.log('[实时字幕] ✅ 步骤 3/3: 事件监听已清理');
    }
  } catch (error) {
    console.error('[实时字幕] ⚠️ 清理事件监听失败:', error);
    hasError = true;
  }

  // 更新状态（无论是否出错都要更新）
  isRecognizing.value = false;

  const subtitleStore = useSubtitleStore();
  subtitleStore.isRealtimeSubtitleEnabled = false;
  subtitleStore.realtimeSubtitleText = '';

  if (hasError) {
    console.warn('[实时字幕] ⚠️ 停止过程中部分操作失败，但状态已重置');
    ElMessage.warning('实时字幕已停止，但清理过程有警告');
  } else {
    console.log('[实时字幕] ✅ 实时字幕已完全停止');
    ElMessage.info('实时字幕已停止');
  }
};

// 识别完成事件回调列表
const recognitionCompleteListeners = [];

/**
 * 切换实时字幕
 */
const toggleRealtimeSubtitle = async () => {
  if (isRecognizing.value) {
    await stopRealtimeSubtitle();
  } else {
    await startRealtimeSubtitle();
  }
};

// 导出函数，同时提供一种安全的方式来获取store
const getSubtitleStore = async () => {
  // 动态导入store以避免初始化问题
  const { useSubtitleStore } = await import('@/stores/subtitleStore');
  return useSubtitleStore();
};

/**
 * 更新识别设置
 */
const updateRecognitionSettings = async (settings) => {
  try {
    console.log('[实时字幕] 更新识别设置:', settings);

    // 发送设置到后端
    await invoke('update_recognition_settings', {
      config: {
        language: settings.language || 'zh',
        modelType: settings.modelType || 'tiny',
        sampleRate: settings.sampleRate || 16000,
        vadThreshold: settings.vadThreshold || 0.5,
        enablePunctuation: settings.enablePunctuation !== undefined ? settings.enablePunctuation : true,
        enableSegmentation: settings.enableSegmentation !== undefined ? settings.enableSegmentation : true
      }
    });

    ElMessage.success('识别设置已更新');
    return true;
  } catch (error) {
    console.error('[实时字幕] 更新设置失败:', error);
    ElMessage.error('更新识别设置失败: ' + error.message);
    return false;
  }
};

/**
 * 添加识别完成事件监听
 */
const addRecognitionCompleteListener = (listener) => {
  if (typeof listener === 'function') {
    recognitionCompleteListeners.push(listener);
  }
};

/**
 * 移除识别完成事件监听
 */
const removeRecognitionCompleteListener = (listener) => {
  const index = recognitionCompleteListeners.indexOf(listener);
  if (index > -1) {
    recognitionCompleteListeners.splice(index, 1);
  }
};

/**
 * 触发识别完成事件
 */
const triggerRecognitionComplete = (result) => {
  recognitionCompleteListeners.forEach(listener => {
    try {
      listener(result);
    } catch (error) {
      console.error('[实时字幕] 触发识别完成事件失败:', error);
    }
  });
};

/**
 * 🎯 Composable 工厂函数：返回对全局状态的引用
 * 不再在 onUnmounted 中自动停止，由用户手动控制
 */
export function useRealtimeSubtitle() {
  // 返回响应式引用而不是直接值，确保响应式更新
  const subtitleStore = useSubtitleStore();

  return {
    subtitleText: subtitleStore.$state.realtimeSubtitleText,
    isRecognizing,
    startRealtimeSubtitle,
    stopRealtimeSubtitle,
    toggleRealtimeSubtitle,
    updateRecognitionSettings,
    addRecognitionCompleteListener,
    removeRecognitionCompleteListener
  };
}
