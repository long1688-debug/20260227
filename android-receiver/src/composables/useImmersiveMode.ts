import { ref } from 'vue';
import { useReceiverStore } from '../stores/receiverStore';
import { ImmersiveModePlugin } from '../plugins/capacitor-plugins';

export function useImmersiveMode() {
  const store = useReceiverStore();
  const isImmersive = ref(false);

  async function enterImmersive() {
    try {
      await ImmersiveModePlugin.enterImmersiveMode();
      isImmersive.value = true;
      store.setImmersiveMode(true);
    } catch (e) {
      console.warn('[沉浸式] 进入失败:', e);
    }
  }

  async function exitImmersive() {
    try {
      await ImmersiveModePlugin.exitImmersiveMode();
      isImmersive.value = false;
      store.setImmersiveMode(false);
    } catch (e) {
      console.warn('[沉浸式] 退出失败:', e);
    }
  }

  async function toggleImmersive() {
    if (isImmersive.value) {
      await exitImmersive();
    } else {
      await enterImmersive();
    }
  }

  return {
    isImmersive,
    enterImmersive,
    exitImmersive,
    toggleImmersive,
  };
}
