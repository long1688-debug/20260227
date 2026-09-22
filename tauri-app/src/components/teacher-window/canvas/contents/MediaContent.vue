<template>
  <div class="media-content-wrapper">
    <!-- 根据媒体类型渲染不同内容 -->
    <!-- 📹 摄像头类 -->
    <LocalCameraContent
      v-if="isLocalCamera"
      :source="source"
    />
    <NetworkCameraContent
      v-else-if="isNetworkCamera"
      ref="networkCameraRef"
      :source="source"
      @ptz-click="handlePtzClick"
    />

    <!-- 🎬 视频类 -->
    <LocalVideoContent
      v-else-if="isLocalVideo"
      :source="source"
    />
    <NetworkStreamContent
      v-else-if="isNetworkStream"
      :source="source"
    />

    <!-- 🖼️ 图片类 -->
    <ImageContent
      v-else-if="isImage"
      :source="source"
    />

    <!-- 📄 文档类（支持翻页） -->
    <PdfContent
      v-else-if="isPdf"
      :source="source"
    />
    <PptContent
      v-else-if="isPpt"
      :source="source"
    />
    <WordContent
      v-else-if="isWord"
      :source="source"
    />
    <ExcelContent
      v-else-if="isExcel"
      :source="source"
    />

    <!-- 🍎 投屏类 -->
    <AirPlayContent
      v-else-if="isAirPlay"
      :source="source"
    />

    <!-- 🌍 其他 -->
    <WebpageContent
      v-else-if="isWebpage"
      :source="source"
    />
    <RemoteDesktopContent
      v-else-if="isRemoteDesktop"
      :source="source"
    />
    <TextContent
      v-else-if="isText"
      :source="source"
    />
    <MindmapContent
      v-else-if="isMindmap"
      :source="source"
      @request-edit="emit('request-edit')"
    />

    <!-- 默认占位符 -->
    <DefaultContent
      v-else
      :source="source"
    />

    <!-- 🎬 蓝绿背景抠像（滤镜 → 背景抠像）：必须放在最后，保证合成/显示时压在最上层 -->
    <ChromaKeyLayer
      v-if="chromaKeyEnabled"
      :source="source"
    />

    <!-- 通用控制栏（可选） -->
    <div
      v-if="showControls && hasControls"
      class="media-controls"
    >
      <MediaControls
        :source="source"
        @play="handlePlay"
        @pause="handlePause"
        @volume-change="handleVolumeChange"
      />
    </div>
  </div>
</template>

<script setup>import { computed, ref } from 'vue';
import { MEDIA_TYPES } from '@/types/mediaTypes';
// 导入各类内容组件
import LocalCameraContent from './LocalCameraContent.vue';
import NetworkCameraContent from './NetworkCameraContent.vue';
import LocalVideoContent from './LocalVideoContent.vue';
import NetworkStreamContent from './NetworkStreamContent.vue';
import ImageContent from './ImageContent.vue';
import PdfContent from './PdfContent.vue';
import PptContent from './PptContent.vue';
import WordContent from './WordContent.vue';
import ExcelContent from './ExcelContent.vue';
import WebpageContent from './WebpageContent.vue';
import RemoteDesktopContent from './RemoteDesktopContent.vue';
import TextContent from './TextContent.vue';
import MindmapContent from './MindmapContent.vue';
import AirPlayContent from './AirPlayContent.vue';
import DefaultContent from './DefaultContent.vue';
import MediaControls from './MediaControls.vue';
// 🎬 蓝绿背景抠像覆盖层（滤镜 → 背景抠像）
import ChromaKeyLayer from '../ChromaKeyLayer.vue';
const props = defineProps({
 source: {
 type: Object,
 required: true
 },
 showControls: {
 type: Boolean,
 default: false
 }
});
const emit = defineEmits(['play', 'pause', 'volume-change', 'error', 'ptz-click', 'request-edit']);

// NetworkCameraContent 组件引用
const networkCameraRef = ref(null);

// 暴露给父组件的方法
defineExpose({
  networkCameraRef
});

// 类型判断计算属性
const isLocalCamera = computed(() => props.source.type === MEDIA_TYPES.LOCAL_CAMERA);
const isNetworkCamera = computed(() => props.source.type === MEDIA_TYPES.NETWORK_CAMERA);
const isLocalVideo = computed(() => props.source.type === MEDIA_TYPES.LOCAL_VIDEO);
const isNetworkStream = computed(() => props.source.type === MEDIA_TYPES.NETWORK_STREAM);
const isImage = computed(() => props.source.type === MEDIA_TYPES.IMAGE);
const isPdf = computed(() => props.source.type === MEDIA_TYPES.PDF);
const isPpt = computed(() => props.source.type === MEDIA_TYPES.PPT);
const isWord = computed(() => props.source.type === MEDIA_TYPES.WORD);
const isExcel = computed(() => props.source.type === MEDIA_TYPES.EXCEL);
const isWebpage = computed(() => props.source.type === MEDIA_TYPES.WEBPAGE);
const isRemoteDesktop = computed(() => props.source.type === MEDIA_TYPES.REMOTE_DESKTOP);
const isText = computed(() => props.source.type === MEDIA_TYPES.TEXT);
const isMindmap = computed(() => props.source.type === MEDIA_TYPES.MINDMAP);
const isAirPlay = computed(() => props.source.type === MEDIA_TYPES.AIRPLAY || props.source.type === MEDIA_TYPES.MOBILE_CAST);
// 是否需要显示控制栏
const hasControls = computed(() => {
 return isLocalVideo.value || isNetworkStream.value || isLocalCamera.value;
});
// 🎬 是否开启蓝绿背景抠像（滤镜 → 背景抠像）
const chromaKeyEnabled = computed(() => !!props.source?.filters?.chromaKey?.enabled);
// 事件处理
const handlePlay = () => {
 emit('play');
};
const handlePause = () => {
 emit('pause');
};
const handleVolumeChange = (volume) => {
 emit('volume-change', volume);
};
// PTZ 点击事件转发
const handlePtzClick = (data) => {
  emit('ptz-click', data);
};
</script>

<style scoped lang="scss">
.media-content-wrapper {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
}

.media-controls {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  background: rgba(0, 0, 0, 0.7);
  padding: 8px;
}
</style>
