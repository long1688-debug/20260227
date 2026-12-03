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
          <el-button
            size="small"
            @click="handleResetSettings"
          >
            <el-icon><RefreshLeft /></el-icon> 恢复默认
          </el-button>
          <el-button
            type="primary"
            size="small"
            @click="handleSaveSettings"
          >
            <el-icon><Check /></el-icon> 保存设置
          </el-button>
          <el-button
            size="small"
            @click="visible = false"
          >
            关闭
          </el-button>
        </div>
      </div>
    </template>
    <div class="settings-dialog-content">
      <el-tabs
        v-model="activeTab"
        class="settings-tabs"
      >
        <!-- 录像设置 -->
        <el-tab-pane
          label="录像"
          name="recording"
        >
          <div class="settings-section">
            <el-form label-width="140px">
              <el-form-item label="录制模式">
                <el-select
                  v-model="localSettings.recordingMode"
                  placeholder="选择录制模式"
                  style="width: 300px"
                >
                  <el-option
                    label="屏幕捕获录制（传统方式）"
                    value="canvas"
                  />
                  <el-option
                    label="直接帧编码录制（低延迟，推荐）"
                    value="frame"
                  />
                </el-select>
                <div
                  class="form-tip"
                  style="margin-top: 8px; color: var(--oem-text-dim, #7D8DA1); font-size: 12px;"
                >
                  <div v-if="localSettings.recordingMode === 'canvas'">
                    📺 通过捕获屏幕画面进行录制，兼容性最好但延迟较高
                  </div>
                  <div v-else-if="localSettings.recordingMode === 'frame'">
                    ⚡ 直接从 Canvas 获取帧并编码，延迟极低，质量更高（参考备份项目）
                  </div>
                </div>
              </el-form-item>

              <el-form-item
                v-if="localSettings.recordingMode === 'frame'"
                label="帧编码质量"
              >
                <el-slider
                  v-model="localSettings.frameRecordingQuality"
                  :min="0.1"
                  :max="1.0"
                  :step="0.1"
                  style="width: 300px"
                  :format-tooltip="(val) => `${Math.round(val * 100)}%`"
                />
                <span
                  class="form-tip"
                  style="margin-left: 10px;"
                >JPEG 质量（越高越清晰，文件越大）</span>
              </el-form-item>

              <el-form-item label="录像文件保存路径">
                <div class="path-selector">
                  <el-input
                    v-model="localSettings.recordingPath"
                    placeholder="请选择录像文件保存路径"
                    readonly
                    style="flex: 1"
                  />
                  <el-button
                    type="primary"
                    style="margin-left: 10px"
                    @click="handleSelectRecordingPath"
                  >
                    <el-icon><FolderOpened /></el-icon> 选择路径
                  </el-button>
                  <el-button
                    style="margin-left: 10px"
                    @click="handleResetRecordingPath"
                  >
                    <el-icon><RefreshLeft /></el-icon> 重置
                  </el-button>
                </div>
              </el-form-item>

              <el-form-item label="录制分辨率">
                <el-select
                  v-model="localSettings.videoResolution"
                  placeholder="请选择分辨率"
                  style="width: 200px"
                >
                  <el-option
                    label="4K (3840×2160)"
                    value="4k"
                  />
                  <el-option
                    label="2K (2560×1440)"
                    value="2k"
                  />
                  <el-option
                    label="1080P (1920×1080)"
                    value="1080p"
                  />
                  <el-option
                    label="720P (1280×720)"
                    value="720p"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="视频帧率">
                <el-select
                  v-model="localSettings.videoFrameRate"
                  placeholder="请选择帧率"
                  style="width: 150px"
                >
                  <el-option
                    label="60 FPS"
                    :value="60"
                  />
                  <el-option
                    label="30 FPS"
                    :value="30"
                  />
                  <el-option
                    label="24 FPS"
                    :value="24"
                  />
                  <el-option
                    label="15 FPS"
                    :value="15"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="视频码率">
                <el-select
                  v-model="localSettings.videoBitrate"
                  placeholder="请选择码率"
                  style="width: 150px"
                >
                  <el-option
                    label="8000 kbps"
                    :value="8000"
                  />
                  <el-option
                    label="6000 kbps"
                    :value="6000"
                  />
                  <el-option
                    label="4000 kbps"
                    :value="4000"
                  />
                  <el-option
                    label="2500 kbps"
                    :value="2500"
                  />
                  <el-option
                    label="1500 kbps"
                    :value="1500"
                  />
                  <el-option
                    label="自定义"
                    :value="0"
                  />
                </el-select>
                <el-input-number
                  v-if="localSettings.videoBitrate === 0"
                  v-model="customVideoBitrate"
                  :min="500"
                  :max="20000"
                  :step="100"
                  style="margin-left: 10px"
                />
                <span
                  class="form-tip"
                  style="margin-left: 10px"
                >kbps</span>
              </el-form-item>

              <el-form-item label="视频编码器">
                <el-select
                  v-model="localSettings.videoEncoder"
                  placeholder="请选择编码器"
                >
                  <el-option
                    label="H.264 (兼容性好)"
                    value="h264"
                  />
                  <el-option
                    label="H.265 (高效压缩)"
                    value="h265"
                  />
                  <el-option
                    label="VP9 (Web 优化)"
                    value="vp9"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="输出格式">
                <el-select
                  v-model="localSettings.outputFormat"
                  placeholder="请选择输出格式"
                >
                  <el-option
                    label="MP4 (H.264)"
                    value="mp4"
                  />
                  <el-option
                    label="MKV (H.264)"
                    value="mkv"
                  />
                  <el-option
                    label="WebM (VP9)"
                    value="webm"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="音频源">
                <el-select
                  v-model="localSettings.audioSource"
                  placeholder="请选择音频源"
                >
                  <el-option
                    label="无音频"
                    value="none"
                  />
                  <el-option
                    label="麦克风"
                    value="mic"
                  />
                  <el-option
                    label="系统音频"
                    value="system"
                  />
                  <el-option
                    label="多路混合"
                    value="mixed"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="音频降噪">
                <el-switch v-model="localSettings.enableNoiseReduction" />
              </el-form-item>

              <el-form-item label="监听音频">
                <el-switch v-model="localSettings.enableAudioMonitoring" />
              </el-form-item>

              <el-form-item
                v-if="localSettings.audioSource === 'mixed'"
                label="音频混合比例"
              >
                <el-slider
                  v-model="localSettings.audioMixRatio"
                  :min="0"
                  :max="100"
                />
                <span class="form-tip">{{ localSettings.audioMixRatio }}%</span>
              </el-form-item>
            </el-form>
          </div>
        </el-tab-pane>

        <!-- RTMP 推流服务器 -->
        <el-tab-pane
          label="RTMP推流"
          name="rtmp"
        >
          <div class="settings-section">
            <div class="rtmp-server-container">
              <div class="rtmp-server-header">
                <h4>推流服务器（第三方平台可拉取全局画布流）</h4>
                <el-tag
                  :type="rtmpServerRunning ? 'success' : 'info'"
                  size="small"
                >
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
                  <el-select
                    v-model="rtmpStreamConfig.resolution"
                    style="width: 200px"
                  >
                    <el-option
                      label="4K (3840×2160)"
                      value="3840x2160"
                    />
                    <el-option
                      label="2K (2560×1440)"
                      value="2560x1440"
                    />
                    <el-option
                      label="1080P (1920×1080)"
                      value="1920x1080"
                    />
                    <el-option
                      label="720P (1280×720)"
                      value="1280x720"
                    />
                    <el-option
                      label="480P (854×480)"
                      value="854x480"
                    />
                  </el-select>
                </el-form-item>

                <el-form-item label="推流帧率">
                  <el-select
                    v-model="rtmpStreamConfig.fps"
                    style="width: 120px"
                  >
                    <el-option
                      label="60 FPS"
                      :value="60"
                    />
                    <el-option
                      label="30 FPS"
                      :value="30"
                    />
                    <el-option
                      label="24 FPS"
                      :value="24"
                    />
                    <el-option
                      label="15 FPS"
                      :value="15"
                    />
                  </el-select>
                </el-form-item>

                <el-form-item label="推流码率">
                  <el-input-number
                    v-model="rtmpStreamConfig.bitrate"
                    :min="1000"
                    :max="20000"
                    :step="500"
                  />
                  <span
                    class="form-tip"
                    style="margin-left: 10px"
                  >kbps</span>
                </el-form-item>

                <el-form-item label="流名称">
                  <el-input
                    v-model="rtmpStreamConfig.streamName"
                    placeholder="canvas"
                    style="width: 200px"
                  />
                </el-form-item>

                <el-form-item label="电影模式">
                  <el-switch
                    v-model="rtmpStreamConfig.cinema_mode"
                    active-text="开启（裁切上下黑边，按 21:9 铺满）"
                    inactive-text="关闭"
                  />
                </el-form-item>

                <el-form-item label="音画同步补偿">
                  <el-input-number
                    v-model="rtmpStreamConfig.avSyncMs"
                    :min="-1000"
                    :max="1000"
                    :step="50"
                    controls-position="right"
                    style="width: 190px"
                    @change="handleAvSyncChange"
                  />
                  <span
                    class="form-tip"
                    style="margin-left: 10px"
                  >ms（0 = 不补偿）</span>
                </el-form-item>
              </el-form>

              <el-alert
                title="音画不同步补偿说明"
                type="info"
                :closable="false"
                style="margin-top: 14px"
              >
                <p>推流画面来自屏幕捕获、声音来自系统音频捕获，两条链路独立，可能整体错开固定时间差（常见：声音比画面慢）。</p>
                <p>
                  请在 VLC / 学生端边看边调：若「先看到动作、后听到声音」填
                  <b>负数</b>（例如 -300）；若「先听到声音、后看到动作」填 <b>正数</b>。
                  数值代表补偿毫秒数，改完重新点「启动推流」生效。
                </p>
              </el-alert>

              <!-- 推流地址展示 -->
              <div
                v-if="rtmpServerRunning && streamUrls"
                class="rtmp-urls"
              >
                <h5>拉流地址（第三方平台可通过以下地址拉取全局画布流）</h5>
                <div
                  v-if="streamUrls.flv_url"
                  class="url-item"
                >
                  <span class="url-label">HTTP-FLV:</span>
                  <code>{{ streamUrls.flv_url }}</code>
                  <el-button
                    size="small"
                    @click="copyToClipboard(streamUrls.flv_url)"
                  >
                    复制
                  </el-button>
                </div>
                <div
                  v-if="streamUrls.ws_flv_url"
                  class="url-item"
                >
                  <span class="url-label">WS-FLV:</span>
                  <code>{{ streamUrls.ws_flv_url }}</code>
                  <el-button
                    size="small"
                    @click="copyToClipboard(streamUrls.ws_flv_url)"
                  >
                    复制
                  </el-button>
                </div>
                <div
                  v-if="streamUrls.webrtc_url"
                  class="url-item"
                >
                  <span class="url-label">WebRTC:</span>
                  <code>{{ streamUrls.webrtc_url }}</code>
                  <el-button
                    size="small"
                    @click="copyToClipboard(streamUrls.webrtc_url)"
                  >
                    复制
                  </el-button>
                </div>
                <div
                  v-if="streamUrls.rtmp_url"
                  class="url-item"
                >
                  <span class="url-label">RTMP:</span>
                  <code>{{ streamUrls.rtmp_url }}</code>
                  <el-button
                    size="small"
                    @click="copyToClipboard(streamUrls.rtmp_url)"
                  >
                    复制
                  </el-button>
                </div>
                <div
                  v-if="streamUrls.rtsp_url"
                  class="url-item"
                >
                  <span class="url-label">RTSP:</span>
                  <code>{{ streamUrls.rtsp_url }}</code>
                  <el-button
                    size="small"
                    @click="copyToClipboard(streamUrls.rtsp_url)"
                  >
                    复制
                  </el-button>
                </div>
              </div>

              <!-- 操作按钮 -->
              <div class="rtmp-server-actions">
                <el-button
                  :type="rtmpServerRunning ? 'danger' : 'primary'"
                  :loading="rtmpServerLoading"
                  @click="handleToggleRtmpServer"
                >
                  {{ rtmpServerRunning ? '停止推流服务器' : '启动推流服务器' }}
                </el-button>
              </div>
            </div>
          </div>
        </el-tab-pane>

        <!-- 语音播报（TTS） -->
        <el-tab-pane
          label="语音播报"
          name="tts"
        >
          <div class="settings-section">
            <el-form label-width="140px">
              <el-form-item label="启用语音播报">
                <el-switch
                  v-model="ttsForm.enabled"
                  @change="applyTTSConfig"
                />
                <el-tag
                  size="small"
                  :type="ttsStore.backend === 'rust_tts' ? 'success' : 'info'"
                  style="margin-left: 12px"
                >
                  {{ ttsBackendLabel }}
                </el-tag>
              </el-form-item>

              <el-form-item label="语音风格">
                <el-radio-group
                  v-model="ttsForm.voiceType"
                  @change="applyTTSPreset"
                >
                  <el-radio-button value="narration">
                    旁白
                  </el-radio-button>
                  <el-radio-button value="announcement">
                    公告
                  </el-radio-button>
                  <el-radio-button value="warning">
                    警告
                  </el-radio-button>
                  <el-radio-button value="gentle">
                    温和
                  </el-radio-button>
                </el-radio-group>
              </el-form-item>

              <el-form-item label="语速">
                <el-slider
                  v-model="ttsForm.rate"
                  :min="ttsRateRange[0]"
                  :max="ttsRateRange[1]"
                  :step="0.05"
                  show-input
                  @change="applyTTSConfig"
                />
              </el-form-item>

              <el-form-item label="音调">
                <el-slider
                  v-model="ttsForm.pitch"
                  :min="ttsPitchRange[0]"
                  :max="ttsPitchRange[1]"
                  :step="0.05"
                  show-input
                  :disabled="!ttsStore.capabilities.supportsPitch"
                  @change="applyTTSConfig"
                />
                <div
                  v-if="!ttsStore.capabilities.supportsPitch"
                  class="form-tip"
                >
                  当前合成后端不支持音调调节
                </div>
              </el-form-item>

              <el-form-item label="音量">
                <el-slider
                  v-model="ttsForm.volume"
                  :min="0"
                  :max="1"
                  :step="0.05"
                  show-input
                  @change="applyTTSConfig"
                />
              </el-form-item>

              <el-form-item label="系统语音">
                <el-select
                  v-model="ttsForm.voice"
                  clearable
                  placeholder="系统默认语音"
                  style="width: 320px"
                  :disabled="!ttsStore.capabilities.supportsVoiceSelection"
                  @change="applyTTSConfig"
                >
                  <el-option
                    v-for="voice in ttsStore.availableVoices"
                    :key="voice.name"
                    :label="`${voice.name} (${voice.lang})`"
                    :value="voice.name"
                  />
                </el-select>
                <el-button
                  size="small"
                  style="margin-left: 8px"
                  @click="refreshTTSVoices"
                >
                  刷新
                </el-button>
              </el-form-item>

              <el-form-item label="试听">
                <el-button
                  type="primary"
                  size="small"
                  :disabled="!ttsStore.isAvailable"
                  @click="previewTTS"
                >
                  试听
                </el-button>
                <el-button
                  size="small"
                  :disabled="!ttsStore.isSpeaking"
                  @click="ttsStore.stop()"
                >
                  停止
                </el-button>
              </el-form-item>
            </el-form>
          </div>
        </el-tab-pane>
        <!-- AI在线模型 -->
        <el-tab-pane
          label="AI在线模型"
          name="online-model"
        >
          <div class="settings-section">
            <el-form label-width="140px">
              <el-form-item label="启用在线模型">
                <el-switch v-model="onlineModelForm.enabled" />
                <span style="margin-left: 12px; font-size: 12px; color: var(--oem-text-dim, #7D8DA1);">
                  联网时优先使用在线模型，离线自动回退知识库
                </span>
              </el-form-item>

              <el-form-item label="API地址">
                <el-input
                  v-model="onlineModelForm.apiUrl"
                  placeholder="https://api.deepseek.com/v1"
                  style="width: 360px"
                />
              </el-form-item>

              <el-form-item label="API Key">
                <el-input
                  v-model="onlineModelForm.apiKey"
                  type="password"
                  show-password
                  placeholder="输入API Key"
                  style="width: 360px"
                />
              </el-form-item>

              <el-form-item label="模型名称">
                <el-select
                  v-model="onlineModelForm.modelName"
                  style="width: 360px"
                  filterable
                  allow-create
                >
                  <el-option label="DeepSeek-V3 (deepseek-chat)" value="deepseek-chat" />
                  <el-option label="DeepSeek-R1 (deepseek-reasoner)" value="deepseek-reasoner" />
                  <el-option label="Qwen2.5-72B (qwen2.5-72b-instruct)" value="qwen2.5-72b-instruct" />
                  <el-option label="GLM-4 (glm-4)" value="glm-4" />
                  <el-option label="Mistral-Large (mistral-large-latest)" value="mistral-large-latest" />
                </el-select>
              </el-form-item>

              <el-form-item label="回答风格">
                <el-radio-group v-model="onlineModelForm.temperature">
                  <el-radio-button :value="0.3">精确</el-radio-button>
                  <el-radio-button :value="0.7">均衡</el-radio-button>
                  <el-radio-button :value="1.0">创意</el-radio-button>
                </el-radio-group>
              </el-form-item>

              <el-form-item label="测试连接">
                <el-button
                  type="primary"
                  size="small"
                  :loading="onlineModelTesting"
                  :disabled="!onlineModelForm.enabled || !onlineModelForm.apiKey"
                  @click="testOnlineModel"
                >
                  测试连接
                </el-button>
                <el-tag
                  v-if="onlineModelTestResult"
                  size="small"
                  :type="onlineModelTestResult.success ? 'success' : 'danger'"
                  style="margin-left: 12px"
                >
                  {{ onlineModelTestResult.message }}
                </el-tag>
              </el-form-item>
            </el-form>
          </div>
        </el-tab-pane>

        <!-- 角色切换 -->
        <el-tab-pane
          label="角色切换"
          name="role"
        >
          <div class="settings-section">
            <el-form label-width="140px">
              <el-form-item label="当前角色">
                <el-tag
                  :type="roleStore.isTeacher ? 'primary' : 'success'"
                  size="large"
                >
                  {{ roleStore.roleLabel }}
                </el-tag>
              </el-form-item>

              <el-form-item label="切换角色">
                <el-radio-group v-model="pendingRole">
                  <el-radio value="teacher">
                    教师端
                  </el-radio>
                  <el-radio value="student">
                    学生端
                  </el-radio>
                </el-radio-group>
              </el-form-item>

              <el-form-item
                v-if="pendingRole === 'student'"
                label="教师端IP"
              >
                <el-input
                  v-model="pendingTeacherIp"
                  placeholder="请输入教师端IP地址"
                  style="width: 300px"
                />
                <div
                  class="form-tip"
                  style="margin-top: 8px; color: var(--oem-text-dim, #7D8DA1); font-size: 12px;"
                >
                  切换为学生端后，将连接到指定教师端进行互动学习
                </div>
              </el-form-item>

              <el-form-item>
                <el-button
                  type="primary"
                  :disabled="pendingRole === roleStore.currentRole"
                  @click="handleRoleSwitch"
                >
                  确认切换
                </el-button>
              </el-form-item>
            </el-form>
          </div>
        </el-tab-pane>

        <!-- 关于 -->
        <el-tab-pane
          label="关于"
          name="about"
        >
          <div class="about-in-settings">
            <slot name="about">
              <div />
            </slot>
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch, reactive, onMounted } from 'vue';
import { RefreshLeft, Check, FolderOpened } from '@/components/icons';
import { ElMessage } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { useRoleStore } from '@/stores/roleStore';
import { useTTSStore } from '@/stores/ttsStore';
import { useRouter } from 'vue-router';

