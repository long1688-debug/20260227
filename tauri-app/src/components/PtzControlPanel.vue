<template>
  <div class="ptz-control-panel">
    <h3>云台摄像机控制</h3>

    <!-- 设备选择 -->
    <div class="device-selector">
      <label>选择设备：</label>
      <select v-model="selectedDevice" @change="onDeviceChange">
        <option value="">-- 请选择 --</option>
        <option v-for="dev in devices" :key="dev" :value="dev">
          {{ dev }}
        </option>
      </select>
      <button @click="discoverDevices" :disabled="scanning">
        {{ scanning ? '扫描中...' : '扫描局域网设备' }}
      </button>
    </div>

    <!-- 发现的设备列表 -->
    <div v-if="discoveredDevices.length > 0" class="discovered-list">
      <h4>发现的设备：</h4>
      <ul>
        <li v-for="dev in discoveredDevices" :key="dev.ip">
          <span>{{ dev.name }} ({{ dev.ip }})</span>
          <button @click="registerDevice(dev)" :disabled="registering">
            注册
          </button>
        </li>
      </ul>
    </div>

    <!-- 视频画面点击控制 -->
    <div class="video-container" v-if="selectedDevice">
      <PtzVideoControl
        :device-id="selectedDevice"
        :ptz-enabled="selectedDevice !== ''"
        :hfov="120"
        :vfov="90"
        :min-zoom="1"
        :max-zoom="10"
        @ptz-move="handlePtzMove"
        @ptz-zoom="handlePtzZoom"
        @error="handlePtzError"
      >
        <video
          ref="ptzVideo"
          style="width: 100%; height: 100%; object-fit: contain;"
        ></video>
      </PtzVideoControl>
    </div>

    <!-- 云台速度调节 -->
    <div class="speed-control" :class="{ disabled: !selectedDevice || !deviceCapabilities?.supportsPtz }" style="margin: 10px 0; padding: 8px; background: #0F2035; border: 1px solid #2A3F5F; border-radius: 4px;">
      <h4>云台速度：</h4>
      <div style="display: flex; gap: 8px; align-items: center; font-size: 12px; color: #AAAAAA;">
        <label>速度：</label>
        <input
          type="range"
          v-model="ptzSpeed"
          min="0.1"
          max="1.0"
          step="0.1"
          :disabled="!selectedDevice || !deviceCapabilities?.supportsPtz"
          style="flex: 1;"
        />
        <span>{{ ptzSpeed.toFixed(1) }}</span>
      </div>
    </div>

    <!-- 方向控制面板 -->
    <div class="direction-controls" :class="{ disabled: !selectedDevice || !deviceCapabilities?.supportsContinuousMove }">
      <div class="control-row">
        <button @mousedown="startMove('up_left')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↖
        </button>
        <button @mousedown="startMove('up')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↑
        </button>
        <button @mousedown="startMove('up_right')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↗
        </button>
      </div>
      <div class="control-row">
        <button @mousedown="startMove('left')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ←
        </button>
        <button class="stop-btn" @click="stopAll" :disabled="!selectedDevice" :title="!selectedDevice ? '请先选择设备' : ''">
          ⏹
        </button>
        <button @mousedown="startMove('right')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          →
        </button>
      </div>
      <div class="control-row">
        <button @mousedown="startMove('down_left')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↙
        </button>
        <button @mousedown="startMove('down')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↓
        </button>
        <button @mousedown="startMove('down_right')" @mouseup="stopMove" @mouseleave="stopMove" :disabled="!selectedDevice || !deviceCapabilities?.supportsContinuousMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsContinuousMove ? '设备不支持连续移动' : '')">
          ↘
        </button>
      </div>
    </div>

    <!-- 变焦控制 -->
    <div class="zoom-controls" :class="{ disabled: !selectedDevice || !deviceCapabilities?.supportsZoom }">
      <label>变焦：</label>
      <input
        type="range"
        v-model="zoomLevel"
        min="1"
        max="10"
        step="0.5"
        @input="onZoomChange"
        :disabled="!selectedDevice || !deviceCapabilities?.supportsZoom"
      />
      <span>{{ zoomLevel }}x</span>
    </div>

    <!-- 预置位控制 -->
    <div class="preset-controls" :class="{ disabled: !selectedDevice || !deviceCapabilities?.supportsPresets }">
      <h4>预置位：</h4>
      <div class="preset-buttons">
        <button v-for="i in 5" :key="i" @click="gotoPreset(i.toString())" :disabled="!selectedDevice || !deviceCapabilities?.supportsPresets" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsPresets ? '设备不支持预置位' : '')">
          预置位 {{ i }}
        </button>
      </div>
      <div class="preset-actions" style="margin-top: 8px; display: flex; gap: 6px;">
        <input v-model="newPresetName" placeholder="输入预置位名称" :disabled="!selectedDevice || !deviceCapabilities?.supportsPresets" style="flex: 1; padding: 4px 8px; font-size: 12px; background: #0A1525; color: #FFFFFF; border: 1px solid #2A3F5F; border-radius: 4px;">
        <button @click="setPreset" :disabled="!selectedDevice || !deviceCapabilities?.supportsPresets" style="padding: 4px 10px; font-size: 12px; background: #67c23a; color: #fff; border: 1px solid #67c23a; border-radius: 4px; cursor: pointer;" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsPresets ? '设备不支持预置位' : '')">
          保存当前位置
        </button>
        <button @click="deletePreset" :disabled="!selectedDevice || !deviceCapabilities?.supportsPresets" style="padding: 4px 10px; font-size: 12px; background: #f56c6c; color: #fff; border: 1px solid #f56c6c; border-radius: 4px; cursor: pointer;" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsPresets ? '设备不支持预置位' : '')">
          删除选中预置位
        </button>
      </div>
    </div>

    <!-- 相对移动微调 -->
    <div class="fine-tune" :class="{ disabled: !selectedDevice || !deviceCapabilities?.supportsRelativeMove }">
      <h4>微调：</h4>
      <div style="margin-bottom: 8px; display: flex; gap: 8px; align-items: center; font-size: 12px; color: #AAAAAA;">
        <label>微调步长：</label>
        <input
          type="range"
          v-model="fineTuneStep"
          min="0.05"
          max="0.5"
          step="0.05"
          :disabled="!selectedDevice || !deviceCapabilities?.supportsRelativeMove"
          style="flex: 1;"
        />
        <span>{{ fineTuneStep.toFixed(2) }}</span>
      </div>
      <div class="tune-buttons">
        <button @click="relativeMove(fineTuneStep, 0, 0)" :disabled="!selectedDevice || !deviceCapabilities?.supportsRelativeMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsRelativeMove ? '设备不支持相对移动' : '')">右移</button>
        <button @click="relativeMove(-fineTuneStep, 0, 0)" :disabled="!selectedDevice || !deviceCapabilities?.supportsRelativeMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsRelativeMove ? '设备不支持相对移动' : '')">左移</button>
        <button @click="relativeMove(0, -fineTuneStep, 0)" :disabled="!selectedDevice || !deviceCapabilities?.supportsRelativeMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsRelativeMove ? '设备不支持相对移动' : '')">上移</button>
        <button @click="relativeMove(0, fineTuneStep, 0)" :disabled="!selectedDevice || !deviceCapabilities?.supportsRelativeMove" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsRelativeMove ? '设备不支持相对移动' : '')">下移</button>
        <button @click="relativeMove(0, 0, fineTuneStep)" :disabled="!selectedDevice || !deviceCapabilities?.supportsZoom" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsZoom ? '' : '设备不支持变焦')">放大</button>
        <button @click="relativeMove(0, 0, -fineTuneStep)" :disabled="!selectedDevice || !deviceCapabilities?.supportsZoom" :title="!selectedDevice ? '请先选择设备' : (!deviceCapabilities?.supportsZoom ? '' : '设备不支持变焦')">缩小</button>
      </div>
    </div>

    <!-- 未选择设备提示 -->
    <div class="no-device-hint" v-if="!selectedDevice">
      <p>👆 请先选择或注册云台摄像机设备</p>
    </div>

    <!-- 状态信息 -->
    <div class="status-info" v-if="statusMessage">
      <p :class="{ error: isError }">{{ statusMessage }}</p>
    </div>

    <!-- 设备能力信息 -->
    <div class="device-capabilities" v-if="selectedDevice && deviceCapabilities">
      <h4>设备能力：</h4>
      <div style="font-size: 12px; color: #AAAAAA; line-height: 1.6;">
        <p>支持云台控制：{{ deviceCapabilities.supportsPtz ? '是' : '否' }}</p>
        <p>支持预置位：{{ deviceCapabilities.supportsPresets ? '是' : '否' }}</p>
        <p>支持变焦：{{ deviceCapabilities.supportsZoom ? '是' : '否' }}</p>
        <p>支持连续移动：{{ deviceCapabilities.supportsContinuousMove ? '是' : '否' }}</p>
        <p>支持相对移动：{{ deviceCapabilities.supportsRelativeMove ? '是' : '否' }}</p>
        <p>支持巡航：{{ deviceCapabilities.supportsCruise ? '是' : '否' }}</p>
        <p>支持AI跟踪：{{ deviceCapabilities.supportsAiTracking ? '是' : '否' }}</p>
      </div>
    </div>

    <!-- 巡航路径设置 -->
    <div class="cruise-control" v-if="selectedDevice && deviceCapabilities?.supportsCruise">
      <h4>巡航路径：</h4>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px;">
        <input
          v-model="cruiseName"
          placeholder="输入巡航名称"
          style="flex: 1; min-width: 200px; padding: 4px 8px; font-size: 12px; background: #0A1525; color: #FFFFFF; border: 1px solid #2A3F5F; border-radius: 4px;"
        />
        <button @click="startCruise" style="padding: 4px 10px; font-size: 12px; background: #67c23a; color: #fff; border: 1px solid #67c23a; border-radius: 4px; cursor: pointer;">
          开始巡航
        </button>
        <button @click="stopCruise" style="padding: 4px 10px; font-size: 12px; background: #f56c6c; color: #fff; border: 1px solid #f56c6c; border-radius: 4px; cursor: pointer;">
          停止巡航
        </button>
      </div>
      <div style="margin-bottom: 8px;">
        <button @click="addPresetToCruise" style="padding: 4px 10px; font-size: 12px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;">
          添加当前位置到巡航
        </button>
        <button @click="clearCruisePath" style="padding: 4px 10px; font-size: 12px; background: #909399; color: #fff; border: 1px solid #909399; border-radius: 4px; cursor: pointer;">
          清空巡航路径
        </button>
      </div>
      <div style="font-size: 12px; color: #AAAAAA;">
        <p>巡航路径：{{ cruisePath.length > 0 ? cruisePath.join(' → ') : '空' }}</p>
      </div>
    </div>

    <!-- 手动输入RTSP地址 -->
    <div class="manual-rtsp-input" v-if="selectedDevice">
      <h4>手动设置RTSP地址:</h4>
      <div class="input-group">
        <input
          type="text"
          v-model="manualRtspUrl"
          placeholder="例如: rtsp://192.168.1.100:554/stream1"
          class="rtsp-url-input"
        />
        <button @click="setManualRtspUrl" class="set-rtsp-btn">设置</button>
      </div>
    </div>

    <!-- 设备自定义配置 -->
    <div class="device-custom-config" v-if="selectedDevice" style="margin-top: 10px; padding: 8px; background: #0F2035; border: 1px solid #2A3F5F; border-radius: 4px;">
      <h4>自定义ONVIF配置：</h4>
      <div style="display: flex; gap: 12px; flex-wrap: wrap;">
        <div style="flex: 1; min-width: 200px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">ONVIF端口：</label>
          <input
            v-model.number="customOnvifPort"
            type="number"
            placeholder="默认: 80"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: #0A1525; color: #FFFFFF; border: 1px solid #2A3F5F; border-radius: 4px;"
          />
        </div>
        <div style="flex: 1; min-width: 200px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">ONVIF路径：</label>
          <input
            v-model="customOnvifPath"
            type="text"
            placeholder="默认: /onvif/device_service"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: #0A1525; color: #FFFFFF; border: 1px solid #2A3F5F; border-radius: 4px;"
          />
        </div>
      </div>
      <button
        @click="saveCustomConfig"
        style="margin-top: 8px; padding: 4px 10px; font-size: 12px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;"
      >
        保存配置
      </button>
    </div>

    <AiTrackingPanel 
      v-if="selectedDevice && deviceCapabilities?.supportsAiTracking" 
      :selected-device="selectedDevice"
      @status-change="onAiTrackingStatusChange"
    />
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import flvjs from 'flv.js'
import PtzVideoControl from './PtzVideoControl.vue'
import AiTrackingPanel from './AiTrackingPanel.vue'
import { usePtzStore } from '@/composables/usePtzStore'

