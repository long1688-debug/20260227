<template>
  <div class="network-camera-content">
    <!-- 低延迟模式 -->
    <template v-if="useLowLatencyMode && lowLatencyAvailable">
      <PtzVideoControl
        :device-id="ptzDeviceId"
        :ptz-enabled="supportsPtz"


        :min-zoom="1"
        :max-zoom="10"
        @error="handlePtzError"
        @status-update="handlePtzStatusUpdate"
      >
        <LowLatencyPlayer
          ref="lowLatencyPlayerRef"
          :source-url="validStreamUrl"
          :source-name="source.name"
          :username="source.username"
          :password="source.password"
          :window-label="windowLabel"
          :show-controls="false"
          :fallback-enabled="true"
          @ready="onLowLatencyReady"
          @playing="onLowLatencyPlaying"
          @error="onLowLatencyError"
          @stats="onLowLatencyStats"
          @fallback="onLowLatencyFallback"
        />
      </PtzVideoControl>
    </template>

    <!-- 标准模式 -->
    <template v-else>
      <!-- 加载状态 -->
      <div
        v-if="status === 'loading'"
        class="state-container loading"
      >
        <el-icon
          class="is-loading"
          :size="48"
        >
          <Loading />
        </el-icon>
        <p>正在连接摄像机...</p>
        <small>{{ loadingMessage }}</small>
      </div>

      <!-- 错误状态 -->
      <div
        v-else-if="status === 'error'"
        class="state-container error"
      >
        <el-icon :size="48">
          <Warning />
        </el-icon>
        <p>{{ errorMessage }}</p>
        <el-button
          size="small"
          @click="reconnect"
        >
          重新连接
        </el-button>
      </div>

      <!-- 播放状态 -->
      <div
        v-else-if="status === 'playing'"
        class="player-container"
      >
        <!-- 原始视频画面（抠像时隐藏） -->
        <PtzVideoControl
          :device-id="ptzDeviceId"
          :ptz-enabled="supportsPtz"


          :min-zoom="1"
          :max-zoom="10"
          @error="handlePtzError"
          @status-update="handlePtzStatusUpdate"
        >
          <video
            ref="videoRef"
            class="camera-video"
            :class="{ 'hidden': enableSegmentation, 'ptz-clickable': supportsPtz }"
            autoplay
            playsinline="true"
            @error="handleVideoError"
            @click="handlePtzClick"
          />
        </PtzVideoControl>

        <!-- 抠像后画面（Canvas） -->
        <canvas
          v-if="enableSegmentation"
          ref="segmentCanvas"
          class="camera-canvas"
          :class="{ 'target-picking': targetPicking }"
          @click="onCanvasClick"
        />

        <!-- 播放信息覆盖层 -->
        <div class="info-overlay">
          <span class="stream-info">📡 {{ source.name }}</span>
          <span class="latency-info">{{ latency }}ms</span>
          <span class="play-mode">{{ playMode }}</span>
          <span
            v-if="useLowLatencyMode"
            class="mode-badge low-latency"
          >⚡低延迟</span>
          <span
            v-if="enableSegmentation"
            class="mode-badge ai-keying"
          >🤖AI抠像</span>
          <!-- 🎯 目标人锁定（多维度重识别）-->
          <template v-if="enableSegmentation && segmentationMode === 'ai'">
            <span
              v-if="!targetLocked"
              class="mode-badge target-lock"
              @click="startTargetPick"
            >
              {{ targetPicking ? '点击画面人物' : '🎯 锁定目标' }}
            </span>
            <span
              v-else
              class="mode-badge target-locked"
              @click="unlockTarget"
            >
              {{ targetLost ? `⚠目标丢失 ${(targetConfidence*100).toFixed(0)}%` : `✅已锁定 (解除)` }}
            </span>
          </template>
        </div>
      </div>

      <!-- 空状态 -->
      <div
        v-else
        class="state-container empty"
      >
        <el-icon :size="48">
          <VideoCamera />
        </el-icon>
        <p>网络摄像机</p>
        <small>请配置摄像机地址</small>
      </div>
    </template>
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onBeforeUnmount, nextTick, computed } from 'vue';
import { Loading, Warning, VideoCamera } from '@element-plus/icons-vue';
import { ElMessage } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';
import { RenderSourceNetcam } from '@/render/sources/RenderSourceNetcam.js';
import LowLatencyPlayer from '@/components/LowLatencyPlayer.vue';
import PtzVideoControl from '@/components/PtzVideoControl.vue';
import { isLowLatencyAvailable } from '@/utils/playerFactory.js';
import { normalizeStoreSource } from '@/types/camera.js';
import { useSourceStore } from '@/stores/sourceStore';
import {
  createSegmentedStream,
  createSegmentedStreamWithBackground,
  createSegmentedStreamFromImgWithBackground,
  createChromakeyStream,
  getSegmenterStatus,
  isSegmenterAvailable,
  getSegmenter,
  segmentPerson,
  segmentTargetPerson,
  lockSegmentationTarget,
  unlockSegmentationTarget,
  getSegmentationTrackingStatus
} from '@/utils/backgroundSegmentation';

const props = defineProps({
  source: {
    type: Object,
    required: true
  },
  // 窗口标签，用于低延迟模式
  windowLabel: {
    type: String,
    default: 'main'
  },
  // 是否启用低延迟模式
  enableLowLatency: {
    type: Boolean,
    default: true
  }
});

const emit = defineEmits(['ptz-click']);

// 状态
const status = ref('idle');
const loadingMessage = ref('正在初始化...');
const errorMessage = ref('');
const latency = ref(0);
const videoRef = ref(null);
const playMode = ref('');
const lowLatencyPlayerRef = ref(null);

// 🎯 阶段4重构：统一播放器选择逻辑
const lowLatencyAvailable = ref(false);
const useLowLatencyMode = computed(() => {
  return props.enableLowLatency && lowLatencyAvailable.value;
});

