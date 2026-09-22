<template>
  <div class="low-latency-demo">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>⚡ 低延迟视频播放演示</span>
          <el-switch
            v-model="lowLatencyEnabled"
            active-text="低延迟模式"
          />
        </div>
      </template>

      <div class="demo-content">
        <!-- 播放器区域 -->
        <div class="player-section">
          <div
            ref="playerWrapper"
            class="player-wrapper"
          >
            <!-- 低延迟播放器 -->
            <LowLatencyPlayer
              v-if="lowLatencyEnabled && currentUrl"
              ref="lowLatencyPlayer"
              :source-url="currentUrl"
              :source-name="currentCameraName"
              :username="credentials.username"
              :password="credentials.password"
              window-label="main"
              :show-controls="true"
              :fallback-enabled="true"
              @ready="onPlayerReady"
              @playing="onPlayerPlaying"
              @error="onPlayerError"
              @stats="onPlayerStats"
              @fallback="onPlayerFallback"
            />

            <!-- 标准播放器（降级后使用） -->
            <div
              v-else-if="currentUrl"
              class="standard-player"
            >
              <video
                ref="standardVideo"
                class="video-element"
                autoplay
                playsinline
                muted
              />
              <div class="player-placeholder">
                <el-icon
                  class="is-loading"
                  :size="32"
                >
                  <Loading />
                </el-icon>
                <span>标准播放模式</span>
              </div>
            </div>

            <!-- 空状态 -->
            <div
              v-else
              class="empty-state"
            >
              <el-icon :size="64">
                <VideoCamera />
              </el-icon>
              <p>请配置摄像机地址</p>
            </div>
          </div>

          <!-- 性能统计 -->
          <div
            v-if="stats"
            class="stats-panel"
          >
            <div class="stat-item">
              <span class="label">延迟:</span>
              <span
                class="value"
                :class="getLatencyClass(stats.latency_ms)"
              >
                {{ stats.latency_ms }}ms
              </span>
            </div>
            <div class="stat-item">
              <span class="label">帧率:</span>
              <span class="value">{{ stats.fps || 0 }} fps</span>
            </div>
            <div class="stat-item">
              <span class="label">分辨率:</span>
              <span class="value">{{ stats.width || 0 }}x{{ stats.height || 0 }}</span>
            </div>
            <div class="stat-item">
              <span class="label">模式:</span>
              <span class="value mode">{{ currentMode }}</span>
            </div>
          </div>
        </div>

        <!-- 配置区域 -->
        <div class="config-section">
          <el-form
            label-width="100px"
            :model="formData"
          >
            <el-form-item label="RTSP 地址">
              <el-input
                v-model="formData.rtspUrl"
                placeholder="rtsp://192.168.1.100:554/stream"
                clearable
              />
            </el-form-item>

            <el-form-item label="摄像机名称">
              <el-input
                v-model="formData.cameraName"
                placeholder="门口摄像机"
              />
            </el-form-item>

            <el-form-item label="用户名">
              <el-input
                v-model="formData.username"
                placeholder="admin"
              />
            </el-form-item>

            <el-form-item label="密码">
              <el-input
                v-model="formData.password"
                type="password"
                placeholder="••••••"
                show-password
              />
            </el-form-item>

            <el-form-item label="设置">
              <el-space
                direction="vertical"
                alignment="start"
              >
                <el-checkbox v-model="formData.enableHwAccel">
                  启用硬件加速
                </el-checkbox>
                <el-checkbox v-model="formData.useTcp">
                  使用 TCP 传输
                </el-checkbox>
              </el-space>
            </el-form-item>

            <el-form-item label="最大延迟">
              <el-slider
                v-model="formData.maxDelay"
                :min="10"
                :max="200"
                :step="10"
                show-stops
              />
              <span class="slider-value">{{ formData.maxDelay }}ms</span>
            </el-form-item>

            <el-form-item>
              <el-button
                type="primary"
                :loading="isLoading"
                @click="startPlay"
              >
                开始播放
              </el-button>
              <el-button
                :disabled="!isPlaying"
                @click="stopPlay"
              >
                停止
              </el-button>
              <el-button
                :loading="testing"
                @click="testConnection"
              >
                测试连接
              </el-button>
            </el-form-item>
          </el-form>
        </div>
      </div>

      <!-- 预设摄像机 -->
      <div class="preset-cameras">
        <el-divider>预设摄像机</el-divider>
        <el-space wrap>
          <el-button
            v-for="camera in presetCameras"
            :key="camera.name"
            size="small"
            @click="loadPreset(camera)"
          >
            {{ camera.name }}
          </el-button>
        </el-space>
      </div>
    </el-card>

    <!-- 连接日志 -->
    <el-card class="log-card">
      <template #header>
        <span>📋 连接日志</span>
        <el-button
          size="small"
          @click="clearLogs"
        >
          清除
        </el-button>
      </template>
      <div
        ref="logContainer"
        class="log-container"
      >
        <div
          v-for="(log, index) in logs"
          :key="index"
          class="log-entry"
          :class="log.type"
        >
          <span class="log-time">{{ log.time }}</span>
          <span class="log-message">{{ log.message }}</span>
        </div>
      </div>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onBeforeUnmount, nextTick } from 'vue';
