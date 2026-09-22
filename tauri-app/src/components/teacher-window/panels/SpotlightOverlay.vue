<template>
  <div
    v-if="enabled"
    class="spotlight-overlay"
    @mousemove="handleMouseMove"
  >
    <div
      class="spotlight-mask"
      :style="maskStyle"
    />
    <div
      class="spotlight-circle"
      :style="circleStyle"
    />
    <div
      class="spotlight-glow"
      :style="glowStyle"
    />
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'

const enabled = ref(false)
const size = ref(150)
const opacity = ref(0.6)
const color = ref('#FFFFFF')
const followMouse = ref(true)
const x = ref(50)
const y = ref(50)
const borderColor = ref('#FFD700')
const borderWidth = ref(2)

const maskStyle = computed(() => {
  const maskX = x.value * window.innerWidth / 100
  const maskY = y.value * window.innerHeight / 100
  const radius = size.value / 2

  return {
    background: `radial-gradient(circle ${radius}px at ${maskX}px ${maskY}px, transparent 0%, rgba(0, 0, 0, ${opacity.value}) 100%)`
  }
})

const circleStyle = computed(() => {
  const circleX = x.value * window.innerWidth / 100 - size.value / 2
  const circleY = y.value * window.innerHeight / 100 - size.value / 2

  return {
    left: `${circleX}px`,
    top: `${circleY}px`,
    width: `${size.value}px`,
    height: `${size.value}px`,
    borderColor: borderColor.value,
    borderWidth: `${borderWidth.value}px`
  }
})

const glowStyle = computed(() => {
  const glowX = x.value * window.innerWidth / 100 - size.value / 2 - 10
  const glowY = y.value * window.innerHeight / 100 - size.value / 2 - 10
  const glowSize = size.value + 20

  return {
    left: `${glowX}px`,
    top: `${glowY}px`,
    width: `${glowSize}px`,
    height: `${glowSize}px`,
    background: `radial-gradient(circle, ${color.value}20 0%, transparent 70%)`
  }
})

const handleMouseMove = (event) => {
  if (followMouse.value) {
    x.value = (event.clientX / window.innerWidth) * 100
    y.value = (event.clientY / window.innerHeight) * 100
  }
}

const handleSpotlightEnabled = (event) => {
  const config = event.detail
  enabled.value = config.enabled
  size.value = config.size
  opacity.value = config.opacity
  color.value = config.color
  followMouse.value = config.followMouse
  x.value = config.x
  y.value = config.y
  borderColor.value = config.borderColor
  borderWidth.value = config.borderWidth
}

const handleSpotlightUpdated = (event) => {
  const config = event.detail
  size.value = config.size
  opacity.value = config.opacity
  color.value = config.color
  followMouse.value = config.followMouse
  x.value = config.x
  y.value = config.y
  borderColor.value = config.borderColor
  borderWidth.value = config.borderWidth
}

const handleSpotlightDisabled = () => {
  enabled.value = false
}

onMounted(() => {
  document.addEventListener('spotlight-enabled', handleSpotlightEnabled)
  document.addEventListener('spotlight-updated', handleSpotlightUpdated)
  document.addEventListener('spotlight-disabled', handleSpotlightDisabled)
})

onUnmounted(() => {
  document.removeEventListener('spotlight-enabled', handleSpotlightEnabled)
  document.removeEventListener('spotlight-updated', handleSpotlightUpdated)
  document.removeEventListener('spotlight-disabled', handleSpotlightDisabled)
})
</script>

<style scoped>
.spotlight-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  pointer-events: none;
  z-index: 99999;
}

.spotlight-mask {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
}

.spotlight-circle {
  position: absolute;
  border-radius: 50%;
  border-style: solid;
  pointer-events: none;
}

.spotlight-glow {
  position: absolute;
  border-radius: 50%;
  pointer-events: none;
}
</style>