// 获取标准化源数据
const normalizedSource = computed(() => {
  if (props.source?.type === 'networkCamera') {
    return normalizeStoreSource(props.source);
  }
  return props.source;
});

// 获取有效的视频流 URL，过滤 ONVIF 设备服务端点
const validStreamUrl = computed(() => {
  const rawUrl = props.source?.streamUrl || props.source?.url || '';
  console.log('[NetworkCameraContent] validStreamUrl 计算:', {
    streamUrl: props.source?.streamUrl,
    url: props.source?.url,
    rtspUrl: props.source?.rtspUrl,
    rawUrl,
    sourceKeys: props.source ? Object.keys(props.source).filter(k => k.startsWith('_') === false) : 'null'
  });
  if (/^https?:\/\/[^/]+\/onvif\//i.test(rawUrl)) {
    console.warn('[NetworkCameraContent] 检测到 ONVIF 设备服务端点，不是有效的视频流地址，等待后台解析完成...');
    return ''; // 返回空字符串，阻止传递给播放器
  }
  return rawUrl;
});

// ============================================
// PTZ 云台控制相关
// ============================================

// PTZ 能力状态：null=未检测, true=支持, false=不支持
const ptzCapability = ref(null);

// PTZ 设备 ID（已注册到 PtzDeviceManager 的设备 ID）
const ptzDeviceId = ref('');

// PTZ 变焦级别
const ptzZoomLevel = ref(3.0);

// PTZ 控制防抖
let ptzBusy = false;

// 判断该摄像机是否支持 PTZ 控制
const supportsPtz = computed(() => {
  const src = props.source;
  if (!src || src.type !== 'networkCamera') {return false;}

  // 优先使用后端检测结果
  if (ptzCapability.value === true) {return true;}
  if (ptzCapability.value === false) {return false;}

  // 如果后端未检测，使用启发式判断作为降级方案
  if (src.capabilities?.supportsPtz === true) {return true;}
  if (src.onvifUrl) {return true;}

  return false;
});

/**
 * 检测 PTZ 能力：通过后端 ONVIF 协议真正查询设备是否支持云台
 * 尝试多种方式匹配已注册的 PTZ 设备 ID
 */
const detectPtzCapability = async () => {
  const src = props.source;
  if (!src || src.type !== 'networkCamera') {return;}

  // 收集所有可能的设备 ID
  const extractIp = (url) => {
    if (!url) {return null;}
    // 优先匹配标准 IP 格式
    const ipMatch = url.match(/\/\/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
    if (ipMatch) {return ipMatch[1];}
    // 其次匹配带端口的 IP
    const portMatch = url.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}):\d+/);
    if (portMatch) {return portMatch[1];}
    return null;
  };

  let ip = null;
  if (src.onvifUrl) {ip = extractIp(src.onvifUrl);}
  if (!ip && src.address) {ip = extractIp(src.address);}
  if (!ip && src.rtspUrl) {ip = extractIp(src.rtspUrl);}

  const candidateIds = [
    src.ptzDeviceId,
    src.deviceId,
    src.properties?.ptzDeviceId,
    src.properties?.deviceId,
    ip ? `auto_${ip.replace('.', '_')}` : null,
    ip ? `ONVIF_${ip}` : null,
    src.id && !src.id.includes('canvas') ? src.id : null,
  ].filter(Boolean);

  // 同时从已注册设备列表匹配
  try {
    const registeredDevices = await invoke('ptz_list_devices');

    // 遍历候选 ID，找到已注册的设备
    for (const candidateId of candidateIds) {
      if (registeredDevices.includes(candidateId)) {
        console.log(`[NetworkCameraContent] 找到已注册设备: ${candidateId}，检测 PTZ 能力...`);

        const result = await invoke('check_ptz_capability', {
          deviceId: candidateId
        });

        if (result.has_ptz) {
          ptzCapability.value = true;
          ptzDeviceId.value = candidateId;
          console.log(`[NetworkCameraContent] ✅ 确认为云台摄像机: ${candidateId}, PTZ URL: ${result.ptz_service_url}`);
          return;
        } 
          console.log(`[NetworkCameraContent] ❌ 设备 ${candidateId} 不支持 PTZ`);
          ptzCapability.value = false;
        
      }
    }

    // 尝试模糊匹配：通过 IP 地址匹配已注册设备
    if (src.address && ptzCapability.value === null) {
      const matchedDevice = registeredDevices.find(d => d.includes(src.address));
      if (matchedDevice) {
        console.log(`[NetworkCameraContent] 通过 IP 匹配到设备: ${matchedDevice}`);
        const result = await invoke('check_ptz_capability', {
          deviceId: matchedDevice
        });

        if (result.has_ptz) {
          ptzCapability.value = true;
          ptzDeviceId.value = matchedDevice;
          console.log(`[NetworkCameraContent] ✅ 通过IP匹配确认为云台摄像机: ${matchedDevice}`);
          return;
        } 
          ptzCapability.value = false;
        
      }
    }

    // 如果遍历所有候选都没有命中，且存在 onvifUrl，尝试通过 IP 匹配
    if (ptzCapability.value === null && src.onvifUrl) {
      // 从 onvifUrl 提取 IP
      const ipMatch = src.onvifUrl.match(/\/\/([^:/]+)/);
      if (ipMatch) {
        const ip = ipMatch[1];
        const matchedDevice = registeredDevices.find(d => d.includes(ip));
        if (matchedDevice) {
          const result = await invoke('check_ptz_capability', {
            deviceId: matchedDevice
          });
          if (result.has_ptz) {
            ptzCapability.value = true;
            ptzDeviceId.value = matchedDevice;
            console.log(`[NetworkCameraContent] ✅ 通过onvifUrl匹配确认为云台摄像机: ${matchedDevice}`);
            return;
          }
        }
      }
    }

    if (ptzCapability.value === null) {
      console.log('[NetworkCameraContent] 未在已注册设备中找到匹配的 PTZ 设备，尝试自动注册');
      // 自动尝试注册
      const registered = await tryRegisterCamera();
      if (registered) {
        // tryRegisterCamera 已经设置了 ptzDeviceId 和 ptzCapability
        return;
      }
      // 有 onvifUrl 但设备未注册，标记为可能有 PTZ（启发式）
      if (src.onvifUrl) {
        ptzCapability.value = true; // 乐观估计
        ptzDeviceId.value = candidateIds[0] || src.id || '';
      } else {
        ptzCapability.value = false;
      }
    }
  } catch (err) {
    console.warn('[NetworkCameraContent] PTZ 能力检测失败:', err);
    // 降级：启发式判断
    if (src.onvifUrl || src.capabilities?.supportsPtz) {
      ptzCapability.value = true;
      ptzDeviceId.value = candidateIds[0] || src.id || '';
    } else {
      ptzCapability.value = false;
    }
  }
};