const ptzStore = usePtzStore()

const selectedDevice = ref('')
const devices = ref([])
const discoveredDevices = ref([])
const scanning = ref(false)
const registering = ref(false)
const zoomLevel = ref(3.0)
const isBusy = ref(false)
const ptzSpeed = ref(0.5)
const fineTuneStep = ref(0.1)
const statusMessage = ref('')
const deviceCapabilities = ref(null)
const customOnvifPort = ref(80)
const customOnvifPath = ref('/onvif/device_service')
const isError = ref(false)
const cruiseName = ref('')
const cruisePath = ref([])
const ptzVideo = ref(null)
let videoStream = null
let flvPlayer = null
let currentStreamId = null
const manualRtspUrl = ref('')
const newPresetName = ref('')
const selectedPresetToken = ref('')

// 🎯 同步 selectedDevice 到全局 store（让 VideoPreview 也能感知）
watch(selectedDevice, (newVal) => {
  ptzStore.setActiveDevice(newVal)
  if (newVal) {
    ptzStore.setDevices(devices.value)
  }
})

// 🎯 监听全局 store 中的设备切换（外部组件切换设备时同步回来）
watch(() => ptzStore.activeDeviceId, (newId) => {
  if (newId && newId !== selectedDevice.value && devices.value.includes(newId)) {
    selectedDevice.value = newId
    onDeviceChange()
  }
})