const roleStore = useRoleStore();
const router = useRouter();

// ==================== 语音播报（TTS）设置 ====================

const ttsStore = useTTSStore();

const ttsForm = reactive({
  enabled: true,
  rate: 1.0,
  pitch: 1.0,
  volume: 1.0,
  voiceType: 'narration',
  voice: null
});

const ttsRateRange = computed(() => ttsStore.capabilities.rateRange || [0.5, 2.0]);
const ttsPitchRange = computed(() => ttsStore.capabilities.pitchRange || [0.5, 2.0]);

const ttsBackendLabel = computed(() => {
  if (ttsStore.backend === 'rust_tts') { return 'Windows SAPI（原生）'; }
  if (ttsStore.backend === 'browser') { return '浏览器语音合成'; }
  return ttsStore.backend || '未初始化';
});

const syncTTSForm = () => {
  ttsForm.enabled = ttsStore.enabled;
  ttsForm.rate = ttsStore.rate;
  ttsForm.pitch = ttsStore.pitch;
  ttsForm.volume = ttsStore.volume;
  ttsForm.voiceType = ttsStore.voiceType;
  ttsForm.voice = ttsStore.selectedVoice;
};

const applyTTSConfig = () => {
  ttsStore.setConfig({
    enabled: ttsForm.enabled,
    rate: ttsForm.rate,
    pitch: ttsForm.pitch,
    volume: ttsForm.volume,
    voiceType: ttsForm.voiceType,
    voice: ttsForm.voice
  });
};

