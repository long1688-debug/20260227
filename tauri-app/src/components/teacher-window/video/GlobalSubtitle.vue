<template>
  <div
    v-if="showSubtitle"
    class="global-subtitle-overlay"
  >
    <div class="global-subtitle-box">
      <div
        v-if="originalText"
        class="global-subtitle-text global-subtitle-original"
      >
        {{ originalText }}
      </div>
      <div
        v-if="translatedText"
        class="global-subtitle-text global-subtitle-translated"
      >
        {{ translatedText }}
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useSubtitleStore } from '@/stores/subtitleStore'

const subtitleStore = useSubtitleStore()

// 是否只显示译文（翻译开启且关闭原文）
const onlyTranslation = computed(() => subtitleStore.onlyTranslation)

// 原文字幕：仅显示译文模式下不展示
const originalText = computed(() => {
  if (onlyTranslation.value) { return '' }
  return subtitleStore.displayOriginal || ''
})

// 译文字幕：翻译关闭时不展示
const translatedText = computed(() => {
  if (!subtitleStore.translationEnabled) { return '' }
  const translated = subtitleStore.displayTranslated || ''
  // 与原文完全一致时视为无需展示（例如目标语言与原文相同）
  if (translated && translated === subtitleStore.displayOriginal) { return '' }
  return translated
})

// 是否显示字幕：仅显示译文模式下必须等译文就绪，绝不回退显示原文
const showSubtitle = computed(() => {
  if (!subtitleStore.showSubtitles) { return false }
  return !!(originalText.value || translatedText.value)
})
</script>

<style lang="scss" scoped>
.global-subtitle-overlay {
  position: absolute;
  bottom: 30px;
  left: 0;
  right: 0;
  padding: 0 40px;
  background: transparent;
  z-index: 10000;
  pointer-events: none;
  display: flex;
  align-items: center;
  justify-content: center;

  .global-subtitle-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    max-width: 85%;
  }

  .global-subtitle-text {
    display: inline-block;
    padding: 10px 20px;
    background: rgba(0, 0, 0, 0.75);
    color: #ffffff;
    font-size: 22px;
    font-weight: 500;
    font-family: "Microsoft YaHei", "微软雅黑", "PingFang SC", "苹方", "Noto Sans SC", sans-serif;
    text-align: center;
    border-radius: 6px;
    text-shadow: 1px 1px 4px rgba(0, 0, 0, 0.9);
    line-height: 1.6;
    max-width: 100%;
    word-break: break-word;
  }

  // 译文行：字号略小、颜色偏冷，与原文形成层次
  .global-subtitle-translated {
    font-size: 18px;
    color: #d7e3f4;
    padding: 6px 16px;
  }
}
</style>
