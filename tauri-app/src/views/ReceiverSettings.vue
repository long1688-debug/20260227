<template>
  <div class="receiver-settings">
    <!-- 标题栏 -->
    <div class="settings-header">
      <h2>设置</h2>
      <button
        class="close-btn"
        title="关闭"
        @click="closeSettings"
      >
        <svg
          viewBox="0 0 24 24"
          width="18"
          height="18"
        >
          <path
            fill="currentColor"
            d="M18.36 19.78L12 13.41l-6.36 6.37-1.42-1.42L10.59 12 4.22 5.64l1.42-1.42L12 10.59l6.36-6.36 1.41 1.41L13.41 12l6.36 6.36-1.41 1.42z"
          />
        </svg>
      </button>
    </div>

    <!-- 设置表单 -->
    <div class="settings-body">
      <!-- 自动发现 -->
      <div class="form-group">
        <label>自动发现:</label>
        <el-checkbox
          v-model="config.auto_discover"
          class="dark-checkbox"
          @change="saveConfig"
        >
          启用 UDP 自动发现教师端
        </el-checkbox>
      </div>

      <div
        v-if="config.auto_discover"
        class="form-group"
      >
        <label />
        <button
          class="discovery-btn"
          :class="{ 'is-discovering': isDiscovering }"
          :disabled="isDiscovering"
          @click="triggerDiscovery"
        >
          <span class="btn-icon">{{ isDiscovering ? '⏳' : '🔍' }}</span>
          <span>{{ isDiscovering ? '正在搜索...' : '立即搜索教师端' }}</span>
        </button>
      </div>

      <div
        v-if="config.discovered_server_ip"
        class="form-group discovered-info"
      >
        <label>已发现:</label>
        <div class="info-value">
          {{ config.discovered_server_ip }}:{{ config.discovered_server_port || 8080 }}
          <button
            class="btn-clear"
            @click="clearDiscovered"
          >
            清除
          </button>
        </div>
      </div>

      <div class="form-group">
        <label>服务器地址:</label>
        <el-input
          v-model="config.server_ip"
          placeholder="如: 192.168.1.100"
          class="dark-input"
          :disabled="config.auto_discover && config.discovered_server_ip"
          @blur="saveConfig"
        />
      </div>

      <div class="form-group">
        <label>本机标识:</label>
        <el-input
          v-model="config.receiver_id"
          placeholder="3"
          class="dark-input"
          @blur="saveConfig"
        />
      </div>

      <div class="form-group">
        <label>连接状态:</label>
        <span :class="['connection-status', connectionState]">
          {{ connectionStateText }}
        </span>
      </div>

      <div class="form-group checkboxes">
        <el-checkbox
          v-model="config.auto_start"
          class="dark-checkbox"
          @change="saveConfig"
        >
          开机自启动
        </el-checkbox>

        <el-checkbox
          v-model="config.allow_remote_desktop"
          class="dark-checkbox"
          @change="saveConfig"
        >
          允许远程桌面
        </el-checkbox>

        <el-checkbox
          v-model="config.show_camera_on_start"
          class="dark-checkbox"
          @change="saveConfig"
        >
          启动后显示摄像头画面
        </el-checkbox>
      </div>

      <div class="form-group dropdowns">
        <div class="dropdown-row">
          <label>硬件解码</label>
          <el-select
            v-model="config.hardware_decode"
            class="dark-select"
            @change="saveConfig"
          >
            <el-option
              label="自动检测"
              value="auto"
            />
            <el-option
              label="DXVA2"
              value="dxva2"
            />
            <el-option
              label="D3D11VA"
              value="d3d11va"
            />
            <el-option
              label="NVDEC"
              value="nvdec"
            />
            <el-option
              label="QSV"
              value="qsv"
            />
            <el-option
              label="禁用"
              value="none"
            />
          </el-select>
        </div>

        <div class="dropdown-row">
          <label>硬件编码</label>
          <el-select
            v-model="config.hardware_encode"
            class="dark-select"
            @change="saveConfig"
          >
            <el-option
              label="自动检测"
              value="auto"
            />
            <el-option
              label="NVENC"
              value="nvenc"
            />
            <el-option
              label="QSV"
              value="qsv"
            />
            <el-option
              label="AMF"
              value="amf"
            />
            <el-option
              label="禁用"
              value="none"
            />
          </el-select>
        </div>
      </div>
    </div>

    <!-- 底部版本信息 -->
    <div class="settings-footer">
      <span>系统版本: v{{ appVersion }}</span>
      <span>文件版本: v{{ fileVersion }}</span>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue';