// 加载已注册设备列表
async function loadDevices() {
  try {
    devices.value = await invoke('ptz_list_devices')
    ptzStore.setDevices(devices.value)
    if (devices.value.length > 0 && !selectedDevice.value) {
      selectedDevice.value = devices.value[0]
    }
  } catch (err) {
    showStatus('加载设备列表失败: ' + err.message, true)
  }
}

// 扫描局域网设备
async function discoverDevices() {
  scanning.value = true
  showStatus('正在扫描...', false)

  try {
    const found = await invoke('onvif_discover_devices', { timeoutSecs: 3 })
    discoveredDevices.value = found
    showStatus(`发现 ${found.length} 个设备`, false)
  } catch (err) {
    showStatus('扫描失败: ' + err.message, true)
  } finally {
    scanning.value = false
  }
}

// 注册设备
async function registerDevice(dev) {
  registering.value = true
  showStatus('正在注册设备...', false)

  try {
    // 使用新的统一注册命令，同时获取RTSP地址
    const result = await invoke('register_onvif_device_with_rtsp', {
      deviceName: dev.name,
      ip: dev.ip,
      port: dev.port || 80,
      path: dev.path || '/onvif/device_service',
      username: dev.username || 'admin',
      password: dev.password || 'admin',
      profileToken: dev.profileToken || 'profile_1'
    })

    if (result.registered) {
      showStatus(`设备注册成功: ${result.device_id}${result.rtsp_url ? ' 并获取了RTSP地址' : ' 但未能获取RTSP地址'}`, false)
      await loadDevices()
      discoveredDevices.value = discoveredDevices.value.filter(d => d.ip !== dev.ip)

      // 如果注册成功，自动选择该设备
      selectedDevice.value = result.device_id

      // 如果获取到了RTSP地址，尝试播放视频流
      if (result.rtsp_url) {
        await playVideoStream(result.device_id)
      }
    } else {
      showStatus('设备注册失败', true)
    }
  } catch (err) {
    showStatus('注册失败: ' + err.message, true)
    console.error('注册失败详情:', err)

    // 尝试使用默认端口和Token的其他组合
    try {
      showStatus('尝试其他端口组合...', false)
      const result = await invoke('register_onvif_device_with_rtsp', {
        deviceName: dev.name,
        ip: dev.ip,
        port: 2000,
        path: '/onvif/device_service',
        username: 'admin',
        password: 'admin',
        profileToken: 'Profile_1'
      })

      if (result.registered) {
        showStatus(`设备注册成功: ${result.device_id}`, false)
        await loadDevices()
        discoveredDevices.value = discoveredDevices.value.filter(d => d.ip !== dev.ip)
        selectedDevice.value = result.device_id
      }
    } catch (err2) {
      console.error('二次注册失败:', err2)
    }
  } finally {
    registering.value = false
  }
}