const applyTTSPreset = () => {
  ttsStore.usePreset(ttsForm.voiceType);
  syncTTSForm();
};

const refreshTTSVoices = async () => {
  const voices = await ttsStore.refreshVoices();
  ElMessage.success(`已刷新语音列表（${(voices || []).length} 个）`);
};

const previewTTS = () => {
  ttsStore.speak('你好，这是语音播报效果试听。', { voiceType: ttsForm.voiceType });
};

onMounted(async () => {
  try {
    await ttsStore.init();
  } catch (error) {
    console.warn('[SettingsDialog] TTS 初始化失败:', error);
  }
  syncTTSForm();
});

// ==================== AI在线模型设置 ====================

const ONLINE_MODEL_STORAGE_KEY = 'qa-online-model-config';

const defaultOnlineModelConfig = {
  enabled: false,
  apiUrl: 'https://api.deepseek.com/v1',
  apiKey: '',
  modelName: 'deepseek-chat',
  temperature: 0.3
};

const onlineModelForm = reactive({ ...defaultOnlineModelConfig });
const onlineModelTesting = ref(false);
const onlineModelTestResult = ref(null);

const loadOnlineModelConfig = () => {
  try {
    const raw = localStorage.getItem(ONLINE_MODEL_STORAGE_KEY);
    if (raw) {
      const saved = JSON.parse(raw);
      Object.assign(onlineModelForm, defaultOnlineModelConfig, saved);
    }
  } catch (e) {
    console.warn('[SettingsDialog] 加载在线模型配置失败:', e);
  }
};

