<template>
  <div class="default-content">
    <div class="content-icon">
      <span>{{ getIcon() }}</span>
    </div>
    <h3>{{ source.name }}</h3>
    <p>{{ getTypeLabel() }}</p>
    <small v-if="!source.url && !source.file">暂无内容</small>
  </div>
</template>

<script setup>
import { computed } from 'vue';
import { getMediaTypeIcon, getMediaTypeLabel } from '@/types/mediaTypes';

const props = defineProps({
  source: {
    type: Object,
    required: true
  }
});

const getIcon = computed(() => {
  return getMediaTypeIcon(props.source.type);
});

const getTypeLabel = computed(() => {
  return getMediaTypeLabel(props.source.type);
});
</script>

<style scoped lang="scss">
.default-content {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: #2d3748;
  color: #718096;
  gap: 8px;

  .content-icon {
    font-size: 48px;
    opacity: 0.5;
  }

  h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 500;
    color: #a0aec0;
  }

  p {
    margin: 0;
    font-size: 12px;
  }

  small {
    font-size: 11px;
    opacity: 0.7;
  }
}
</style>