// 获取设备的RTSP流地址
async function getRtspStreamUrl(deviceId) {
  try {
    // 首先尝试获取已设置的RTSP URL
    try {
      const savedRtspUrl = await invoke('get_device_rtsp_url', {
        device_id: deviceId
      })
      return savedRtspUrl
    } catch (savedErr) {
      // 如果没有预设的RTSP URL，尝试通过ONVIF获取
      console.log('未找到预设的RTSP地址，尝试通过ONVIF获取')
    }

    // 通过ONVIF协议获取RTSP流地址
    const streamUri = await invoke('get_onvif_stream_uri', {
      device_id: deviceId
    })

    return streamUri.uri
  } catch (err) {
    console.warn(`通过ONVIF获取RTSP地址失败: ${err}`)
    showStatus('无法通过ONVIF获取RTSP地址，需要手动输入', true)
    return null
  }
}

// 播放视频流
async function playVideoStream(deviceId) {
  if (!ptzVideo.value) return

  // 停止当前流
  await stopVideoStream()

  // 尝试获取RTSP流地址
  const rtspUrl = await getRtspStreamUrl(deviceId)
  if (!rtspUrl) {
    showStatus('无法获取视频流地址，请手动配置', true)
    return
  }

  try {
    // 使用新版 proxy_network_stream 命令替代旧版 start_rtsp_stream_proxy
    const result = await invoke('proxy_network_stream', {
      streamUrl: rtspUrl,
      streamId: selectedDevice.value,
      streamType: 'NetworkCamera',
      options: {}
    })

    // 将新版返回格式映射为旧版格式
    const streamResponse = {
      streamId: result.id,
      flvUrl: result.flv_url,
      streamUrl: result.flv_url,
      wsFlvUrl: result.ws_flv_url,
      webrtcUrl: result.webrtc_url
    }

    currentStreamId = streamResponse.streamId || selectedDevice.value
    const flvUrl = streamResponse.flvUrl || streamResponse.streamUrl

    if (!flvUrl) {
      throw new Error('未获取到可播放的流地址')
    }

    if (flvjs.isSupported()) {
      if (flvPlayer) {
        try {
          flvPlayer.destroy()
        } catch (destroyError) {
          console.warn('销毁旧FLV播放器失败:', destroyError)
        }
        flvPlayer = null
      }

      flvPlayer = flvjs.createPlayer({
        type: 'flv',
        url: flvUrl,
        isLive: true,
        hasAudio: true,
        hasVideo: true,
        enableStashBuffer: true,
        stashInitialSize: 128
      })
      flvPlayer.attachMediaElement(ptzVideo.value)
      flvPlayer.load()
      await ptzVideo.value.play()
    } else {
      ptzVideo.value.src = flvUrl
      await ptzVideo.value.play()
    }
  } catch (err) {
    console.error('启动RTSP流失败:', err)
    showStatus('启动视频流失败: ' + err.message, true)
  }
}