import { Loading, VideoCamera } from '@element-plus/icons-vue';
import { ElMessage } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';
import LowLatencyPlayer from '@/components/LowLatencyPlayer.vue';

// 播放器引用
const lowLatencyPlayer = ref(null);
const playerWrapper = ref(null);
const standardVideo = ref(null);

// 状态
const lowLatencyEnabled = ref(true);
const isLoading = ref(false);
const isPlaying = ref(false);
const testing = ref(false);
const currentMode = ref('等待中');
const stats = ref(null);

// 表单数据
const formData = reactive({
  rtspUrl: '',
  cameraName: '测试摄像机',
  username: 'admin',
  password: 'admin',
  enableHwAccel: true,
  useTcp: true,
  maxDelay: 50
});

// 凭证（用于播放器）
const credentials = computed(() => ({
  username: formData.username,
  password: formData.password
}));

// 当前播放信息
const currentUrl = computed(() => formData.rtspUrl || '');
const currentCameraName = computed(() => formData.cameraName || '未命名');

// 预设摄像机
const presetCameras = [
  { name: '摄像机 A', url: 'rtsp://demo:demo@ipvmdemo4.autoimg.cn/live/s4/3/125/hls_w.m3u8' },
  { name: '摄像机 B', url: 'rtsp://example.com/stream' }
];

// 日志
const logs = ref([]);
const logContainer = ref(null);

// 计算属性
const getLatencyClass = (latency) => {
  if (latency < 50) {return 'good';}
  if (latency < 100) {return 'warning';}
  return 'bad';
};

// 日志记录
const addLog = (message, type = 'info') => {
  const now = new Date();
  const time = now.toLocaleTimeString('zh-CN', { hour12: false });
  
  logs.value.push({ time, message, type });
  
  // 滚动到底部
  nextTick(() => {
    if (logContainer.value) {
      logContainer.value.scrollTop = logContainer.value.scrollHeight;
    }
  });
  
  // 限制日志数量
  if (logs.value.length > 100) {
    logs.value.shift();
  }
};

const clearLogs = () => {
  logs.value = [];
};

// 事件处理
const onPlayerReady = () => {
  addLog('播放器初始化完成');
};

const onPlayerPlaying = () => {
  isPlaying.value = true;
  isLoading.value = false;
  currentMode.value = '⚡ 低延迟';
  addLog('视频播放开始', 'success');
};

const onPlayerError = (error) => {
  isLoading.value = false;
  isPlaying.value = false;
  currentMode.value = '错误';
  addLog(`播放错误: ${error?.message || error}`, 'error');
  ElMessage.error('播放失败: ' + (error?.message || '未知错误'));
};

const onPlayerStats = (newStats) => {
  stats.value = newStats;
};

const onPlayerFallback = (info) => {
  addLog(`低延迟模式不可用: ${info.reason}，切换到标准模式`, 'warning');
  lowLatencyEnabled.value = false;
  currentMode.value = '标准';
  
  // 尝试使用标准 video 播放
  if (standardVideo.value && formData.rtspUrl) {
    // 注意：原生 video 无法播放 RTSP，需要通过 ZLMediaKit 等代理
    addLog('提示: 原生 video 无法直接播放 RTSP 流', 'warning');
  }
};

