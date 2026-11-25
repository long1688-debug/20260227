<template>
  <div class="ptz-control-panel">
    <h3>云台摄像机控制</h3>

    <!-- 设备选择 -->
    <div class="device-selector">
      <label>选择设备：</label>
      <select v-model="selectedDevice">
        <option value="">
          -- 请选择 --
        </option>
        <option
          v-for="dev in devices"
          :key="dev"
          :value="dev"
        >
          {{ dev }}
        </option>
      </select>
      <button
        :disabled="scanning"
        @click="discoverDevices"
      >
        {{ scanning ? '扫描中...' : '扫描局域网设备' }}
      </button>
    </div>

    <!-- 发现的设备列表 -->
    <div
      v-if="discoveredDevices.length > 0"
      class="discovered-list"
    >
      <h4>发现的设备：</h4>
      <ul>
        <li
          v-for="dev in discoveredDevices"
          :key="dev.ip"
        >
          <span>{{ dev.name }} ({{ dev.ip }})</span>
          <button
            :disabled="registering"
            @click="registerDevice(dev)"
          >
            注册
          </button>
        </li>
      </ul>
    </div>



    <!-- 云台速度调节 -->
    <div
      class="speed-control"
      :class="{ disabled: !selectedDevice }"
      style="margin: 10px 0; padding: 8px; background: var(--oem-panel-bg-2, #0E1522); border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
    >
      <h4>云台速度：</h4>
      <div style="display: flex; gap: 8px; align-items: center; font-size: 12px; color: #AAAAAA;">
        <label>速度：</label>
        <input
          v-model="ptzSpeed"
          type="range"
          min="0.1"
          max="1.0"
          step="0.1"
          :disabled="!selectedDevice"
          style="flex: 1;"
        >
        <span>{{ Number(ptzSpeed).toFixed(1) }}</span>
      </div>
    </div>

    <!-- 方向控制面板 -->
    <div
      class="direction-controls"
      :class="{ disabled: !selectedDevice }"
    >
      <div class="control-row">
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('up_left')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('up_left')"
          @touchend.prevent="stopMove"
        >
          ↖
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('up')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('up')"
          @touchend.prevent="stopMove"
        >
          ↑
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('up_right')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('up_right')"
          @touchend.prevent="stopMove"
        >
          ↗
        </button>
      </div>
      <div class="control-row">
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('left')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('left')"
          @touchend.prevent="stopMove"
        >
          ←
        </button>
        <button
          class="home-btn"
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : '复位到初始位置'"
          @click="resetToHome"
        >
          ⌂
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('right')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('right')"
          @touchend.prevent="stopMove"
        >
          →
        </button>
      </div>
      <div class="control-row">
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('down_left')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('down_left')"
          @touchend.prevent="stopMove"
        >
          ↙
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('down')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('down')"
          @touchend.prevent="stopMove"
        >
          ↓
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @mousedown="startMove('down_right')"
          @mouseup="stopMove"
          @mouseleave="stopMove"
          @touchstart.prevent="startMove('down_right')"
          @touchend.prevent="stopMove"
        >
          ↘
        </button>
      </div>
    </div>

    <!-- 变焦控制 -->
    <div
      class="zoom-controls"
      :class="{ disabled: !selectedDevice }"
    >
      <label>变焦：</label>
      <input
        v-model="zoomLevel"
        type="range"
        min="1"
        max="10"
        step="0.5"
        :disabled="!selectedDevice"
        @input="onZoomChange"
      >
      <span>{{ zoomLevel }}x</span>
    </div>

    <!-- 聚焦控制 -->
    <div
      class="focus-controls"
      :class="{ disabled: !selectedDevice }"
      style="margin: 10px 0; padding: 8px; background: var(--oem-panel-bg-2, #0E1522); border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
    >
      <h4>聚焦控制：</h4>
      <div style="display: flex; gap: 6px; align-items: center; flex-wrap: wrap;">
        <button
          :disabled="!selectedDevice"
          style="padding: 6px 12px; font-size: 14px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;"
          title="近焦"
          @mousedown="startFocus(-ptzSpeed)"
          @mouseup="stopFocus"
          @mouseleave="stopFocus"
          @touchstart.prevent="startFocus(-ptzSpeed)"
          @touchend.prevent="stopFocus"
        >
          近焦
        </button>
        <button
          :disabled="!selectedDevice"
          style="padding: 6px 12px; font-size: 14px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;"
          title="远焦"
          @mousedown="startFocus(ptzSpeed)"
          @mouseup="stopFocus"
          @mouseleave="stopFocus"
          @touchstart.prevent="startFocus(ptzSpeed)"
          @touchend.prevent="stopFocus"
        >
          远焦
        </button>
        <button
          :disabled="!selectedDevice"
          :style="{ padding: '6px 12px', fontSize: '14px', background: autoFocusEnabled ? '#67c23a' : '#909399', color: '#fff', border: '1px solid', borderRadius: '4px', cursor: 'pointer' }"
          :title="!selectedDevice ? '请先选择设备' : (autoFocusEnabled ? '当前自动聚焦，点击切换为手动' : '当前手动聚焦，点击切换为自动')"
          @click="toggleAutoFocus"
        >
          {{ autoFocusEnabled ? '自动聚焦 ON' : '手动聚焦' }}
        </button>
      </div>
    </div>

    <!-- 预置位控制 -->
    <div
      class="preset-controls"
      :class="{ disabled: !selectedDevice }"
    >
      <h4>预置位：</h4>
      <div class="preset-buttons">
        <button
          v-for="i in 8"
          :key="i"
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="gotoPreset(i.toString())"
        >
          预置位 {{ i }}
        </button>
      </div>
      <div
        class="preset-actions"
        style="margin-top: 8px; display: flex; gap: 6px;"
      >
        <input
          v-model="newPresetName"
          placeholder="输入预置位名称"
          :disabled="!selectedDevice"
          style="flex: 1; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
        >
        <button
          :disabled="!selectedDevice"
          style="padding: 4px 10px; font-size: 12px; background: #67c23a; color: #fff; border: 1px solid #67c23a; border-radius: 4px; cursor: pointer;"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="setPreset"
        >
          保存当前位置
        </button>
        <button
          :disabled="!selectedDevice"
          style="padding: 4px 10px; font-size: 12px; background: #f56c6c; color: #fff; border: 1px solid #f56c6c; border-radius: 4px; cursor: pointer;"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="deletePreset"
        >
          删除选中预置位
        </button>
      </div>
    </div>

    <!-- 相对移动微调 -->
    <div
      class="fine-tune"
      :class="{ disabled: !selectedDevice }"
    >
      <h4>微调：</h4>
      <div style="margin-bottom: 8px; display: flex; gap: 8px; align-items: center; font-size: 12px; color: #AAAAAA;">
        <label>微调步长：</label>
        <input
          v-model="fineTuneStep"
          type="range"
          min="0.05"
          max="0.5"
          step="0.05"
          :disabled="!selectedDevice"
          style="flex: 1;"
        >
        <span>{{ fineTuneStep.toFixed(2) }}</span>
      </div>
      <div class="tune-buttons">
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(fineTuneStep, 0, 0)"
        >
          右移
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(-fineTuneStep, 0, 0)"
        >
          左移
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(0, -fineTuneStep, 0)"
        >
          上移
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(0, fineTuneStep, 0)"
        >
          下移
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(0, 0, fineTuneStep)"
        >
          放大
        </button>
        <button
          :disabled="!selectedDevice"
          :title="!selectedDevice ? '请先选择设备' : ''"
          @click="relativeMove(0, 0, -fineTuneStep)"
        >
          缩小
        </button>
      </div>
    </div>

    <!-- 未选择设备提示 -->
    <div
      v-if="!selectedDevice"
      class="no-device-hint"
    >
      <p>👆 请先选择或注册云台摄像机设备</p>
    </div>

    <!-- 状态信息 -->
    <div
      v-if="statusMessage"
      class="status-info"
    >
      <p :class="{ error: isError }">
        {{ statusMessage }}
      </p>
    </div>

    <!-- 设备能力信息 -->
    <div
      v-if="selectedDevice && deviceCapabilities"
      class="device-capabilities"
    >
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
    <div
      v-if="selectedDevice && deviceCapabilities?.supportsCruise"
      class="cruise-control"
    >
      <h4>巡航路径：</h4>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px;">
        <input
          v-model="cruiseName"
          placeholder="输入巡航名称"
          style="flex: 1; min-width: 200px; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
        >
        <button
          style="padding: 4px 10px; font-size: 12px; background: #67c23a; color: #fff; border: 1px solid #67c23a; border-radius: 4px; cursor: pointer;"
          @click="startCruise"
        >
          开始巡航
        </button>
        <button
          style="padding: 4px 10px; font-size: 12px; background: #f56c6c; color: #fff; border: 1px solid #f56c6c; border-radius: 4px; cursor: pointer;"
          @click="stopCruise"
        >
          停止巡航
        </button>
      </div>
      <div style="margin-bottom: 8px;">
        <button
          style="padding: 4px 10px; font-size: 12px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;"
          @click="addPresetToCruise"
        >
          添加当前位置到巡航
        </button>
        <button
          style="padding: 4px 10px; font-size: 12px; background: #909399; color: #fff; border: 1px solid #909399; border-radius: 4px; cursor: pointer;"
          @click="clearCruisePath"
        >
          清空巡航路径
        </button>
      </div>
      <div style="font-size: 12px; color: #AAAAAA;">
        <p>巡航路径：{{ cruisePath.length > 0 ? cruisePath.join(' → ') : '空' }}</p>
      </div>
    </div>



    <!-- 设备自定义配置 -->
    <div
      v-if="selectedDevice"
      class="device-custom-config"
      style="margin-top: 10px; padding: 8px; background: var(--oem-panel-bg-2, #0E1522); border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
    >
      <h4>自定义ONVIF配置：</h4>
      <div style="display: flex; gap: 12px; flex-wrap: wrap;">
        <div style="flex: 1; min-width: 200px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">ONVIF端口：</label>
          <input
            v-model.number="customOnvifPort"
            type="number"
            placeholder="默认: 80"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 200px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">ONVIF路径：</label>
          <input
            v-model="customOnvifPath"
            type="text"
            placeholder="默认: /onvif/device_service"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
      </div>
      <button
        style="margin-top: 8px; padding: 4px 10px; font-size: 12px; background: #409eff; color: #fff; border: 1px solid #409eff; border-radius: 4px; cursor: pointer;"
        @click="saveCustomConfig"
      >
        保存配置
      </button>
    </div>

    <!-- PTZ 坐标系范围配置 -->
    <div
      v-if="selectedDevice"
      class="ptz-ranges-config"
      style="margin-top: 10px; padding: 8px; background: var(--oem-panel-bg-2, #0E1522); border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
    >
      <h4>PTZ 坐标系范围：</h4>
      <div style="display: flex; gap: 8px; flex-wrap: wrap;">
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">水平最小 (pan_min):</label>
          <input
            v-model.number="panMin"
            type="number"
            :step="1"
            placeholder="-170"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">水平最大 (pan_max):</label>
          <input
            v-model.number="panMax"
            type="number"
            :step="1"
            placeholder="170"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">垂直最小 (tilt_min):</label>
          <input
            v-model.number="tiltMin"
            type="number"
            :step="1"
            placeholder="-60"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">垂直最大 (tilt_max):</label>
          <input
            v-model.number="tiltMax"
            type="number"
            :step="1"
            placeholder="60"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">变焦最小 (zoom_min):</label>
          <input
            v-model.number="zoomMin"
            type="number"
            :step="1"
            placeholder="1"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
        <div style="flex: 1; min-width: 150px;">
          <label style="display: block; margin-bottom: 4px; font-size: 12px; color: #AAAAAA;">变焦最大 (zoom_max):</label>
          <input
            v-model.number="zoomMax"
            type="number"
            :step="1"
            placeholder="20"
            style="width: 100%; padding: 4px 8px; font-size: 12px; background: var(--oem-app-bg, #05070C); color: #FFFFFF; border: 1px solid var(--oem-border, #1B2432); border-radius: 4px;"
          >
        </div>
      </div>
      <button
        style="margin-top: 8px; padding: 4px 10px; font-size: 12px; background: #67c23a; color: #fff; border: 1px solid #67c23a; border-radius: 4px; cursor: pointer;"
        @click="savePtzRanges"
      >
        保存 PTZ 范围
      </button>
      <div style="margin-top: 8px; font-size: 12px; color: #AAAAAA;">
        <p>提示：对于水平340°、垂直120°、20倍变焦的摄像机，设置 pan_min=-170, pan_max=170, tilt_min=-60, tilt_max=60, zoom_min=1, zoom_max=20</p>
      </div>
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
const newPresetName = ref('')
const selectedPresetToken = ref('')
const autoFocusEnabled = ref(false)
const panMin = ref(-170)
const panMax = ref(170)
const tiltMin = ref(-60)
const tiltMax = ref(60)
const zoomMin = ref(1)
const zoomMax = ref(20)