// 停止视频流
async function stopVideoStream() {
  if (flvPlayer) {
    try {
      flvPlayer.destroy()
    } catch (destroyError) {
      console.warn('销毁FLV播放器失败:', destroyError)
    }
    flvPlayer = null
  }

  if (ptzVideo.value) {
    ptzVideo.value.pause()
    ptzVideo.value.src = ''
  }

  if (currentStreamId) {
    try {
      await invoke('stop_stream_proxy', { streamId: currentStreamId })
    } catch (err) {
      console.warn('停止RTSP代理失败:', err)
    }
    currentStreamId = null
  }

  if (videoStream) {
    try {
      videoStream.close()
    } catch (closeError) {
      console.warn('关闭旧流失败:', closeError)
    }
    videoStream = null
  }
}

// 手动设置RTSP地址
async function setManualRtspUrl() {
  if (!selectedDevice.value) {
    showStatus('请先选择设备', true)
    return
  }

  if (!manualRtspUrl.value.trim()) {
    showStatus('请输入RTSP地址', true)
    return
  }

  try {
    await invoke('set_device_rtsp_url', {
      device_id: selectedDevice.value,
      rtsp_url: manualRtspUrl.value.trim()
    })

    showStatus('RTSP地址设置成功，正在刷新视频流...', false)

    // 刷新视频流
    await playVideoStream(selectedDevice.value)
  } catch (err) {
    showStatus('设置RTSP地址失败: ' + err.message, true)
  }
}

// PTZ 点击移动处理
async function handlePtzMove(event) {
  if (!selectedDevice.value || isBusy.value) return

  isBusy.value = true
  try {
    const result = await invoke('ptz_move_absolute', {
      deviceId: selectedDevice.value,
      pan: event.pan,
      tilt: event.tilt,
      zoom: zoomLevel.value,
      hfov: event.hfov || 120.0,
      vfov: event.vfov || 90.0
    })
    if (result && result.success) {
      showStatus(`云台移动到位置: Pan=${result.pan.toFixed(2)}, Tilt=${result.tilt.toFixed(2)}, Zoom=${result.zoom.toFixed(1)}x`, false)
    } else {
      showStatus('控制失败: 未知错误', true)
    }
  } catch (err) {
    showStatus('控制失败: ' + err.message, true)
    console.error('PTZ移动错误详情:', err)
  } finally {
    setTimeout(() => {
      isBusy.value = false
    }, 500)
  }
}

// PTZ 画框变焦处理
async function handlePtzZoom(event) {
  if (!selectedDevice.value || isBusy.value) return

  isBusy.value = true
  try {
    await invoke('ptz_zoom_to_region', {
      deviceId: selectedDevice.value,
      pan: event.pan,
      tilt: event.tilt,
      zoom: event.zoom,
      hfov: event.hfov || 120.0,
      vfov: event.vfov || 90.0
    })
    showStatus(`云台已变焦`, false)
  } catch (err) {
    showStatus('变焦失败: ' + err.message, true)
  } finally {
    setTimeout(() => {
      isBusy.value = false
    }, 500)
  }
}

// PTZ 错误处理
function handlePtzError(err) {
  if (err) {
    showStatus(err.message, true)
  }
}

// 开始连续移动
async function startMove(direction) {
  if (!selectedDevice.value) return

  const baseSpeed = ptzSpeed.value
  const moves = {
    up: [0, baseSpeed, 0],
    down: [0, -baseSpeed, 0],
    left: [-baseSpeed, 0, 0],
    right: [baseSpeed, 0, 0],
    up_left: [-baseSpeed, baseSpeed, 0],
    up_right: [baseSpeed, baseSpeed, 0],
    down_left: [-baseSpeed, -baseSpeed, 0],
    down_right: [baseSpeed, -baseSpeed, 0]
  }

  const [pan, tilt, zoom] = moves[direction] || [0, 0, 0]

  try {
    await invoke('ptz_continuous_move', {
      deviceId: selectedDevice.value,
      pan,
      tilt,
      zoom
    })
  } catch (err) {
    showStatus('移动失败: ' + err.message, true)
  }
}

