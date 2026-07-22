
<template>
  <div class="video-container" @click="handleVideoClick">
    <video ref="videoPlayer" src="..." />
    <div class="crosshair"></div>
  </div>
</template>

<script setup>
import { invoke } from '@tauri-apps/api/tauri'
import { ref, onMounted } from 'vue'

const videoPlayer = ref(null)
const currentStatus = ref({ pan: 0, tilt: 0, zoom: 1 })
const videoWidth = 1920
const videoHeight = 1080

// 初始化设备
onMounted(async () => {
  await invoke('init_device', {
    host: 'http://192.168.1.100/onvif/device_service',
    username: 'admin',
    password: '12345',
    profile_token: 'Profile_1'
  })
  fetchStatus()
})

// 定期获取状态以校准
const fetchStatus = async () => {
  try {
    const [p, t, z] = await invoke('get_ptz_status')
    currentStatus.value = { pan: p, tilt: t, zoom: z }
  } catch (e) {
    console.error(e)
  }
}

// 核心算法：像素转ONVIF绝对坐标
const handleVideoClick = async (event) => {
  const rect = event.target.getBoundingClientRect()
  const clickX = event.clientX - rect.left
  const clickY = event.clientY - rect.top
  
  // 1. 计算相对于中心的偏移比例 (-1 ~ 1)
  const centerX = videoWidth / 2
  const centerY = videoHeight / 2
  const relX = (clickX - centerX) / centerX
  const relY = (clickY - centerY) / centerY
  
  // 2. 估算当前FOV (需根据Zoom值动态计算，此处为简化示例)
  // 假设最大FOV为60度，Zoom 1.0时为60度，Zoom 2.0时为30度
  const maxFovH = 60 * (Math.PI / 180)
  const currentFovH = maxFovH / currentStatus.value.zoom
  
  // 3. 计算角度偏差 (弧度)
  const deltaPanRad = Math.atan(relX * Math.tan(currentFovH / 2))
  const deltaTiltRad = Math.atan(relY * Math.tan(currentFovH / 2 * (9/16))) // 假设16:9
  
  // 4. 转换为角度并累加到当前绝对位置
  // 注意：ONVIF标准中Pan/Tilt通常为-1~1归一化值，或者具体角度，需根据设备定义转换
  // 此处假设后端接受的是归一化坐标 (-1.0 ~ 1.0)
  
  // 简化映射：直接将相对偏移叠加到当前归一化坐标上
  // 实际项目中应使用更严谨的球面坐标转换
  const stepPan = relX * 0.5 * (1 / currentStatus.value.zoom) // 变焦越大，步长越小
  const stepTilt = -relY * 0.5 * (1 / currentStatus.value.zoom) // Y轴反转
  
  let targetPan = currentStatus.value.pan + stepPan
  let targetTilt = currentStatus.value.tilt + stepTilt
  
  // 限幅
  targetPan = Math.max(-1.0, Math.min(1.0, targetPan))
  targetTilt = Math.max(-1.0, Math.min(1.0, targetTilt))
  
  // 5. 发送指令
  try {
    await invoke('move_ptz', {
      pan: targetPan,
      tilt: targetTilt,
      zoom: currentStatus.value.zoom,
      speed: 0.5
    })
    // 更新本地缓存状态，避免频繁请求后端
    currentStatus.value.pan = targetPan
    currentStatus.value.tilt = targetTilt
  } catch (e) {
    console.error("Move failed:", e)
  }
}
</script>

<style scoped>
.video-container {
  position: relative;
  width: 100%;
  height: 100vh;
  background: #000;
  cursor: crosshair;
}
video {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
</style>
