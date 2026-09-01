<template>
  <el-dialog
    v-model="visible"
    title=""
    fullscreen
    :close-on-click-modal="false"
    class="settings-dialog-wrapper"
    :z-index="2000"
    append-to-body
    :show-close="false"
  >
    <template #header>
      <div class="dialog-header">
        <span class="dialog-title">系统设置</span>
        <div class="header-actions">
          <el-button @click="handleResetSettings" size="small">
            <el-icon><RefreshLeft /></el-icon> 恢复默认
          </el-button>
          <el-button type="primary" @click="handleSaveSettings" size="small">
            <el-icon><Check /></el-icon> 保存设置
          </el-button>
          <el-button @click="visible = false" size="small">关闭</el-button>
        </div>
      </div>
    </template>
    <div class="settings-dialog-content">
      <el-tabs v-model="activeTab" class="settings-tabs">
        <!-- 录像设置 -->
        <el-tab-pane label="录像" name="recording">
          <div class="settings-section">
            <el-form label-width="140px">
              <el-form-item label="录制分辨率">
                <el-select v-model="settings.videoResolution" placeholder="请选择分辨率" style="width: 200px">
                  <el-option label="4K (3840×2160)" value="4k" />
                  <el-option label="2K (2560×1440)" value="2k" />
                  <el-option label="1080P (1920×1080)" value="1080p" />
                  <el-option label="720P (1280×720)" value="720p" />
                </el-select>
              </el-form-item>

              <el-form-item label="视频帧率">
                <el-select v-model="settings.videoFrameRate" placeholder="请选择帧率" style="width: 150px">
                  <el-option label="60 FPS" :value="60" />
                  <el-option label="30 FPS" :value="30" />
                  <el-option label="24 FPS" :value="24" />
                  <el-option label="15 FPS" :value="15" />
                </el-select>
              </el-form-item>

              <el-form-item label="视频码率">
                <el-select v-model="settings.videoBitrate" placeholder="请选择码率" style="width: 150px">
                  <el-option label="8000 kbps" :value="8000" />
                  <el-option label="6000 kbps" :value="6000" />
                  <el-option label="4000 kbps" :value="4000" />
                  <el-option label="2500 kbps" :value="2500" />
                  <el-option label="1500 kbps" :value="1500" />
                  <el-option label="自定义" :value="0" />
                </el-select>
                <el-input-number
                  v-if="settings.videoBitrate === 0"
                  v-model="customVideoBitrate"
                  :min="500"
                  :max="20000"
                  :step="100"
                  style="margin-left: 10px"
                />
                <span class="form-tip" style="margin-left: 10px">kbps</span>
              </el-form-item>

              <el-form-item label="视频编码器">
                <el-select v-model="settings.videoEncoder" placeholder="请选择编码器">
                  <el-option label="H.264 (兼容性好)" value="h264" />
                  <el-option label="H.265 (高效压缩)" value="h265" />
                  <el-option label="VP9 (Web 优化)" value="vp9" />
                </el-select>
              </el-form-item>

              <el-form-item label="输出格式">
                <el-select v-model="settings.outputFormat" placeholder="请选择输出格式">
                  <el-option label="MP4 (H.264)" value="mp4" />
                  <el-option label="MKV (H.264)" value="mkv" />
                  <el-option label="WebM (VP9)" value="webm" />
                </el-select>
              </el-form-item>

              <el-form-item label="音频源">
                <el-select v-model="settings.audioSource" placeholder="请选择音频源">
                  <el-option label="无音频" value="none" />
                  <el-option label="麦克风" value="mic" />
                  <el-option label="系统音频" value="system" />
                  <el-option label="多路混合" value="mixed" />
                </el-select>
              </el-form-item>

              <el-form-item label="音频降噪">
                <el-switch v-model="settings.enableNoiseReduction" />
              </el-form-item>

              <el-form-item label="监听音频">
                <el-switch v-model="settings.enableAudioMonitoring" />
              </el-form-item>

              <el-form-item label="音频混合比例" v-if="settings.audioSource === 'mixed'">
                <el-slider v-model="settings.audioMixRatio" :min="0" :max="100" />
                <span class="form-tip">{{ settings.audioMixRatio }}%</span>
              </el-form-item>
            </el-form>
          </div>
        </el-tab-pane>

        <!-- RTMP 推流服务器 -->
        <el-tab-pane label="RTMP推流" name="rtmp">
          <div class="settings-section">
            <div class="rtmp-server-container">
              <div class="rtmp-server-header">
                <h4>推流服务器（第三方平台可拉取全局画布流）</h4>
                <el-tag :type="rtmpServerRunning ? 'success' : 'info'" size="small">
                  {{ rtmpServerRunning ? '运行中' : '未启动' }}
                </el-tag>
              </div>

              <el-alert
                title="功能说明"
                type="info"
                :closable="false"
                style="margin-bottom: 20px"
              >
                <p>启动推流服务器后，将全局画布流推送到本地ZLMediaKit服务器，生成RTMP/RTSP/FLV/WebRTC拉流地址。</p>
                <p>第三方平台（如OBS、VLC等）可通过这些地址主动拉取全局画布流。</p>
              </el-alert>

              <el-form label-width="140px">
                <el-form-item label="推流分辨率">
                  <el-select v-model="rtmpStreamConfig.resolution" style="width: 200px">
                    <el-option label="1080P (1920×1080)" value="1920x1080" />
                    <el-option label="720P (1280×720)" value="1280x720" />
                    <el-option label="480P (854×480)" value="854x480" />
                  </el-select>
                </el-form-item>

                <el-form-item label="推流帧率">
                  <el-select v-model="rtmpStreamConfig.fps" style="width: 120px">
                    <el-option label="30 FPS" :value="30" />
                    <el-option label="24 FPS" :value="24" />
                    <el-option label="15 FPS" :value="15" />
                  </el-select>
                </el-form-item>

                <el-form-item label="推流码率">
                  <el-input-number v-model="rtmpStreamConfig.bitrate" :min="1000" :max="8000" :step="500" />
                  <span class="form-tip" style="margin-left: 10px">kbps</span>
                </el-form-item>

                <el-form-item label="流名称">
                  <el-input v-model="rtmpStreamConfig.streamName" placeholder="canvas" style="width: 200px" />
                </el-form-item>
              </el-form>

              <!-- 推流地址展示 -->
              <div class="rtmp-urls" v-if="rtmpServerRunning && streamUrls">
                <h5>拉流地址（第三方平台可通过以下地址拉取全局画布流）</h5>
                <div class="url-item" v-if="streamUrls.flv_url">
                  <span class="url-label">HTTP-FLV:</span>
                  <code>{{ streamUrls.flv_url }}</code>
                  <el-button size="small" @click="copyToClipboard(streamUrls.flv_url)">复制</el-button>
                </div>
                <div class="url-item" v-if="streamUrls.ws_flv_url">
                  <span class="url-label">WS-FLV:</span>
                  <code>{{ streamUrls.ws_flv_url }}</code>
                  <el-button size="small" @click="copyToClipboard(streamUrls.ws_flv_url)">复制</el-button>
                </div>
                <div class="url-item" v-if="streamUrls.webrtc_url">
                  <span class="url-label">WebRTC:</span>
                  <code>{{ streamUrls.webrtc_url }}</code>
                  <el-button size="small" @click="copyToClipboard(streamUrls.webrtc_url)">复制</el-button>
                </div>
                <div class="url-item" v-if="streamUrls.rtmp_url">
                  <span class="url-label">RTMP:</span>
                  <code>{{ streamUrls.rtmp_url }}</code>
                  <el-button size="small" @click="copyToClipboard(streamUrls.rtmp_url)">复制</el-button>
                </div>
                <div class="url-item" v-if="streamUrls.rtsp_url">
                  <span class="url-label">RTSP:</span>
                  <code>{{ streamUrls.rtsp_url }}</code>
                  <el-button size="small" @click="copyToClipboard(streamUrls.rtsp_url)">复制</el-button>
                </div>
              </div>

              <!-- 操作按钮 -->
              <div class="rtmp-server-actions">
                <el-button
                  :type="rtmpServerRunning ? 'danger' : 'primary'"
                  @click="handleToggleRtmpServer"
                  :loading="rtmpServerLoading"
                >
                  {{ rtmpServerRunning ? '停止推流服务器' : '启动推流服务器' }}
                </el-button>
              </div>
            </div>
          </div>
        </el-tab-pane>

        <!-- 关于 -->
        <el-tab-pane label="关于" name="about">
          <div class="about-in-settings">
            <slot name="about">
              <el-empty description="关于信息待配置" />
            </slot>
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch } from 'vue';
import { RefreshLeft, Check } from '@/components/icons';
import { ElMessage } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';