/**
 * 处理视频画面点击 - PTZ 云台控制
 * 点击视频画面某位置，摄像机云台转动到该位置
 */
const handlePtzClick = async (e) => {
  if (!supportsPtz.value) {return;}
  if (ptzBusy) {return;}

  const target = e.currentTarget;
  if (!target) {return;}

  const rect = target.getBoundingClientRect();
  const clickX = (e.clientX - rect.left) / rect.width;
  const clickY = (e.clientY - rect.top) / rect.height;

  const pan = clickX * 2 - 1;
  const tilt = 1 - clickY * 2;

  ptzBusy = true;

  const deviceId = ptzDeviceId.value;
  if (!deviceId) {
    console.warn('[NetworkCameraContent] 未找到 PTZ 设备 ID，尝试自动注册');
    const success = await tryRegisterCamera();
    if (!success || !ptzDeviceId.value) {
      ElMessage.warning('PTZ设备未注册，请先在云台控制面板中注册设备');
      emit('ptz-click', { pan, tilt, source: props.source });
      ptzBusy = false;
      return;
    }
    // 注册成功，使用新ID
    const newDeviceId = ptzDeviceId.value;
    try {
      console.log(`[NetworkCameraContent] PTZ 点击控制(自动注册后): deviceId=${newDeviceId}, pan=${pan.toFixed(3)}, tilt=${tilt.toFixed(3)}`);
      await invoke('ptz_move_absolute', {
        deviceId: newDeviceId,
        pan: pan,
        tilt: tilt,
        zoom: ptzZoomLevel.value,
        hfov: 120.0,
        vfov: 90.0
      });
      console.log('[NetworkCameraContent] PTZ 控制指令已发送');
    } catch (err2) {
      console.error('[NetworkCameraContent] 注册后PTZ控制仍然失败:', err2);
      emit('ptz-click', { pan, tilt, source: props.source });
    }
    setTimeout(() => { ptzBusy = false; }, 600);
    return;
  }

  try {
    console.log(`[NetworkCameraContent] PTZ 点击控制: deviceId=${deviceId}, pan=${pan.toFixed(3)}, tilt=${tilt.toFixed(3)}, zoom=${ptzZoomLevel.value}`);

    await invoke('ptz_move_absolute', {
      deviceId: deviceId,
      pan: pan,
      tilt: tilt,
      zoom: ptzZoomLevel.value,
      hfov: 120.0,
      vfov: 90.0
    });

    console.log('[NetworkCameraContent] PTZ 控制指令已发送');
  } catch (err) {
    console.error('[NetworkCameraContent] PTZ 控制失败:', err);
    if (err && (String(err).includes('未注册') || String(err).includes('设备未'))) {
      ElMessage.warning('设备未注册，尝试自动注册...');
      const success = await tryRegisterCamera();
      if (success && ptzDeviceId.value) {
        try {
          await invoke('ptz_move_absolute', {
            deviceId: ptzDeviceId.value,
            pan: pan,
            tilt: tilt,
            zoom: ptzZoomLevel.value,
            hfov: 120.0,
            vfov: 90.0
          });
          console.log('[NetworkCameraContent] PTZ 重试成功');
        } catch (retryErr) {
          console.error('[NetworkCameraContent] PTZ 重试失败:', retryErr);
        }
      }
    }
    emit('ptz-click', { pan, tilt, source: props.source });
  } finally {
    setTimeout(() => {
      ptzBusy = false;
    }, 600);
  }
};