import { ElMessage } from 'element-plus';

const props = defineProps({
  connectionState: {
    type: String,
    default: 'disconnected' // connected, connecting, disconnected
  }
});

const emit = defineEmits(['close', 'config-changed']);

// ==================== 配置状态（字段名与后端 ReceiverConfig 对齐） ====================
const config = reactive({
  server_ip: window.location.hostname || '127.0.0.1',
  server_port: 8080,
  receiver_id: 'R001',
  auto_start: false,
  allow_remote_desktop: false,
  show_camera_on_start: false,
  hardware_decode: 'auto',
  hardware_encode: 'auto',
  auto_discover: true,
  discovered_server_ip: null,
  discovered_server_port: null,
});

const appVersion = ref('6.0.0');
const fileVersion = ref('1.3.3.6');
const isDiscovering = ref(false);

// ==================== 计算属性 ====================
const connectionStateText = computed(() => {
  switch (props.connectionState) {
    case 'connected': return '已连接';
    case 'connecting': return '连接中...';
    default: return '未连接';
  }
});

// ==================== 自动发现逻辑 ====================
let discoveryUnlisten = null;
let discoveryTimeout = null;

const triggerDiscovery = async () => {
  if (isDiscovering.value) {return;}
  isDiscovering.value = true;

  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const { listen } = await import('@tauri-apps/api/event');

      // 启动 UDP 监听
      await invoke('start_auto_discovery');

      let resolved = false;

      // 监听发现事件
      discoveryUnlisten = await listen('server-discovered', (event) => {
        const data = event.payload;
        if (data && data.ip && !resolved) {
          resolved = true;
          config.discovered_server_ip = data.ip;
          config.discovered_server_port = data.port || 8080;
          config.server_ip = data.ip;
          config.server_port = data.port || 8080;
          saveConfig();
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) {discoveryUnlisten();}
          if (discoveryTimeout) {
            clearTimeout(discoveryTimeout);
            discoveryTimeout = null;
          }
          isDiscovering.value = false;
          ElMessage.success(`发现教师端: ${data.ip}:${data.port || 8080}`);
        }
      });

      // 10 秒超时
      discoveryTimeout = setTimeout(() => {
        if (!resolved) {
          resolved = true;
          isDiscovering.value = false;
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) {discoveryUnlisten();}
          ElMessage.warning('未发现教师端，请确认教师端已启动且在同一网络');
        }
      }, 10000);
    } else {
      isDiscovering.value = false;
      ElMessage.warning('当前环境不支持自动发现');
    }
  } catch (e) {
    console.warn('[ReceiverSettings] 自动发现失败:', e);
    isDiscovering.value = false;
    ElMessage.error('自动发现失败: ' + e);
  }
};

const clearDiscovered = () => {
  config.discovered_server_ip = null;
  config.discovered_server_port = null;
  saveConfig();
};

// ==================== 方法 ====================
const loadConfig = async () => {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const saved = await invoke('get_receiver_config');
      if (saved) {
        Object.assign(config, saved);
      }
    }
  } catch (e) {
    console.warn('[ReceiverSettings] 加载配置失败:', e);
    // 使用localStorage作为降级
    const saved = localStorage.getItem('receiver_config');
    if (saved) {
      try {
        Object.assign(config, JSON.parse(saved));
      } catch (_) {}
    }
  }
};

const saveConfig = async () => {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('save_receiver_config', { config: { ...config } });
    }
    // 同时保存到localStorage
    localStorage.setItem('receiver_config', JSON.stringify(config));
    emit('config-changed', { ...config });
  } catch (e) {
    console.warn('[ReceiverSettings] 保存配置失败:', e);
    localStorage.setItem('receiver_config', JSON.stringify(config));
    emit('config-changed', { ...config });
  }
};

const closeSettings = () => {
  emit('close');
};

// ==================== 生命周期 ====================
onMounted(() => {
  loadConfig();

  // 获取版本信息
  if (window.__TAURI__) {
    import('@tauri-apps/api/core').then(({ invoke }) => {
      invoke('get_app_version').then(v => {
        appVersion.value = v || '6.0.0';
      }).catch(() => {});
    });
  }
});

onUnmounted(() => {
  if (discoveryUnlisten) {discoveryUnlisten();}
  if (discoveryTimeout) {clearTimeout(discoveryTimeout);}
});
</script>