// 停止移动
async function stopMove() {
  if (!selectedDevice.value) return

  try {
    await invoke('ptz_stop', {
      deviceId: selectedDevice.value
    })
  } catch (err) {
    console.error('停止失败:', err)
    showStatus('停止失败: ' + err.message, true)
  }
}

// 完全停止
async function stopAll() {
  try {
    await stopMove()
    showStatus('云台已停止', false)
  } catch (err) {
    console.error('完全停止失败:', err)
  }
}

// 变焦控制
async function onZoomChange() {
  if (!selectedDevice.value) return

  try {
    await invoke('ptz_absolute_zoom', {
      deviceId: selectedDevice.value,
      zoom: zoomLevel.value
    })
    showStatus(`已变焦到 ${zoomLevel.value}x`, false)
  } catch (err) {
    console.error('变焦失败:', err)
    showStatus('变焦失败: ' + err.message, true)
  }
}

// 预置位调用
async function gotoPreset(token) {
  if (!selectedDevice.value) return
  selectedPresetToken.value = token

  try {
    await invoke('ptz_goto_preset', {
      deviceId: selectedDevice.value,
      presetToken: token
    })
    showStatus(`已切换到预置位 ${token}`, false)
  } catch (err) {
    showStatus('预置位切换失败: ' + err.message, true)
  }
}

// 设置预置位
async function setPreset() {
  if (!selectedDevice.value || !newPresetName.value.trim()) {
    showStatus('请输入预置位名称', true)
    return
  }

  try {
    const token = await invoke('ptz_set_preset', {
      deviceId: selectedDevice.value,
      presetName: newPresetName.value.trim()
    })
    showStatus(`已保存预置位: ${newPresetName.value} (Token: ${token})`, false)
    newPresetName.value = ''
  } catch (err) {
    showStatus('保存预置位失败: ' + err.message, true)
  }
}

// 删除预置位
async function deletePreset() {
  if (!selectedDevice.value || !selectedPresetToken.value) {
    showStatus('请先选择要删除的预置位', true)
    return
  }

  try {
    await invoke('ptz_delete_preset', {
      deviceId: selectedDevice.value,
      presetToken: selectedPresetToken.value
    })
    showStatus(`已删除预置位: ${selectedPresetToken.value}`, false)
    selectedPresetToken.value = ''
  } catch (err) {
    showStatus('删除预置位失败: ' + err.message, true)
  }
}

// 相对移动
async function relativeMove(pan, tilt, zoom) {
  if (!selectedDevice.value) return

  try {
    await invoke('ptz_relative_move', {
      deviceId: selectedDevice.value,
      pan,
      tilt,
      zoom
    })
    showStatus('微调完成', false)
  } catch (err) {
    showStatus('微调失败: ' + err.message, true)
  }
}

// 获取设备能力
async function getDeviceCapabilities(deviceId) {
  if (!deviceId) return null

  try {
    const result = await invoke('check_ptz_capability', {
      device_id: deviceId
    })
    
    if (!result.has_ptz) {
      showStatus('⚠️ 设备不支持PTZ云台控制', true)
    }
    
    return {
      supportsPtz: result.has_ptz,
      supportsPresets: result.has_ptz,
      supportsZoom: result.has_ptz,
      supportsContinuousMove: result.has_ptz,
      supportsRelativeMove: result.has_ptz,
      supportsCruise: false,
      supportsAiTracking: false,
      ptzServiceUrl: result.ptz_service_url || ''
    }
  } catch (err) {
    console.warn('获取设备能力失败:', err)
    showStatus('⚠️ 获取设备能力失败，部分功能可能不可用', true)
    return {
      supportsPtz: false,
      supportsPresets: false,
      supportsZoom: false,
      supportsContinuousMove: false,
      supportsRelativeMove: false,
      supportsCruise: false,
      supportsAiTracking: false,
      ptzServiceUrl: ''
    }
  }
}

// 设备变更
async function onDeviceChange() {
  showStatus(`已切换到设备: ${selectedDevice.value}`, false)

  // 获取设备能力
  if (selectedDevice.value) {
    deviceCapabilities.value = await getDeviceCapabilities(selectedDevice.value)
    await playVideoStream(selectedDevice.value)
  } else {
    deviceCapabilities.value = null
    stopVideoStream()
  }
}