const tryRegisterCamera = async () => {
  const src = props.source;
  if (!src.onvifUrl && !src.address && !src.rtspUrl && !src.streamUrl) {return false;}

  try {
    let ip = '';
    const user = src.username || 'admin';
    const pass = src.password || 'admin';

    const extractRealIp = (url) => {
      if (!url) {return '';}
      const cleanUrl = url.replace(/\/\/[^@]+@/, '//');
      const ipMatch = cleanUrl.match(/\/\/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
      if (ipMatch) {return ipMatch[1];}
      const portMatch = cleanUrl.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}):\d+/);
      if (portMatch) {return portMatch[1];}
      return '';
    };

    if (src.onvifUrl) {ip = extractRealIp(src.onvifUrl);}
    if (!ip && src.address) {
      ip = extractRealIp(src.address);
      if (!ip) {ip = src.address;}
    }
    if (!ip && src.rtspUrl) {ip = extractRealIp(src.rtspUrl);}
    if (!ip && src.streamUrl) {ip = extractRealIp(src.streamUrl);}

    if (!ip) {
      console.warn('[NetworkCameraContent] 无法提取 IP 地址');
      return false;
    }

    const deviceId = `auto_${ip.replace(/\./g, '_')}`;
    console.log(`[NetworkCameraContent] 尝试自动注册设备: ${deviceId}, ip=${ip}`);

    // 先检查是否已注册
    let existingDevices = [];
    try {
      existingDevices = await invoke('ptz_list_devices');
    } catch (e) { /* ignore */ }

    // 精确匹配
    const possibleIds = [deviceId, `ONVIF_${ip}`, ip.replace(/\./g, '_')];
    for (const candidateId of possibleIds) {
      if (existingDevices.includes(candidateId)) {
        console.log(`[NetworkCameraContent] 设备已注册: ${candidateId}`);
        ptzDeviceId.value = candidateId;
        ptzCapability.value = true;
        return true;
      }
    }

    // 模糊匹配
    const fuzzyMatch = existingDevices.find(d => d.includes(ip));
    if (fuzzyMatch) {
      console.log(`[NetworkCameraContent] 模糊匹配到已注册设备: ${fuzzyMatch}`);
      ptzDeviceId.value = fuzzyMatch;
      ptzCapability.value = true;
      return true;
    }

    // ⚡ 快速注册（自动探测端口和配置）
    try {
      console.log(`[NetworkCameraContent] ⚡ 快速注册PTZ设备: ${ip}`);
      const result = await invoke('ptz_quick_register', {
        ip: ip,
        username: user,
        password: pass,
        name: deviceId
      });
      if (result && result.registered) {
        ptzDeviceId.value = result.device_id;
        ptzCapability.value = true;
        ElMessage.success(`PTZ设备 ${ip} 已自动注册`);
        console.log(`[NetworkCameraContent] 快速注册成功: ${result.device_id} (端口 ${result.onvif_port})`);
        return true;
      }
    } catch (e) {
      console.warn('[NetworkCameraContent] 快速注册失败:', String(e));
    }

    return false;
  } catch (err) {
    console.error('[NetworkCameraContent] 自动注册失败:', err);
    return false;
  }
};

// ============================================
// AI 抠像相关（支持本地摄像机和网络摄像机）
// ============================================
const sourceStore = useSourceStore();
const enableSegmentation = ref(false);
const segmentLoading = ref(false);
const segmentCanvas = ref(null);
const segmentationMode = ref(null);
const virtualBackground = ref(null);
let segmentationController = null;
// ===== 多维度目标人锁定状态（AI 抠像重识别）=====
const targetLocked = ref(false);
const targetLocking = ref(false);
const targetLost = ref(false);
const targetConfidence = ref(0);
const targetPicking = ref(false);
const targetError = ref('');

/**
 * 从抠像选项构建虚拟背景配置
 */
const buildBackgroundConfig = (options) => {
  const bgType = options.background_type || 'none';
  if (bgType === 'none') {return null;}
  switch (bgType) {
    case 'image':
      return options.background_image ? { type: 'image', src: options.background_image } : null;
    case 'video':
      return options.background_video ? { type: 'video', src: options.background_video, loop: options.background_loop !== false } : null;
    case 'blur':
      return { type: 'blur', blurIntensity: options.blur_intensity || 15 };
    case 'color':
      return { type: 'color', color: options.background_color || '#000000' };
    default:
      return null;
  }
};

/**
 * 清除虚拟背景
 */
const clearBackground = async () => {
  virtualBackground.value = null;
  if (segmentationController && segmentationController.setBackground) {
    await segmentationController.setBackground({ type: 'none' });
  }
  console.log('[NetworkCameraContent] 虚拟背景已清除');
};

/**
 * 动态切换虚拟背景（抠像已开启时）
 */
const switchBackground = async (bgConfig) => {
  if (!segmentationController || !segmentationController.setBackground) {
    console.warn('[NetworkCameraContent] 当前抠像模式不支持动态切换背景');
    return;
  }
  await segmentationController.setBackground(bgConfig);
  virtualBackground.value = bgConfig;
  console.log('[NetworkCameraContent] 虚拟背景已切换:', bgConfig.type);
};

