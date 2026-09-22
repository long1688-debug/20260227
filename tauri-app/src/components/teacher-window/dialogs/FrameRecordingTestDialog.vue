<template>
  <el-dialog
    v-model="visible"
    title="帧录制测试"
    width="600px"
    :close-on-click-modal="false"
  >
    <el-form label-width="120px">
      <el-form-item label="录制模式">
        <el-select
          v-model="recordingMode"
          placeholder="选择录制模式"
        >
          <el-option
            label="屏幕捕获录制"
            value="canvas"
          />
          <el-option
            label="直接帧编码录制"
            value="frame"
          />
        </el-select>
      </el-form-item>

      <el-form-item
        v-if="recordingMode === 'frame'"
        label="帧质量"
      >
        <el-slider
          v-model="frameQuality"
          :min="0.1"
          :max="1.0"
          :step="0.1"
          :format-tooltip="(val) => `${Math.round(val * 100)}%`"
        />
      </el-form-item>

      <el-form-item label="帧率">
        <el-select v-model="frameRate">
          <el-option
            label="15 fps"
            :value="15"
          />
          <el-option
            label="24 fps"
            :value="24"
          />
          <el-option
            label="30 fps"
            :value="30"
          />
          <el-option
            label="60 fps"
            :value="60"
          />
        </el-select>
      </el-form-item>

      <el-form-item label="输出格式">
        <el-select v-model="outputFormat">
          <el-option
            label="MP4"
            value="mp4"
          />
          <el-option
            label="MKV"
            value="mkv"
          />
        </el-select>
      </el-form-item>

      <el-form-item label="状态">
        <el-tag :type="isRecording ? 'danger' : 'info'">
          {{ isRecording ? '录制中...' : '未录制' }}
        </el-tag>
      </el-form-item>

      <el-form-item
        v-if="currentSessionId"
        label="会话ID"
      >
        <el-input
          v-model="currentSessionId"
          readonly
        />
      </el-form-item>

      <el-form-item
        v-if="outputPath"
        label="输出路径"
      >
        <el-input
          v-model="outputPath"
          readonly
        />
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="handleClose">
        关闭
      </el-button>
      <el-button
        v-if="!isRecording"
        type="primary"
        @click="handleStartRecording"
      >
        开始录制
      </el-button>
      <el-button
        v-else
        type="danger"
        @click="handleStopRecording"
      >
        停止录制
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, watch } from 'vue';
import { useRecording } from '@/composables/useRecording';

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  }
});

const emit = defineEmits(['update:modelValue']);

const visible = ref(props.modelValue);
const recordingMode = ref('frame');
const frameQuality = ref(0.8);
const frameRate = ref(30);
const outputFormat = ref('mp4');
const isRecording = ref(false);
const currentSessionId = ref('');
const outputPath = ref('');

const { recordingConfig, startCanvasRecording, stopCanvasRecording } = useRecording();

watch(() => props.modelValue, (val) => {
  visible.value = val;
});

watch(visible, (val) => {
  emit('update:modelValue', val);
});

// 监听录制模式变化
watch(recordingMode, (val) => {
  recordingConfig.recordingMode = val;
  recordingConfig.frameRecordingQuality = frameQuality.value;
});

// 监听帧质量变化
watch(frameQuality, (val) => {
  recordingConfig.frameRecordingQuality = val;
});

const handleStartRecording = async () => {
  try {
    // 这里需要获取实际的画布元素和索引
    // 为了测试，我们使用索引 0
    const index = 0;
    const videoElement = null; // 实际使用时需要传入
    const sourceName = '测试画布';

    await startCanvasRecording(index, videoElement, sourceName);
    isRecording.value = true;
  } catch (error) {
    console.error('开始录制失败:', error);
  }
};

const handleStopRecording = async () => {
  try {
    const index = 0;
    await stopCanvasRecording(index);
    isRecording.value = false;
  } catch (error) {
    console.error('停止录制失败:', error);
  }
};

const handleClose = () => {
  visible.value = false;
};
</script>

<style scoped>
.el-form-item {
  margin-bottom: 16px;
}
</style>
