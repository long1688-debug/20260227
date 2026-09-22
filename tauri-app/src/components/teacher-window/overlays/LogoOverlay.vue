<template>
  <div
    v-if="store.logo.enabled"
    class="logo-overlay"
    :style="logoPositionStyle"
  >
    <div class="logo-content">
      <img
        v-if="store.logo.type === 'icon' && store.logo.iconUrl"
        :src="store.logo.iconUrl"
        class="logo-icon"
      >
      <span
        v-else
        class="logo-text"
      >{{ store.logo.text }}</span>
    </div>
    <button
      class="logo-close"
      @click="store.toggleLogo(false)"
    >
      ✕
    </button>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useAidToolsStore } from '@/stores/aidToolsStore'

const store = useAidToolsStore()

const logoPositionStyle = computed(() => {
  const positionMap = {
    'top-left': { top: '20px', left: '20px' },
    'top-right': { top: '20px', right: '20px' },
    'bottom-left': { bottom: '20px', left: '20px' },
    'bottom-right': { bottom: '20px', right: '20px' }
  }
  return {
    ...positionMap[store.logo.position],
    color: store.logo.color
  }
})
</script>

<style scoped>
.logo-overlay {
  position: absolute;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: rgba(0, 0, 0, 0.5);
  border-radius: 8px;
  pointer-events: auto;
  z-index: 99990;
  backdrop-filter: blur(4px);
}

.logo-content {
  display: flex;
  align-items: center;
}

.logo-text {
  font-size: 16px;
  font-weight: bold;
  text-shadow: 0 2px 4px rgba(0, 0, 0, 0.5);
}

.logo-icon {
  height: 32px;
  width: 32px;
  object-fit: contain;
}

.logo-close {
  background: transparent;
  border: none;
  color: rgba(255, 255, 255, 0.6);
  cursor: pointer;
  font-size: 14px;
  padding: 2px 6px;
  border-radius: 4px;
  transition: all 0.2s;
}

.logo-close:hover {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}
</style>