const toggleSegmentation = async (mode = 'ai', options = {}) => {
  if (segmentLoading.value) {return;}

  if (enableSegmentation.value) {
    if (segmentationController) {
      segmentationController.stop();
      stopTargetStatusPoll();
      targetLocked.value = false;
      targetLost.value = false;
      targetConfidence.value = 0;
      targetPicking.value = false;
      targetLocking.value = false;
      segmentationController = null;
    }
    enableSegmentation.value = false;
    segmentationMode.value = null;
    virtualBackground.value = null;
    console.log('[NetworkCameraContent] 抠像功能已关闭');
  } else {
    segmentLoading.value = true;
    try {
      if (mode === 'ai') {
        const segStatus = getSegmenterStatus();
        if (segStatus === 'not_loaded') {
          console.log('[NetworkCameraContent] AI 模型未加载，正在加载...');
        } else if (segStatus === 'loading') {
          console.log('[NetworkCameraContent] AI 模型加载中...');
        }
      }

      await nextTick();

      let mediaEl = null;
      // 构建虚拟背景配置（AI 模式使用）
      const bgConfig = mode === 'ai' ? buildBackgroundConfig(options) : null;

      if (useLowLatencyMode.value) {
        mediaEl = lowLatencyPlayerRef.value?.getImgElement?.();
        if (!mediaEl) {
          throw new Error('低延迟模式图像元素未就绪');
        }
        if (mode === 'ai') {
          // MJPEG 模式：根据是否需要背景选择不同实现
          if (bgConfig && bgConfig.type !== 'none') {
            segmentationController = createSegmentedStreamFromImgWithBackground(mediaEl, {
              fps: options.fps || 15,
              background: bgConfig,
              onProgress: () => {},
              onError: (err) => {
                console.error('[NetworkCameraContent] MJPEG AI抠像+背景错误:', err);
              }
            });
            virtualBackground.value = bgConfig;
          } else {
            segmentationController = createSegmentedStreamFromImg(mediaEl, {
              fps: options.fps || 15,
              onProgress: () => {},
              onError: (err) => {
                console.error('[NetworkCameraContent] AI抠像错误:', err);
              }
            });
          }
        } else {
          segmentationController = createChromakeyStream(mediaEl, {
            fps: 15,
            color: options.color || '0x00FF00',
            similarity: options.similarity || 0.4,
            blend: options.blend || 0.1,
            backgroundImage: options.background_image || null,
            onProgress: () => {},
            onError: (err) => {
              console.error('[NetworkCameraContent] 绿幕抠像错误:', err);
            }
          });
        }
      } else {
        mediaEl = videoRef.value;
        if (!mediaEl) {
          throw new Error('视频元素未就绪');
        }
        if (mode === 'ai') {
          // 标准 video 模式：根据是否需要背景选择不同实现
          if (bgConfig && bgConfig.type !== 'none') {
            segmentationController = createSegmentedStreamWithBackground(mediaEl, {
              fps: options.fps || 15,
              background: bgConfig,
              onProgress: () => {},
              onError: (err) => {
                console.error('[NetworkCameraContent] AI抠像+背景错误:', err);
              }
            });
            virtualBackground.value = bgConfig;
          } else {
            segmentationController = createSegmentedStream(mediaEl, {
              fps: options.fps || 15,
              onProgress: () => {},
              onError: (err) => {
                console.error('[NetworkCameraContent] AI抠像错误:', err);
              }
            });
          }
        } else {
          segmentationController = createChromakeyStream(mediaEl, {
            fps: 15,
            color: options.color || '0x00FF00',
            similarity: options.similarity || 0.4,
            blend: options.blend || 0.1,
            backgroundImage: options.background_image || null,
            onProgress: () => {},
            onError: (err) => {
              console.error('[NetworkCameraContent] 绿幕抠像错误:', err);
            }
          });
        }
      }

      await segmentationController.start();

      enableSegmentation.value = true;
      segmentationMode.value = mode;
      await nextTick();

      if (segmentCanvas.value && segmentationController.canvas) {
        const templateCanvas = segmentCanvas.value;
        const srcCanvas = segmentationController.canvas;
        templateCanvas.style.width = '100%';
        templateCanvas.style.height = '100%';
        templateCanvas.style.objectFit = 'contain';
        const drawCtx = templateCanvas.getContext('2d');

        const drawFrame = () => {
          if (!enableSegmentation.value || !segmentationController) {return;}
          if (srcCanvas.width > 0 && srcCanvas.height > 0) {
            if (templateCanvas.width !== srcCanvas.width) {templateCanvas.width = srcCanvas.width;}
            if (templateCanvas.height !== srcCanvas.height) {templateCanvas.height = srcCanvas.height;}
            drawCtx.drawImage(srcCanvas, 0, 0);
          }
          requestAnimationFrame(drawFrame);
        };
        requestAnimationFrame(drawFrame);
      } else {
        console.warn('[NetworkCameraContent] segmentCanvas 未就绪，画布无法显示');
      }

      console.log(`[NetworkCameraContent] ${mode === 'ai' ? 'AI' : '绿幕'}抠像功能已启用${virtualBackground.value ? ' (含虚拟背景: ' + virtualBackground.value.type + ')' : ''}`);

      // 启动目标跟踪状态轮询（仅 AI 模式）
      if (mode === 'ai') {
        pollTargetStatus();
      }
    } catch (err) {
      console.error('[NetworkCameraContent] 启用抠像失败:', err);
      ElMessage.error(`启用${mode === 'ai' ? 'AI' : '绿幕'}抠像失败: ` + (err instanceof Error ? err.message : '未知错误'));
    } finally {
      segmentLoading.value = false;
    }
  }
};

/**
 * 从 <img> 元素创建抠像流（用于低延迟 MJPEG 模式）
 * 因为 createSegmentedStream 只支持 <video>，所以需要自定义实现
 */
// ===== 多维度目标人锁定 / 重识别（AI 抠像）=====
const startTargetPick = () => {
  targetError.value = '';
  if (!segmentationController) {
    targetError.value = 'AI 抠像未启用';
    return;
  }
  targetPicking.value = true;
  if (segmentationController.setTrackTarget) {
    segmentationController.setTrackTarget(true);
  }
  console.log('[NetworkCameraContent] 进入目标选择模式，请点击画面中的人物');
};

const onCanvasClick = async (event) => {
  if (!targetPicking.value || !segmentCanvas.value) {return;}
  const canvas = segmentCanvas.value;
  const rect = canvas.getBoundingClientRect();
  const scaleX = canvas.width / rect.width;
  const scaleY = canvas.height / rect.height;
  const x = (event.clientX - rect.left) * scaleX;
  const y = (event.clientY - rect.top) * scaleY;

  targetPicking.value = false;
  targetLocking.value = true;
  try {
    const result = await segmentationController.lockTarget(x, y);
    if (result && result.success) {
      targetLocked.value = true;
      targetLost.value = false;
      targetConfidence.value = 1.0;
      targetError.value = '';
    } else {
      targetError.value = result?.message || '锁定目标失败';
      console.error('[NetworkCameraContent] 锁定目标失败:', result);
    }
  } catch (err) {
    targetError.value = typeof err === 'string' ? err : (err?.message || String(err));
  } finally {
    targetLocking.value = false;
  }
};

const unlockTarget = async () => {
  if (!segmentationController) {return;}
  try {
    const result = await segmentationController.unlockTarget();
    targetLocked.value = false;
    targetLost.value = false;
    targetConfidence.value = 0;
    if (segmentationController.setTrackTarget) {
      segmentationController.setTrackTarget(false);
    }
    if (result && !result.success) {targetError.value = result.message || '';}
  } catch (err) {
    console.error('[NetworkCameraContent] 解除目标失败:', err);
  }
};