<style lang="scss" scoped>
.receiver-settings {
  width: 100%;
  height: 100%;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

// ==================== 标题栏 ====================
.settings-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  background: var(--oem-panel-bg, #0A0F18);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .close-btn {
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    background: transparent;
    color: var(--oem-text-dim, #7D8DA1);
    cursor: pointer;
    border-radius: 6px;
    transition: all 0.2s;

    &:hover {
      background: var(--oem-hover, #16202E);
      color: var(--oem-text, #D6DFE9);
    }
  }
}

// ==================== 表单区域 ====================
.settings-body {
  flex: 1;
  padding: 20px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.form-group {
  display: flex;
  align-items: center;
  gap: 12px;

  label {
    min-width: 80px;
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
    flex-shrink: 0;
  }

  &.checkboxes {
    flex-wrap: wrap;
    gap: 12px 24px;
    padding: 8px 0;
  }

  &.dropdowns {
    flex-direction: column;
    align-items: stretch;
    gap: 12px;
  }
}

.connection-status {
  font-size: 14px;
  font-weight: 500;

  &.connected {
    color: #4ade80;
  }

  &.connecting {
    color: #f59e0b;
  }

  &.disconnected {
    color: #ef4444;
  }
}

.dropdown-row {
  display: flex;
  align-items: center;
  gap: 12px;

  label {
    min-width: 80px;
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
  }
}

// ==================== Element Plus 暗色覆盖 ====================
:deep(.dark-input) {
  .el-input__wrapper {
    background: var(--oem-app-bg, #05070C);
    border: 1px solid var(--oem-border, #1B2432);
    box-shadow: none;
    border-radius: 4px;

    &.is-focus {
      border-color: var(--oem-primary, #3B82F6);
    }

    .el-input__inner {
      color: var(--oem-text, #D6DFE9);
      font-size: 14px;

      &::placeholder {
        color: var(--oem-text-dim, #7D8DA1);
      }
    }
  }
}

:deep(.dark-select) {
  .el-input__wrapper {
    background: var(--oem-app-bg, #05070C);
    border: 1px solid var(--oem-border, #1B2432);
    box-shadow: none;
    border-radius: 4px;

    .el-input__inner {
      color: var(--oem-text, #D6DFE9);
      font-size: 14px;
    }

    .el-input__suffix {
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

:deep(.dark-checkbox) {
  .el-checkbox__input {
    .el-checkbox__inner {
      background: var(--oem-app-bg, #05070C);
      border-color: var(--oem-border, #1B2432);

      &:hover {
        border-color: var(--oem-primary, #3B82F6);
      }
    }

    &.is-checked .el-checkbox__inner {
      background: var(--oem-primary, #3B82F6);
      border-color: var(--oem-primary, #3B82F6);
    }
  }

  .el-checkbox__label {
    color: var(--oem-text, #D6DFE9);
    font-size: 14px;
  }
}

// ==================== 底部版本信息 ====================
.settings-footer {
  padding: 12px 20px;
  border-top: 1px solid var(--oem-border, #1B2432);
  display: flex;
  justify-content: flex-end;
  gap: 16px;
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
}

// ==================== 自动发现 UI ====================
.discovery-btn {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  background: var(--oem-hover, #16202E);
  color: var(--oem-text, #D6DFE9);
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;

  .btn-icon {
    font-size: 14px;
  }

  &:hover:not(:disabled) {
    background: var(--oem-panel-bg-2, #0E1522);
    border-color: var(--oem-primary, #3B82F6);
    color: var(--oem-text, #D6DFE9);
  }

  &.is-discovering {
    background: rgba(245, 158, 11, 0.15);
    border-color: rgba(245, 158, 11, 0.4);
    color: #fbbf24;
    cursor: wait;
  }

  &:disabled {
    opacity: 0.6;
  }
}

.discovered-info {
  .info-value {
    display: flex;
    align-items: center;
    gap: 10px;
    color: #4ade80;
    font-size: 14px;
    font-weight: 500;
  }

  .btn-clear {
    padding: 2px 10px;
    border: 1px solid rgba(239, 68, 68, 0.3);
    border-radius: 4px;
    background: rgba(239, 68, 68, 0.1);
    color: #fca5a5;
    font-size: 12px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: rgba(239, 68, 68, 0.2);
      border-color: rgba(239, 68, 68, 0.5);
    }
  }
}
</style>