// 保存自定义ONVIF配置
async function saveCustomConfig() {
  if (!selectedDevice.value) return

  try {
    await invoke('set_device_onvif_config', {
      deviceId: selectedDevice.value,
      port: customOnvifPort.value,
      path: customOnvifPath.value
    })
    showStatus('ONVIF配置已保存', false)
  } catch (err) {
    showStatus('保存配置失败: ' + err.message, true)
  }
}

// 添加当前位置到巡航路径
async function addPresetToCruise() {
  if (!selectedDevice.value) return

  try {
    // 获取当前位置
    const currentPosition = await invoke('ptz_get_current_position', {
      deviceId: selectedDevice.value
    })

    cruisePath.value.push(`位置 ${cruisePath.value.length + 1}`)
    showStatus('已添加当前位置到巡航路径', false)
  } catch (err) {
    showStatus('添加巡航位置失败: ' + err.message, true)
  }
}

// 开始巡航
async function startCruise() {
  if (!selectedDevice.value || cruisePath.value.length === 0) {
    showStatus('请先添加巡航位置', true)
    return
  }

  try {
    await invoke('ptz_start_cruise', {
      deviceId: selectedDevice.value,
      cruiseName: cruiseName.value || '默认巡航',
      cruisePath: cruisePath.value
    })
    showStatus('巡航已开始', false)
  } catch (err) {
    showStatus('开始巡航失败: ' + err.message, true)
  }
}

// 停止巡航
async function stopCruise() {
  if (!selectedDevice.value) return

  try {
    await invoke('ptz_stop_cruise', {
      deviceId: selectedDevice.value
    })
    showStatus('巡航已停止', false)
  } catch (err) {
    showStatus('停止巡航失败: ' + err.message, true)
  }
}

// 清空巡航路径
function clearCruisePath() {
  cruisePath.value = []
  showStatus('巡航路径已清空', false)
}

// AI跟踪状态变化回调
function onAiTrackingStatusChange(status) {
  console.log('[PtzControlPanel] AI跟踪状态变化:', status)
}

// 显示状态消息
function showStatus(msg, error = false) {
  statusMessage.value = msg
  isError.value = error
  if (!error) {
    setTimeout(() => {
      statusMessage.value = ''
    }, 3000)
  }
}

// 组件挂载时加载设备
onMounted(async () => {
  await loadDevices()
  // 如果有默认设备，获取其能力信息
  if (selectedDevice.value) {
    deviceCapabilities.value = await getDeviceCapabilities(selectedDevice.value)
  }
})

// 组件卸载时清理资源
onUnmounted(() => {
  stopVideoStream()
  if (selectedDevice.value) {
    stopMove()
  }
})
</script>

<style scoped>
.ptz-control-panel {
  padding: 10px;
  max-width: 800px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 10px;
  background: #0A1525;
  flex: 1;
  min-height: 0;
  height: 100%;
  overflow-y: auto;
}

.ptz-control-panel h3 {
  font-size: 14px;
  font-weight: 600;
  margin: 0 0 10px 0;
  color: #FFFFFF;
}

.ptz-control-panel h4 {
  font-size: 13px;
  font-weight: 500;
  margin: 0 0 6px 0;
  color: #AAAAAA;
}

.device-selector {
  margin-bottom: 10px;
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 12px;
  color: #AAAAAA;
}

.device-selector select {
  flex: 1;
  padding: 4px 8px;
  font-size: 12px;
  background: #0F2035;
  color: #FFFFFF;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.device-selector button {
  padding: 4px 10px;
  font-size: 12px;
  background: #409eff;
  color: #fff;
  border: 1px solid #409eff;
  border-radius: 4px;
  cursor: pointer;
  white-space: nowrap;
}

.device-selector button:hover:not(:disabled) {
  background: #66b1ff;
  border-color: #66b1ff;
}

.device-selector button:disabled {
  background: #909399;
  border-color: #909399;
  cursor: not-allowed;
}

.discovered-list {
  margin: 10px 0;
  padding: 8px;
  background: #0F2035;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.discovered-list h4 {
  margin: 0 0 6px 0;
}

.discovered-list ul {
  list-style: none;
  padding: 0;
  margin: 0;
}

.discovered-list li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 6px 8px;
  border-bottom: 1px solid #2A3F5F;
}

.discovered-list li:last-child {
  border-bottom: none;
}

.manual-registration {
  margin: 10px 0;
  padding: 8px;
  background: #0F2035;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.registration-form {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.form-group {
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 12px;
  color: #AAAAAA;
}

.form-group label {
  width: 80px;
  font-weight: 500;
}

.form-group input {
  flex: 1;
  padding: 4px 8px;
  font-size: 12px;
  background: #0A1525;
  color: #FFFFFF;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.form-actions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
  margin-top: 6px;
}