let targetStatusTimer = null;
const pollTargetStatus = () => {
  if (targetStatusTimer) {clearInterval(targetStatusTimer);}
  targetStatusTimer = setInterval(async () => {
    if (!targetLocked.value || !segmentationController?.getTrackStatus) {return;}
    try {
      const s = await segmentationController.getTrackStatus();
      if (s) {
        targetLost.value = !!s.lost;
        if (s.confidence !== undefined) {targetConfidence.value = s.confidence;}
        if (!s.locked) {
          targetLocked.value = false;
          targetLost.value = false;
        }
      }
    } catch (e) {}
  }, 800);
};

const stopTargetStatusPoll = () => {
  if (targetStatusTimer) {
    clearInterval(targetStatusTimer);
    targetStatusTimer = null;
  }
};

function createSegmentedStreamFromImg(imgElement, options = {}) {
  const { fps = 15, onProgress, onError, trackTarget = false } = options;
  let useTargetTracking = trackTarget;

  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');

  let animationId = null;
  let isRunning = false;
  const frameInterval = 1000 / fps;
  let lastFrameTime = 0;

  const start = async () => {
    if (isRunning) {return;}
    isRunning = true;

    console.log('[NetworkCameraContent] 开始低延迟模式实时抠像');

    // 确保模型已加载
    await getSegmenter();

    const processFrame = async (timestamp) => {
      if (!isRunning || !imgElement || !imgElement.complete) {
        if (isRunning) {
          animationId = requestAnimationFrame(processFrame);
        }
        return;
      }

      if (timestamp - lastFrameTime < frameInterval) {
        animationId = requestAnimationFrame(processFrame);
        return;
      }
      lastFrameTime = timestamp;

      try {
        canvas.width = imgElement.naturalWidth || imgElement.clientWidth || 640;
        canvas.height = imgElement.naturalHeight || imgElement.clientHeight || 480;

        ctx.drawImage(imgElement, 0, 0, canvas.width, canvas.height);

        const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
        const inferFn = useTargetTracking ? segmentTargetPerson : segmentPerson;
        const maskImageData = await inferFn(imageData);

        if (maskImageData) {
          const outputData = ctx.createImageData(canvas.width, canvas.height);
          const threshold = 30;
          for (let i = 0; i < imageData.data.length; i += 4) {
            const maskAlpha = maskImageData.data[i + 3];
            outputData.data[i] = imageData.data[i];
            outputData.data[i + 1] = imageData.data[i + 1];
            outputData.data[i + 2] = imageData.data[i + 2];
            outputData.data[i + 3] = maskAlpha > threshold ? maskAlpha : 0;
          }
          ctx.putImageData(outputData, 0, 0);
        }

        if (onProgress) {onProgress();}
      } catch (error) {
        console.error('[NetworkCameraContent] 帧处理失败:', error);
        if (onError) {onError(error);}
      }

      if (isRunning) {
        animationId = requestAnimationFrame(processFrame);
      }
    };

    animationId = requestAnimationFrame(processFrame);
  };

  const stop = () => {
    isRunning = false;
    if (animationId) {
      cancelAnimationFrame(animationId);
      animationId = null;
    }
    console.log('[NetworkCameraContent] 停止低延迟模式抠像');
  };

  const getStream = () => {
    return canvas.captureStream(fps);
  };

  // ===== 多维度目标人锁定 / 重识别 =====
  const lockTarget = async (x, y) => {
    return lockSegmentationTarget(x, y);
  };

  const unlockTarget = async () => {
    return unlockSegmentationTarget();
  };

  const setTrackTarget = (enabled) => {
    useTargetTracking = enabled;
  };

  const getTrackStatus = async () => {
    return getSegmentationTrackingStatus();
  };

  return { start, stop, getStream, canvas, lockTarget, unlockTarget, setTrackTarget, getTrackStatus };
}

// 监听 AI 抠像切换事件（来自 ChromakeyDialog / VirtualBackgroundDialog）
watch(() => sourceStore.aiKeyingToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  console.log('[NetworkCameraContent] 收到 AI 抠像切换事件:', newEvent);
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'ai')) {
    toggleSegmentation('ai', {
      fps: newEvent.fps,
      background_type: newEvent.background_type,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      background_loop: newEvent.background_loop,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    });
  } else if (!newEvent.enabled && segmentationMode.value === 'ai') {
    toggleSegmentation();
  }
}, { deep: true });

// 监听虚拟背景动态切换事件（抠像已开启时切换背景类型）
watch(() => sourceStore.virtualBackgroundEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  console.log('[NetworkCameraContent] 收到虚拟背景切换事件:', newEvent);
  const bgConfig = buildBackgroundConfig(newEvent);
  if (bgConfig && enableSegmentation.value) {
    switchBackground(bgConfig);
  } else if (!bgConfig && enableSegmentation.value) {
    clearBackground();
  }
}, { deep: true });

// 监听绿幕抠像切换事件（来自 ChromakeyDialog）
watch(() => sourceStore.chromakeyToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  console.log('[NetworkCameraContent] 收到绿幕抠像切换事件:', newEvent);
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'chroma')) {
    toggleSegmentation('chroma', {
      color: newEvent.color,
      similarity: newEvent.similarity,
      blend: newEvent.blend,
      background_image: newEvent.background_image
    });
  } else if (!newEvent.enabled && segmentationMode.value === 'chroma') {
    toggleSegmentation();
  }
}, { deep: true });

// 暴露给父组件
defineExpose({
  supportsPtz,
  ptzDeviceId,
  ptzZoomLevel,
  ptzCapability,
  detectPtzCapability,
  enableSegmentation,
  segmentationMode,
  virtualBackground,
  toggleSegmentation,
  switchBackground,
  clearBackground
});

// 检查低延迟支持
const checkLowLatencySupport = async () => {
  try {
    lowLatencyAvailable.value = await isLowLatencyAvailable();
    console.log('[NetworkCameraContent] 低延迟模式支持:', lowLatencyAvailable.value);
  } catch (e) {
    console.warn('[NetworkCameraContent] 检查低延迟支持失败:', e);
    lowLatencyAvailable.value = false;
  }
};