const saveOnlineModelConfig = () => {
  try {
    localStorage.setItem(ONLINE_MODEL_STORAGE_KEY, JSON.stringify({ ...onlineModelForm }));
  } catch (e) {
    console.warn('[SettingsDialog] 保存在线模型配置失败:', e);
  }
};

const testOnlineModel = async () => {
  onlineModelTesting.value = true;
  onlineModelTestResult.value = null;
  try {
    const url = onlineModelForm.apiUrl.replace(/\/+$/, '') + '/chat/completions';
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${onlineModelForm.apiKey}`
      },
      body: JSON.stringify({
        model: onlineModelForm.modelName,
        messages: [{ role: 'user', content: '你好' }],
        max_tokens: 16,
        temperature: 0.3
      }),
      signal: AbortSignal.timeout(15000)
    });

    if (response.ok) {
      const data = await response.json();
      const reply = data.choices?.[0]?.message?.content || '';
      onlineModelTestResult.value = {
        success: true,
        message: `连接成功，模型回复: ${reply.slice(0, 30)}`
      };
    } else {
      const errText = await response.text().catch(() => '');
      onlineModelTestResult.value = {
        success: false,
        message: `HTTP ${response.status}: ${errText.slice(0, 80)}`
      };
    }
  } catch (error) {
    onlineModelTestResult.value = {
      success: false,
      message: error.name === 'TimeoutError' ? '连接超时（15秒）' : (error.message || '连接失败')
    };
  } finally {
    onlineModelTesting.value = false;
  }
};

loadOnlineModelConfig();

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

const localSettings = ref({ ...props.settings });
watch(() => props.settings, (newSettings) => {
  if (newSettings) {
    localSettings.value = { ...newSettings };
  }
}, { deep: true });

// ==================== State ====================

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
});

const activeTab = computed({
  get: () => props.activeTab,
  set: (val) => emit('update:activeTab', val)
});

// 角色切换状态
const pendingRole = ref(roleStore.currentRole);
const pendingTeacherIp = ref(roleStore.targetTeacherIp);

watch(() => roleStore.currentRole, (val) => {
  pendingRole.value = val;
});
watch(() => roleStore.targetTeacherIp, (val) => {
  pendingTeacherIp.value = val;
});

const handleRoleSwitch = async () => {
  if (pendingRole.value === 'student') {
    await roleStore.switchToStudent(pendingTeacherIp.value);
    router.push('/student');
    ElMessage.success('已切换为学生端模式');
  } else {
    await roleStore.switchToTeacher();
    router.push('/teacher');
    ElMessage.success('已切换为教师端模式');
  }
};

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
  streamName: 'canvas',
  cinema_mode: false,
  // 音画同步补偿(ms)：>0 声音延后，<0 声音提前；0 = 不补偿。默认沿用全局设置
  avSyncMs: Number(props.settings?.avSyncMs ?? 0)
});

// 音画同步补偿变化时同步到全局设置（随“保存设置”持久化，工具栏“开始直播”同样生效）
function handleAvSyncChange(val) {
  if (props.settings) {
    localSettings.value.avSyncMs = Number(val) || 0
  }
}

// 监听自定义码率变化，同步到 settings
watch(customVideoBitrate, (val) => {
  if (localSettings.value.videoBitrate === 0) {
    emit('save-settings', { ...localSettings.value, videoBitrate: val });
  }
});

// ==================== Methods ====================

function handleSaveSettings() {
  // 如果选择了自定义码率，使用自定义值
  const updatedSettings = { ...localSettings.value };

  if (updatedSettings.videoBitrate === 0) {
    updatedSettings.videoBitrate = customVideoBitrate.value;
  }

  // 确保音画同步补偿值一并保存
  updatedSettings.avSyncMs = Number(rtmpStreamConfig.value.avSyncMs ?? updatedSettings.avSyncMs ?? 0);

  // 保存在线模型配置到 localStorage
  saveOnlineModelConfig();

  emit('save-settings', updatedSettings);
}

function handleResetSettings() {
  emit('reset-settings');
}

// 选择录像文件保存路径
async function handleSelectRecordingPath() {
  try {
    console.log('[设置] 开始选择录像保存路径...');

    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: localSettings.value.recordingPath || undefined,
      title: '选择录像文件保存路径'
    });

    if (selected) {
      let path = '';

      if (typeof selected === 'string') {
        path = selected;
      } else if (selected && typeof selected === 'object') {
        if (selected.path) {
          path = selected.path;
        } else if (selected.url) {
          path = selected.url.replace('file://', '');
        } else {
          path = String(selected);
        }
      }

      if (path && path !== 'null' && path !== 'undefined' && path.trim() !== '') {
        localSettings.value.recordingPath = path;
        ElMessage.success('路径已更新: ' + path);
        console.log('[设置] 录像保存路径已更新:', path);
      } else {
        ElMessage.warning('未能获取有效的路径');
      }
    } else {
      ElMessage.info('未选择文件夹');
    }
  } catch (error) {
    console.error('[设置] 选择路径失败:', error);
    if (error.message && error.message.includes('cancelled')) {
      ElMessage.info('已取消选择');
    } else {
      ElMessage.error('选择路径失败: ' + (error.message || error));
    }
  }
}

// 重置录像路径为默认值
async function handleResetRecordingPath() {
  try {
    const defaultPath = await invoke('get_default_recording_path');
    if (defaultPath && typeof defaultPath === 'string') {
      localSettings.value.recordingPath = defaultPath;
      ElMessage.success('已重置为默认路径: ' + defaultPath);
    }
  } catch (error) {
    console.error('[设置] 重置路径失败:', error);
    ElMessage.error('重置路径失败');
  }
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
      await invoke('stop_canvas_live_streaming', {
        streamId: rtmpStreamConfig.value.streamName
      });
      rtmpServerRunning.value = false;
      streamUrls.value = null;
      ElMessage.info('推流服务器已停止');
    } else {
      // 🎯 关键：必须先收起全屏"系统设置"弹窗，让视频展示区域(.video-area)
      // 在教师屏幕上恢复可见，再做屏幕采集。
      // GStreamer 桌面捕获(d3d11screencapturesrc)抓的是屏幕真实像素，若弹窗还盖着
      // 视频区域，学生端/第三方拉到的将是"设置弹窗画面"而非视频展示区域。
      visible.value = false
      // 等待 el-dialog 遮罩移除、界面完成重绘后再量测/启动，确保首帧采样时画面已还原
      await new Promise(resolve => setTimeout(resolve, 400))

      // 🎯 弹窗收起后，重新获取左侧视频展示区域（.video-area）的屏幕坐标，
      // 仅推画布内容而非整个窗口/桌面。与 TeacherWindow.vue 的 TCP 直播逻辑一致。
      let cropConfig = {};
      let winCropConfig = {};
      try {
        const windowModule = await import('@tauri-apps/api/webviewWindow')
        const getCurrentFn = windowModule.getCurrentWindow || windowModule.WebviewWindow?.getCurrent
        if (getCurrentFn) {
          const currentWindow = getCurrentFn()
          // innerPosition: 窗口内容区左上角的屏幕坐标；innerSize: 内容区物理尺寸（均不含系统边框）
          const [innerPos, innerSize] = await Promise.all([
            currentWindow.innerPosition(),
            currentWindow.innerSize(),
          ])

          // 🎯 推流区域 = 视频展示区域（.video-area），不再回退到 .main-content，
          // 否则会把「信号源预览栏 + 整个左侧内容区」推给学生端。
          const videoArea = document.querySelector('.video-area')
          if (videoArea) {
            const rect = videoArea.getBoundingClientRect()
            // CSS 坐标须乘 devicePixelRatio 换算成物理像素
            const dpr = window.devicePixelRatio || 1
            // 方案A：屏幕绝对坐标（后端 d3d11screencapturesrc crop，DPI/多显示器下易错位，仅作回退）
            cropConfig = {
              crop_x: Math.round(rect.left * dpr + innerPos.x),
              crop_y: Math.round(rect.top * dpr + innerPos.y),
              crop_width: Math.round(rect.width * dpr),
              crop_height: Math.round(rect.height * dpr),
            }
            // 方案B（推荐）：画布区域在窗口内的相对坐标 + 窗口内容区物理尺寸。
            // 后端按「整窗捕获 + videobox 相对裁剪」出图，坐标系锚定捕获帧本身，规避 DPI/多显示器换算误差
            winCropConfig = {
              window_crop_x: Math.round(rect.left * dpr),
              window_crop_y: Math.round(rect.top * dpr),
              window_crop_width: Math.round(rect.width * dpr),
              window_crop_height: Math.round(rect.height * dpr),
              window_content_width: Math.round(innerSize.width),
              window_content_height: Math.round(innerSize.height),
            }
            console.log('[RTMP推流] 画布裁剪区域:', { screenCrop: cropConfig, winCrop: winCropConfig, dpr, innerPos, innerSize, rect })
          } else {
            console.warn('[RTMP推流] 未找到视频展示区域元素(.video-area)，将走窗口/全屏回退')
          }
        }
      } catch (e) {
        console.warn('[RTMP推流] 获取画布坐标失败，将回退到后端窗口/全屏采集:', e)
      }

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
          cinema_mode: rtmpStreamConfig.value.cinema_mode,
          av_sync_ms: Number(rtmpStreamConfig.value.avSyncMs ?? 0),
          // 优先用方案B（窗口内相对坐标 → 后端窗口捕获+videobox 裁剪），
          // 同时保留方案A屏幕坐标作为后端回退兜底
          ...winCropConfig,
          ...cropConfig,
        }
      });

      streamUrls.value = result;
      rtmpServerRunning.value = true;
      // 重新打开"系统设置 → RTMP推流"可查看拉流地址并停止推流
      const audioNote = result && result.note ? `（${result.note}）` : '';
      ElMessage.success('推流服务器已启动' + audioNote + '（设置弹窗已自动收起，重新打开系统设置→RTMP推流可查看地址/停止）');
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
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
    padding: 5px 8px;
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
    font-size: 14px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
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

.path-selector {
  display: flex;
  align-items: center;
  width: 100%;
}

.form-tip {
  font-size: $font-size-sm;
  color: var(--oem-text-dim, #7D8DA1);
}

.registration-in-settings,
.about-in-settings {
  padding: 20px;
}

/* RTMP 推流服务器样式 */
.rtmp-server-container {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  padding: 20px;

  .rtmp-server-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 20px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--oem-border, #1B2432);

    h4 {
      margin: 0;
      font-size: $font-size-base;
      color: var(--oem-text, #D6DFE9);
      font-weight: 600;
    }
  }

  .rtmp-urls {
    margin-top: 20px;
    padding: 15px;
    background: var(--oem-app-bg, #05070C);
    border-radius: 6px;

    h5 {
      margin: 0 0 10px 0;
      font-size: $font-size-sm;
      color: var(--oem-text-dim, #7D8DA1);
    }

    .url-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 8px 0;
      border-bottom: 1px solid var(--oem-border, #1B2432);

      &:last-child {
        border-bottom: none;
      }

      .url-label {
        font-size: $font-size-sm;
        color: var(--oem-text-dim, #7D8DA1);
        min-width: 50px;
      }

      code {
        flex: 1;
        font-family: 'Courier New', monospace;
        font-size: $font-size-sm;
        color: var(--oem-primary, #3B82F6);
        background: var(--oem-panel-bg-2, #0E1522);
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