// ==================== Props & Emits ====================

const props = defineProps({
  modelValue: {
    type: Boolean,
    required: true
  },
  settings: {
    type: Object,
    default: () => ({})
  },
  activeTab: {
    type: String,
    default: 'recording'
  }
});

const emit = defineEmits([
  'update:modelValue',
  'update:activeTab',
  'save-settings',
  'reset-settings'
]);

// ==================== State ====================

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
});

const activeTab = computed({
  get: () => props.activeTab,
  set: (val) => emit('update:activeTab', val)
});

// 自定义码率（内部状态）
const customVideoBitrate = ref(4000);

// RTMP推流服务器状态
const rtmpServerRunning = ref(false);
const rtmpServerLoading = ref(false);
const streamUrls = ref(null);

// 推流配置
const rtmpStreamConfig = ref({
  resolution: '1920x1080',
  fps: 30,
  bitrate: 4000,
  streamName: 'canvas'
});

// 监听自定义码率变化，同步到 settings
watch(customVideoBitrate, (val) => {
  if (props.settings.videoBitrate === 0) {
    emit('save-settings', { ...props.settings, videoBitrate: val });
  }
});

// ==================== Methods ====================

function handleSaveSettings() {
  // 如果选择了自定义码率，使用自定义值
  const updatedSettings = { ...props.settings };

  if (updatedSettings.videoBitrate === 0) {
    updatedSettings.videoBitrate = customVideoBitrate.value;
  }

  emit('save-settings', updatedSettings);
}