// 低延迟模式事件处理
const onLowLatencyReady = () => {
  console.log('[NetworkCameraContent] 低延迟播放器就绪');
  status.value = 'playing';
  playMode.value = '⚡低延迟';
};

const onLowLatencyPlaying = () => {
  status.value = 'playing';
  playMode.value = '⚡低延迟';
};

const onLowLatencyError = (error) => {
  console.error('[NetworkCameraContent] 低延迟播放错误:', error);
  errorMessage.value = error?.message || '低延迟播放失败';
  status.value = 'error';
};

const onLowLatencyStats = (stats) => {
  latency.value = stats.latency_ms || 0;
};

const onLowLatencyFallback = (info) => {
  console.log('[NetworkCameraContent] 低延迟模式降级:', info);
  lowLatencyAvailable.value = false;
  // 降级后自动尝试标准模式
  nextTick(() => {
    initSource();
  });
};

// 数据源实例（使用统一的RenderSource基类）
let sourceInstance = null;
// 延迟检测定时器
let latencyTimer = null;

// 初始化数据源
  const initSource = async () => {
    try {
      status.value = 'loading';
      loadingMessage.value = '正在初始化数据源...';

      // 先检查视频元素是否存在
      if (!videoRef.value) {
        throw new Error('视频元素未准备好');
      }

      const sourceData = normalizedSource.value || props.source;
      const videoUrl = validStreamUrl.value || sourceData.rtspUrl || sourceData.streamUrl || sourceData.url;

      // 🎯 关键优化：对于 RTSP/FLV 流，直接使用 RenderSourceNetcam
      // 原生 video 无法播放 RTSP 流，先尝试原生播放会浪费数秒等待错误
      const isRtspOrFlv = !videoUrl ||
        videoUrl.startsWith('rtsp://') ||
        videoUrl.includes('.live.flv') ||
        videoUrl.includes('/live/') ||
        (props.source.protocol === 'rtsp') ||
        (props.source.protocol === 'onvif');

      if (isRtspOrFlv) {
        console.log('[NetworkCameraContent] 检测到RTSP/FLV流，直接使用RenderSourceNetcam');
        initWithRenderSourceNetcam();
        return;
      }

      // 对于普通 HTTP 视频流，先尝试原生播放
      console.log('[NetworkCameraContent] 检测到普通HTTP流，尝试原生播放');

      // 清理之前的事件监听器
      videoRef.value.removeEventListener('loadedmetadata', () => {});
      videoRef.value.removeEventListener('error', () => {});

      // 设置视频属性
      videoRef.value.src = videoUrl;
      videoRef.value.muted = true;
      videoRef.value.playsinline = true;
      videoRef.value.autoplay = true;

      // 监听视频事件
      const handleLoadedMetadata = () => {
        status.value = 'playing';
        playMode.value = '原生';
        startLatencyDetection();
        videoRef.value.removeEventListener('loadedmetadata', handleLoadedMetadata);
      };

      const handleError = (e) => {
        console.error('[NetworkCameraContent] 视频播放错误:', e);
        // 尝试使用RenderSourceNetcam播放
        initWithRenderSourceNetcam();
        videoRef.value.removeEventListener('error', handleError);
      };

      videoRef.value.addEventListener('loadedmetadata', handleLoadedMetadata);
      videoRef.value.addEventListener('error', handleError);

      videoRef.value.load();

    } catch (error) {
      console.error('[NetworkCameraContent] 初始化失败:', error);
      handleError(error instanceof Error ? error.message : '连接失败');
    }
  };

  // 使用RenderSourceNetcam初始化（备用方案）
  const initWithRenderSourceNetcam = async () => {
    try {
      loadingMessage.value = '尝试备用播放方式...';

      // 先清理可能存在的实例
      if (sourceInstance) {
        try {
          sourceInstance.dispose();
        } catch (e) {
          console.warn('[NetworkCameraContent] 释放资源失败:', e.message);
        }
        sourceInstance = null;
      }

      // 使用统一的RenderSourceNetcam类，保持架构一致性
      sourceInstance = new RenderSourceNetcam({
        id: props.source.id,
        name: props.source.name,
        url: validStreamUrl.value,
        protocol: props.source.protocol || 'rtsp',
        credentials: props.source.credentials,
        properties: props.source.properties,
        originalWidth: props.source.originalWidth,
        originalHeight: props.source.originalHeight
      });

      // 绑定视频元素
      sourceInstance._videoElement = videoRef.value;

      // 订阅事件（与C++版本的Boost.Signals2保持一致）
      sourceInstance.on('ready', () => {
        status.value = 'playing';
        playMode.value = sourceInstance._playMode === 'webrtc' ? '低延迟' : '标准';
        startLatencyDetection();
      });

      sourceInstance.on('error', (error) => {
        console.error('[NetworkCameraContent] 数据源错误:', error);
        handleError('视频流播放失败: ' + (error?.message || '未知错误'));
      });

      sourceInstance.on('stats', (stats) => {
        if (stats?.rtt) {
          latency.value = stats.rtt;
        }
      });

      // 初始化数据源
      await sourceInstance.init();
      await sourceInstance.play();

    } catch (error) {
      console.error('[NetworkCameraContent] 备用播放方式失败:', error);
      handleError(error instanceof Error ? error.message : '连接失败');
    }
  };

