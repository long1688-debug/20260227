<template>
  <div class="float-toolbar" @click.stop>
    <button
      class="float-btn float-btn--primary"
      :class="{ active: handRaised }"
      @click="$emit('toggle-hand')"
    >
      <span class="float-btn-icon">✋</span>
      <span class="float-btn-label">{{ handRaised ? '已举手' : '举手' }}</span>
    </button>

    <div class="float-btn-group">
      <button
        class="float-btn float-btn--secondary"
        @click="$emit('toggle-fullscreen')"
      >
        <span class="float-btn-icon">⛶</span>
        <span class="float-btn-label">全屏</span>
      </button>

      <button
        class="float-btn float-btn--secondary"
        @click="$emit('reconnect')"
      >
        <span class="float-btn-icon">🔄</span>
        <span class="float-btn-label">重连</span>
      </button>

      <button
        class="float-btn float-btn--secondary"
        @click="$emit('open-settings')"
      >
        <span class="float-btn-icon">⚙️</span>
        <span class="float-btn-label">设置</span>
      </button>

      <button
        class="float-btn float-btn--danger"
        @click="$emit('exit')"
      >
        <span class="float-btn-icon">✕</span>
        <span class="float-btn-label">退出</span>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  handRaised: boolean;
  isImmersive: boolean;
}>();

defineEmits<{
  'toggle-hand': [];
  'toggle-fullscreen': [];
  reconnect: [];
  exit: [];
  'open-settings': [];
}>();
</script>

<style scoped>
.float-toolbar {
  position: fixed;
  bottom: 0;
  left: 0;
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 12px 16px;
  background: #1a1a1a;
  z-index: 100;
}

.float-btn-group {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: center;
}

.float-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 8px 12px;
  border: none;
  border-radius: 8px;
  background: #333;
  color: #fff;
  min-width: 56px;
  min-height: 56px;
}

.float-btn:active {
  background: #555;
}

.float-btn--primary {
  background: #409eff;
}

.float-btn--primary:active {
  background: #3a8ee6;
}

.float-btn--primary.active {
  background: #e6a23c;
}

.float-btn--danger {
  background: #f56c6c;
}

.float-btn--danger:active {
  background: #d94c4c;
}

.float-btn-icon {
  font-size: 20px;
}

.float-btn-label {
  font-size: 10px;
}
</style>