// 🎯 监听全局 store 中的设备切换（外部组件切换设备时同步回来）
// 仅同步 selectedDevice 值，后续由 watch(selectedDevice) 统一处理能力查询和视频播放
watch(() => ptzStore.activeDeviceId, (newId) => {
  if (newId && newId !== selectedDevice.value && devices.value.includes(newId)) {
    selectedDevice.value = newId
  }
})

watch(selectedDevice, async (newVal) => {
  if (!newVal) {
    deviceCapabilities.value = null
    return
  }

  ptzStore.setActiveDevice(newVal)
  ptzStore.setDevices(devices.value)

  deviceCapabilities.value = await getDeviceCapabilities(newVal)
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






// 开始连续移动
async function startMove(direction) {
  if (!selectedDevice.value) {return}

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

// 停止移动（带防抖，防止短时间内重复调用）
let stopMoveTimer = null
let lastStopTime = 0
async function stopMove() {
  if (!selectedDevice.value) {return}

  // 防抖：300ms 内只发送一次停止命令
  const now = Date.now()
  if (now - lastStopTime < 300) {
    // 清除之前的定时器
    if (stopMoveTimer) {clearTimeout(stopMoveTimer)}
    // 延迟到最近一次调用 300ms 后执行
    stopMoveTimer = setTimeout(() => doStopMove(), 300)
    return
  }

  doStopMove()
}

async function doStopMove() {
  if (!selectedDevice.value) {return}
  lastStopTime = Date.now()

  try {
    await invoke('ptz_stop', {
      deviceId: selectedDevice.value
    })
  } catch (err) {
    // 停止失败不弹出错误提示（设备可能不支持Stop，后端已降级为零速度ContinuousMove）
    // 设备会在几秒后自动停止移动，不影响用户体验
    console.warn('停止请求失败(已自动降级):', err)
  }
}

// 开始连续聚焦
async function startFocus(speed) {
  if (!selectedDevice.value) {return}

  try {
    await invoke('ptz_start_focus', {
      deviceId: selectedDevice.value,
      speed: speed
    })
  } catch (err) {
    showStatus('聚焦失败: ' + err.message, true)
  }
}

// 停止聚焦
async function stopFocus() {
  if (!selectedDevice.value) {return}

  try {
    await invoke('ptz_stop_focus', {
      deviceId: selectedDevice.value
    })
  } catch (err) {
    console.warn('停止聚焦失败(已自动降级):', err)
  }
}

// 切换自动/手动聚焦
async function toggleAutoFocus() {
  if (!selectedDevice.value) {return}

  const newMode = !autoFocusEnabled.value

  try {
    await invoke('ptz_set_auto_focus', {
      deviceId: selectedDevice.value,
      autoMode: newMode
    })
    autoFocusEnabled.value = newMode
    showStatus(newMode ? '已切换为自动聚焦' : '已切换为手动聚焦', false)
  } catch (err) {
    showStatus('切换聚焦模式失败: ' + err.message, true)
  }
}

// 复位到初始位置 (优先使用标准 GotoHomePosition)
async function resetToHome() {
  if (!selectedDevice.value) {return}

  try {
    const result = await invoke('ptz_goto_home', {
      deviceId: selectedDevice.value
    })
    showStatus('云台已复位', false)
    console.log('复位成功:', result)
  } catch (err) {
    console.error('复位失败:', err)
    showStatus('复位失败: ' + err.message, true)
  }
}

// 变焦控制
async function onZoomChange() {
  if (!selectedDevice.value) {return}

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
  if (!selectedDevice.value) {return}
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
    await invoke('ptz_remove_preset', {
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
  if (!selectedDevice.value) {return}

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
  if (!deviceId) {return null}

  try {
    const result = await invoke('check_ptz_capability', {
      deviceId: deviceId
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
      supportsAiTracking: result.has_ptz,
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

// 保存自定义ONVIF配置
async function saveCustomConfig() {
  if (!selectedDevice.value) {return}

  try {
    await invoke('set_device_onvif_config', {
      deviceId: selectedDevice.value,
      config: {
        port: customOnvifPort.value,
        path: customOnvifPath.value
      }
    })
    showStatus('ONVIF配置已保存', false)
  } catch (err) {
    showStatus('保存配置失败: ' + err.message, true)
  }
}

async function savePtzRanges() {
  if (!selectedDevice.value) {return}

  try {
    await invoke('ptz_set_ptz_ranges', {
      deviceId: selectedDevice.value,
      panMin: panMin.value,
      panMax: panMax.value,
      tiltMin: tiltMin.value,
      tiltMax: tiltMax.value,
      zoomMin: zoomMin.value,
      zoomMax: zoomMax.value
    })
    showStatus('PTZ坐标系范围已保存', false)
  } catch (err) {
    showStatus('保存PTZ范围失败: ' + err.message, true)
  }
}

// 添加当前位置到巡航路径
async function addPresetToCruise() {
  if (!selectedDevice.value) {return}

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
  if (!selectedDevice.value) {return}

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
  // 根据跟踪状态更新状态显示
  if (status?.tracking) {
    showStatus('AI 跟踪已启动', false)
  } else if (status?.error) {
    showStatus('AI 跟踪异常: ' + (status.error || '未知错误'), true)
  } else {
    showStatus('AI 跟踪已停止', false)
  }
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
let unsubscribeDeviceListUpdate = null

onMounted(async () => {
  await loadDevices()

  unsubscribeDeviceListUpdate = ptzStore.onDeviceListUpdate(async () => {
    console.log('[PtzControlPanel] 收到设备列表更新通知，刷新设备列表...')
    await loadDevices()
  })
})

// 组件卸载时清理资源
onUnmounted(() => {
  if (selectedDevice.value) {
    stopMove()
  }
  if (unsubscribeDeviceListUpdate) {
    unsubscribeDeviceListUpdate()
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
  background: var(--oem-app-bg, #05070C);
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
  background: var(--oem-panel-bg-2, #0E1522);
  color: #FFFFFF;
  border: 1px solid var(--oem-border, #1B2432);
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
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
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
  border-bottom: 1px solid var(--oem-border, #1B2432);
}

.discovered-list li:last-child {
  border-bottom: none;
}

.manual-registration {
  margin: 10px 0;
  padding: 8px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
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
  background: var(--oem-app-bg, #05070C);
  color: #FFFFFF;
  border: 1px solid var(--oem-border, #1B2432);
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
  background: var(--oem-app-bg, #05070C);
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
  background: var(--oem-border, #1B2432);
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

.home-btn {
  background: #409eff !important;
  color: white !important;
  border-color: #409eff !important;
  font-size: 18px;
}

.home-btn:hover {
  background: #66b1ff !important;
  border-color: #66b1ff !important;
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
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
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
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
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
  background: var(--oem-hover, #16202E);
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
  background: var(--oem-border, #1B2432);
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

.manual-add-section {
  margin: 8px 0;
}

.manual-add-section > button {
  padding: 6px 10px;
  font-size: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  color: #AAAAAA;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 4px;
  cursor: pointer;
}

.manual-add-form {
  margin-top: 8px;
  padding: 8px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 4px;
  display: grid;
  grid-template-columns: 45px 1fr;
  gap: 6px 8px;
  align-items: center;
}

.manual-add-form label {
  font-size: 12px;
  color: #AAAAAA;
}

.manual-add-form input {
  padding: 4px 8px;
  font-size: 12px;
  background: var(--oem-app-bg, #05070C);
  color: #FFFFFF;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 3px;
}

.manual-add-form input:focus {
  outline: none;
  border-color: #409eff;
}

.manual-add-form .manual-add-btn {
  grid-column: 1 / span 2;
  padding: 6px 10px;
  background: #67c23a;
  color: white;
  border: 1px solid #67c23a;
  border-radius: 4px;
  cursor: pointer;
  font-size: 12px;
}

.manual-add-form .manual-add-btn:hover {
  background: #85ce61;
  border-color: #85ce61;
}

.manual-add-form .manual-add-btn:disabled {
  background: #3a5a3a;
  border-color: #3a5a3a;
  cursor: not-allowed;
}

</style>