function handleResetSettings() {
  emit('reset-settings');
}

// 复制地址到剪贴板
async function copyToClipboard(text) {
  try {
    await navigator.clipboard.writeText(text);
    ElMessage.success('已复制到剪贴板');
  } catch (error) {
    ElMessage.error('复制失败');
  }
}

// 启动/停止推流服务器
async function handleToggleRtmpServer() {
  try {
    rtmpServerLoading.value = true;

    if (rtmpServerRunning.value) {
      // 停止推流服务器（停止全局画布直播）
      await invoke('stop_canvas_live_streaming');
      rtmpServerRunning.value = false;
      streamUrls.value = null;
      ElMessage.info('推流服务器已停止');
    } else {
      // 启动推流服务器（启动全局画布直播到ZLMediaKit）
      const result = await invoke('start_canvas_live_streaming', {
        config: {
          stream_id: rtmpStreamConfig.value.streamName,
          resolution: rtmpStreamConfig.value.resolution,
          framerate: rtmpStreamConfig.value.fps,
          bitrate_kbps: rtmpStreamConfig.value.bitrate,
          enable_audio: true,
          enable_system_audio: true,
          enable_microphone: false,
          audio_bitrate_kbps: 128,
        }
      });

      streamUrls.value = result;
      rtmpServerRunning.value = true;
      ElMessage.success('推流服务器已启动，第三方平台可通过以下地址拉取全局画布流');
    }
  } catch (error) {
    console.error('[RTMP推流服务器] 操作失败:', error);
    ElMessage.error('操作失败: ' + (error.message || error));
  } finally {
    rtmpServerLoading.value = false;
  }
}
</script>

<style scoped lang="scss">
@import '@/styles/variables.scss';

// 🎯 滚动条样式 mixin
@mixin custom-scrollbar {
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: #f1f1f1;
    border-radius: 3px;
  }

  &::-webkit-scrollbar-thumb {
    background: #888;
    border-radius: 3px;

    &:hover {
      background: #555;
    }
  }
}

// 🎯 弹窗包装类样式
.settings-dialog-wrapper {
  :deep(.el-dialog__body) {
    max-height: calc(100vh - 150px);
    overflow-y: auto;
    padding: 0;
    @include custom-scrollbar;
  }
}

// 对话框头部样式
.dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;

  .dialog-title {
    font-size: 16px;
    font-weight: 600;
    color: #E0E1DD;
  }

  .header-actions {
    display: flex;
    gap: 10px;
  }
}

.settings-dialog-content {
  padding: 20px;
}

.settings-tabs {
  :deep(.el-tabs__content) {
    padding-top: 20px;
  }
}

.settings-section {
  padding: 10px 20px;
}

.form-tip {
  font-size: $font-size-sm;
  color: $text-secondary;
}

.registration-in-settings,
.about-in-settings {
  padding: 20px;
}

/* RTMP 推流服务器样式 */
.rtmp-server-container {
  background: #141f2e;
  border: 1px solid #1A2A3A;
  border-radius: 8px;
  padding: 20px;

  .rtmp-server-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 20px;
    padding-bottom: 10px;
    border-bottom: 1px solid #1A2A3A;

    h4 {
      margin: 0;
      font-size: $font-size-base;
      color: #E0E1DD;
      font-weight: 600;
    }
  }

  .rtmp-urls {
    margin-top: 20px;
    padding: 15px;
    background: #0D1B2A;
    border-radius: 6px;

    h5 {
      margin: 0 0 10px 0;
      font-size: $font-size-sm;
      color: #778DA9;
    }

    .url-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 8px 0;
      border-bottom: 1px solid #1A2A3A;

      &:last-child {
        border-bottom: none;
      }

      .url-label {
        font-size: $font-size-sm;
        color: #778DA9;
        min-width: 50px;
      }

      code {
        flex: 1;
        font-family: 'Courier New', monospace;
        font-size: $font-size-sm;
        color: #4CC9F0;
        background: #0F2035;
        padding: 4px 8px;
        border-radius: 4px;
        word-break: break-all;
      }
    }
  }

  .rtmp-server-actions {
    margin-top: 20px;
    display: flex;
    justify-content: center;
  }
}
</style>