// 开始延迟检测
  const startLatencyDetection = () => {
    // 🎯 防止重复创建定时器导致泄漏
    stopLatencyDetection();
    latencyTimer = setInterval(() => {
      if (sourceInstance) {
        // WebRTC模式
        if (sourceInstance._playMode === 'webrtc' && sourceInstance._webrtcPlayer) {
          // WebRTC播放器通常在onStats中传递延迟信息
        }
        // FLV模式
        else if (sourceInstance._flvPlayer) {
          try {
            // 获取真实的播放延迟统计
            const stats = sourceInstance._flvPlayer.getStats();
            if (stats) {
              // 计算真实延迟：缓冲区长度 + 网络延迟
              const currentLatency = Math.floor(stats.bufferLength * 1000 + (stats.networkDelay || 0));
              latency.value = currentLatency > 0 ? currentLatency : latency.value;
            }
          } catch (e) {
            console.warn('[NetworkCameraContent] 获取FLV统计信息失败:', e.message);
          }
        }
      }
    }, 1000);
  };

// 停止延迟检测
const stopLatencyDetection = () => {
  if (latencyTimer) {
    clearInterval(latencyTimer);
    latencyTimer = null;
  }
};

// 处理错误
const handleError = (message) => {
  stopLatencyDetection();
  status.value = 'error';
  errorMessage.value = message;

  // 清理资源
  if (sourceInstance) {
    sourceInstance.dispose();
    sourceInstance = null;
  }
};

// 处理视频错误
const handleVideoError = (e) => {
  console.error('[NetworkCameraContent] 视频元素错误:', e);
  handleError('视频播放错误');
};

// 处理 PTZ 错误
const handlePtzError = (err) => {
  if (err) {
    console.error('[NetworkCameraContent] PTZ 错误:', err.message || err);
  }
};

// 处理 PTZ 状态更新
const handlePtzStatusUpdate = (status) => {
  console.debug('[NetworkCameraContent] PTZ 状态更新:', status);
};

// 重新连接
const reconnect = () => {
  status.value = 'loading';
  loadingMessage.value = '正在重新连接...';
  errorMessage.value = '';

  // 清理旧资源
  if (sourceInstance) {
    sourceInstance.dispose();
    sourceInstance = null;
  }

  // 重新初始化
  initSource();
};

// 监听source变化
  watch(() => props.source, (newSource) => {
    if (newSource && newSource.url) {
      // 清理旧资源
      if (sourceInstance) {
        try {
          sourceInstance.dispose();
        } catch (e) {
          console.warn('[NetworkCameraContent] 释放资源失败:', e.message);
        }
        sourceInstance = null;
      }
      // 等待下一帧再初始化，确保DOM元素已更新
      nextTick(() => {
        initSource();
      });
    }
  }, { immediate: true });

onMounted(async () => {
  // 先检查低延迟支持
  await checkLowLatencySupport();

  // 异步检测 PTZ 能力（不阻塞视频播放）
  detectPtzCapability();

  if (props.source && props.source.url) {
    // 如果低延迟模式可用，会通过模板自动处理
    if (!useLowLatencyMode.value) {
      initSource();
    }
  }
});

onBeforeUnmount(() => {
  stopTargetStatusPoll();
  stopLatencyDetection();
  if (sourceInstance) {
    sourceInstance.dispose();
    sourceInstance = null;
  }
  // 清理低延迟播放器
  if (lowLatencyPlayerRef.value) {
    lowLatencyPlayerRef.value.stop?.();
  }
  // 清理抠像资源
  if (segmentationController) {
    segmentationController.stop();
    segmentationController = null;
  }
});
</script>

<style scoped>
.network-camera-content {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
}

.state-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: #fff;
  background: #1a1a1a;
}

.loading {
  color: #409eff;
}

.error {
  color: #f56c6c;
}

.empty {
  color: #909399;
}

.state-container p {
  margin: 16px 0 8px 0;
  font-size: 16px;
}

.state-container small {
  font-size: 12px;
  opacity: 0.8;
}

.player-container {
  width: 100%;
  height: 100%;
  position: relative;
  background: #000;
}

.camera-video {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.camera-video.hidden {
  position: absolute;
  top: 0;
  left: 0;
  width: 1px;
  height: 1px;
  visibility: hidden;
  pointer-events: none;
  opacity: 0;
}

.camera-canvas {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.camera-canvas.target-picking {
  cursor: crosshair;
  outline: 2px solid #ffd04b;
  outline-offset: -2px;
}

.mode-badge.target-lock {
  background: rgba(255, 208, 75, 0.9);
  color: #333;
  cursor: pointer;
}

.mode-badge.target-locked {
  background: rgba(103, 194, 58, 0.9);
  color: #fff;
  cursor: pointer;
}

.camera-canvas {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

/* PTZ 可点击视频样式 */
.camera-video.ptz-clickable {
  cursor: crosshair;
}

/* PTZ 控制提示 */
.ptz-hint {
  position: absolute;
  bottom: 28px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(0, 0, 0, 0.6);
  color: rgba(255, 255, 255, 0.7);
  padding: 2px 10px;
  border-radius: 4px;
  font-size: 11px;
  pointer-events: none;
  opacity: 0;
  transition: opacity 0.3s;
}

.player-container:hover .ptz-hint {
  opacity: 1;
}

/* 低延迟模式包裹器 */
.ll-player-wrapper {
  width: 100%;
  height: 100%;
  position: relative;
}

.ll-player-wrapper.ptz-clickable {
  cursor: crosshair;
}

.ll-player-wrapper:hover .ptz-hint {
  opacity: 1;
}

.info-overlay {
  position: absolute;
  top: 8px;
  right: 8px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  background: rgba(0, 0, 0, 0.7);
  padding: 6px 10px;
  border-radius: 4px;
  font-size: 12px;
  color: #fff;
}

.stream-info {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 200px;
}

.latency-info {
  color: #67c23a;
}

.play-mode {
  color: #409eff;
  font-size: 11px;
}

.mode-badge.low-latency {
  background: linear-gradient(135deg, #67c23a, #85ce61);
  color: #fff;
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 10px;
  font-weight: 500;
}

.mode-badge.ai-keying {
  background: linear-gradient(135deg, #e6a23c, #f0c78a);
  color: #fff;
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 10px;
  font-weight: 500;
}
</style>
