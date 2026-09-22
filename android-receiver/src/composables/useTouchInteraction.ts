import { useReceiverStore } from '../stores/receiverStore';

export function useTouchInteraction() {
  const store = useReceiverStore();

  let touchStartX = 0;
  let touchStartY = 0;
  let floatBarTimer: ReturnType<typeof setTimeout> | null = null;

  function onContainerTap() {
    store.setShowFloatBar(!store.showFloatBar);
    if (store.showFloatBar) {
      scheduleAutoHide();
    }
  }

  function onTouchStart(e: TouchEvent) {
    if (e.touches.length > 0) {
      touchStartX = e.touches[0].clientX;
      touchStartY = e.touches[0].clientY;
    }
  }

  function onTouchMove(e: TouchEvent) {
    if (e.touches.length > 0) {
      const dx = e.touches[0].clientX - touchStartX;
      const dy = e.touches[0].clientY - touchStartY;
      const distance = Math.sqrt(dx * dx + dy * dy);
      if (distance > 10 && store.showFloatBar) {
        store.setShowFloatBar(false);
        if (floatBarTimer) {
          clearTimeout(floatBarTimer);
          floatBarTimer = null;
        }
      }
    }
  }

  function scheduleAutoHide() {
    if (floatBarTimer) {
      clearTimeout(floatBarTimer);
    }
    floatBarTimer = setTimeout(() => {
      store.setShowFloatBar(false);
    }, 3000);
  }

  function cleanup() {
    if (floatBarTimer) {
      clearTimeout(floatBarTimer);
      floatBarTimer = null;
    }
  }

  return {
    onContainerTap,
    onTouchStart,
    onTouchMove,
    scheduleAutoHide,
    cleanup,
  };
}