// 播放控制
const startPlay = async () => {
  if (!formData.rtspUrl) {
    ElMessage.warning('请输入 RTSP 地址');
    return;
  }

  isLoading.value = true;
  addLog(`开始连接: ${formData.rtspUrl}`);
  
  // 等待低延迟播放器组件加载
  await nextTick();
  
  if (lowLatencyPlayer.value) {
    try {
      await lowLatencyPlayer.value.startPlay();
    } catch (error) {
      addLog(`连接失败: ${error.message}`, 'error');
    }
  } else {
    addLog('播放器组件未就绪', 'error');
    isLoading.value = false;
  }
};

const stopPlay = async () => {
  if (lowLatencyPlayer.value) {
    await lowLatencyPlayer.value.stop();
  }
  
  isPlaying.value = false;
  stats.value = null;
  currentMode.value = '已停止';
  addLog('播放已停止');
};

// 测试连接
const testConnection = async () => {
  if (!formData.rtspUrl) {
    ElMessage.warning('请输入 RTSP 地址');
    return;
  }

  testing.value = true;
  addLog('正在测试连接...');
  
  try {
    // 真实的 RTSP 连接探测
    const result = await invoke('test_rtsp_connection', {
      rtspUrl: formData.rtspUrl,
      timeoutMs: 5000
    });
    if (result.success) {
      addLog(`连接测试完成: RTSP服务响应正常 (${result.latency || '-'}ms)`, 'success');
      ElMessage.success('连接测试成功');
    } else {
      addLog(`连接测试失败: ${result.error || '无法连接RTSP服务'}`, 'error');
      ElMessage.error('连接测试失败: ' + (result.error || '无法连接'));
    }
  } catch (error) {
    addLog(`连接测试失败: ${error.message || error}`, 'error');
    ElMessage.error('连接测试失败');
  } finally {
    testing.value = false;
  }
};

// 加载预设
const loadPreset = (camera) => {
  formData.rtspUrl = camera.url;
  formData.cameraName = camera.name;
  addLog(`已加载预设: ${camera.name}`);
};

// 生命周期
onMounted(() => {
  addLog('低延迟播放器演示页面已加载');
  
  // 检查低延迟支持状态
  if (lowLatencyEnabled.value) {
    addLog('低延迟模式已启用');
  }
});

onBeforeUnmount(async () => {
  if (lowLatencyPlayer.value) {
    await lowLatencyPlayer.value.destroy();
  }
});
</script>

<style scoped>
.low-latency-demo {
  padding: 20px;
  max-width: 1200px;
  margin: 0 auto;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.demo-content {
  display: grid;
  grid-template-columns: 2fr 1fr;
  gap: 20px;
}

.player-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.player-wrapper {
  position: relative;
  width: 100%;
  aspect-ratio: 16/9;
  background: #000;
  border-radius: 8px;
  overflow: hidden;
}

.video-element {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.player-placeholder {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.8);
  color: #909399;
}

.empty-state {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: #1a1a1a;
  color: #909399;
}

.stats-panel {
  display: flex;
  gap: 16px;
  padding: 12px 16px;
  background: #f5f7fa;
  border-radius: 8px;
}

.stat-item {
  display: flex;
  align-items: center;
  gap: 6px;
}

.stat-item .label {
  color: #909399;
  font-size: 12px;
}

.stat-item .value {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.stat-item .value.good {
  color: #67c23a;
}

.stat-item .value.warning {
  color: #e6a23c;
}

.stat-item .value.bad {
  color: #f56c6c;
}

.stat-item .value.mode {
  color: #409eff;
}

.config-section {
  padding: 16px;
  background: #fafafa;
  border-radius: 8px;
}

.slider-value {
  margin-left: 12px;
  font-weight: 500;
  color: #409eff;
}

.preset-cameras {
  margin-top: 16px;
}

.log-card {
  margin-top: 20px;
}

.log-container {
  max-height: 200px;
  overflow-y: auto;
  font-family: 'Monaco', 'Menlo', monospace;
  font-size: 12px;
}

.log-entry {
  padding: 4px 8px;
  border-bottom: 1px solid #f0f0f0;
}

.log-entry.info {
  color: #606266;
}

.log-entry.success {
  color: #67c23a;
  background: #f0f9eb;
}

.log-entry.warning {
  color: #e6a23c;
  background: #fdf6ec;
}

.log-entry.error {
  color: #f56c6c;
  background: #fef0f0;
}

.log-time {
  color: #909399;
  margin-right: 8px;
}

@media (max-width: 768px) {
  .demo-content {
    grid-template-columns: 1fr;
  }
}
</style>