.form-actions button {
  padding: 4px 10px;
  font-size: 12px;
  background: #409eff;
  color: #fff;
  border: 1px solid #409eff;
  border-radius: 4px;
  cursor: pointer;
  white-space: nowrap;
}

.form-actions button:hover:not(:disabled) {
  background: #66b1ff;
  border-color: #66b1ff;
}

.form-actions button:disabled {
  background: #909399;
  border-color: #909399;
  cursor: not-allowed;
}

.discovered-list li {
  margin: 4px 0;
  background: #0A1525;
  color: #FFFFFF;
  font-size: 12px;
  border-radius: 4px;
}

.discovered-list li button {
  padding: 2px 8px;
  font-size: 11px;
  background: #409eff;
  color: #fff;
  border: 1px solid #409eff;
  border-radius: 3px;
  cursor: pointer;
}

.video-container {
  margin: 10px 0;
  padding: 8px;
  background: #0F2035;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.direction-controls {
  margin: 10px 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.control-row {
  display: flex;
  gap: 6px;
}

.control-row button {
  width: 42px;
  height: 42px;
  font-size: 16px;
  cursor: pointer;
  border: 1px solid #409eff;
  border-radius: 4px;
  background: #1A2A3A;
  color: #409eff;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  justify-content: center;
}

.control-row button:hover {
  background: #409eff;
  color: #fff;
}

.control-row button:active {
  background: #337ecc;
  color: #fff;
  transform: scale(0.95);
}

.stop-btn {
  background: #f56c6c !important;
  color: white !important;
  border-color: #f56c6c !important;
}

.stop-btn:hover {
  background: #f78989 !important;
  border-color: #f78989 !important;
}

.zoom-controls {
  margin: 10px 0;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: #AAAAAA;
}

.zoom-controls input[type="range"] {
  flex: 1;
}

.zoom-controls span {
  font-size: 12px;
  color: #FFFFFF;
  min-width: 30px;
  text-align: right;
}

.preset-controls,
.fine-tune {
  margin: 10px 0;
  padding: 8px;
  background: #0F2035;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
}

.preset-buttons,
.tune-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 6px;
}

.preset-buttons button,
.tune-buttons button {
  padding: 4px 10px;
  font-size: 11px;
  border: 1px solid #409eff;
  border-radius: 3px;
  background: #fff;
  color: #409eff;
  cursor: pointer;
  transition: all 0.2s;
}

.preset-buttons button:hover,
.tune-buttons button:hover {
  background: #409eff;
  color: #fff;
}

.status-info {
  margin-top: 8px;
  padding: 6px 10px;
  border-radius: 4px;
  background: #0F2035;
  border: 1px solid #2A3F5F;
  font-size: 12px;
}

.status-info p {
  margin: 0;
  color: #67c23a;
}

.status-info p.error {
  color: #f56c6c;
}

.no-device-hint {
  margin: 10px 0;
  padding: 10px;
  background: #1a2a4a;
  border: 1px solid #409eff;
  border-radius: 4px;
  text-align: center;
}

.no-device-hint p {
  margin: 0;
  color: #409eff;
  font-size: 12px;
}

.direction-controls.disabled button,
.preset-buttons button:disabled,
.tune-buttons button:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.direction-controls.disabled button:hover,
.preset-buttons button:disabled:hover,
.tune-buttons button:disabled:hover {
  background: #1A2A3A;
  color: #409eff;
}

.speed-control.disabled input[type="range"],
.zoom-controls.disabled input[type="range"],
.fine-tune.disabled input[type="range"] {
  opacity: 0.3;
  cursor: not-allowed;
}

.preset-controls.disabled input,
.preset-controls.disabled button {
  opacity: 0.3;
  cursor: not-allowed;
}

.manual-rtsp-input {
  margin-top: 10px;
  padding: 8px 10px;
  border: 1px solid #2A3F5F;
  border-radius: 4px;
  background: #0F2035;
}

.manual-rtsp-input h4 {
  margin-top: 0;
  margin-bottom: 6px;
  color: #AAAAAA;
  font-size: 12px;
}

.input-group {
  display: flex;
  gap: 6px;
  align-items: center;
}

.rtsp-url-input {
  flex: 1;
  padding: 4px 8px;
  border: 1px solid #2A3F5F;
  border-radius: 3px;
  font-size: 12px;
  background: #0A1525;
  color: #FFFFFF;
}

.rtsp-url-input:focus {
  outline: none;
  border-color: #409eff;
}

.set-rtsp-btn {
  padding: 4px 12px;
  background: #67c23a;
  color: white;
  border: 1px solid #67c23a;
  border-radius: 3px;
  cursor: pointer;
  font-size: 12px;
}

.set-rtsp-btn:hover {
  background: #85ce61;
  border-color: #85ce61;
}
</style>
