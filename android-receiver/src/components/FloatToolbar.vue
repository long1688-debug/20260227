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
  background: var(--oem-panel-bg, #0A0F18);
  border-top: 1px solid var(--oem-border, #1B2432);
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
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  background: var(--oem-hover, #16202E);
  color: var(--oem-text, #D6DFE9);
  min-width: 56px;
  min-height: 56px;
}

.float-btn:active {
  background: var(--oem-panel-bg-2, #0E1522);
}

.float-btn--primary {
  background: var(--oem-primary, #3B82F6);
  border-color: var(--oem-primary, #3B82F6);
  color: #fff;
}

.float-btn--primary:active {
  filter: brightness(0.9);
}

.float-btn--primary.active {
  background: #e6a23c;
  border-color: #e6a23c;
}

.float-btn--danger {
  background: rgba(239, 68, 68, 0.2);
  border-color: rgba(239, 68, 68, 0.5);
  color: #fca5a5;
}

.float-btn--danger:active {
  background: rgba(239, 68, 68, 0.35);
}

.float-btn-icon {
  font-size: 20px;
}

.float-btn-label {
  font-size: 10px;
}
</style>
