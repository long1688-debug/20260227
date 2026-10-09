<template>
  <div
    v-if="visible"
    class="mobile-cast-overlay"
  >
    <!-- H.264 WebCodecs 视频播放器 -->
    <canvas
      v-if="useH264"
      ref="canvasEl"
      class="cast-video"
      :class="activeKind"
    ></canvas>

    <!-- 兼容旧版 JPEG 逐帧显示 -->
    <img
      v-else
      ref="imgEl"
      decoding="async"
      class="cast-image"
      :class="activeKind"
      alt=""
    >
    <div
      v-if="!hasImage"
      class="cast-waiting"
    >
      {{ title }}已开启，等待安卓回传画面…
    </div>

    <div class="cast-badge">
      <span class="cast-badge__dot" />
      <span class="cast-badge__title">{{ title }}</span>
      <span class="cast-badge__device">{{ deviceName }}</span>
      <span class="cast-badge__tip">
        在安卓端再次点击「{{ toggleLabel }}」即可退出全屏
      </span>
    </div>
  </div>
</template>

<script setup>
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getMcUplinkStatus, getMobileControlStatus, subscribeMobileFrames } from '@/services/mobileControlService'
import { pushMobileAudio, stopMobileAudio } from '@/services/mobileCastAudio'
import { H264WebCodecsPlayer } from '@/utils/h264WebCodecsPlayer'

/** 教师端全屏展示安卓回传画面（安卓端「摄像直播 / 桌面投屏」开关驱动） */
const activeKind = ref(null) // 'camera' | 'screen' | null
const activeDeviceId = ref(null)
const deviceName = ref('')
const hasImage = ref(false)
const imgEl = ref(null)
const canvasEl = ref(null)
/** 上一帧的签名（长度+首尾哈希）：画面没变就跳过，省掉一次完整 JPEG 解码 + 重绘 */
let lastSig = null
/** 上一帧的 Blob URL（换帧时 revoke，防泄漏） */
let lastUrl = ''

let enabled = false
let pollTimer = null
let unsubscribe = null
let polling = false

// H.264 WebCodecs 播放器实例（旧 H264MsePlayer 的 fMP4 封装是坏的，无法出画面）
let h264Player = null
const useH264 = ref(true)  // WebCodecs 可用时走 H.264 解码，否则回退 JPEG 逐帧

const visible = computed(() => activeKind.value !== null)
const title = computed(() => (activeKind.value === 'screen' ? '桌面投屏' : '摄像直播'))
const toggleLabel = computed(() => (activeKind.value === 'screen' ? '桌面投屏' : '摄像直播'))

function windowLabel() {
  try {
    return getCurrentWindow().label
  } catch {
    return 'main'
  }
}

/** 全屏只作用于教师端主窗口（悬浮工具栏/批注窗口不受影响）。
 *  必须同时取消最小化并置前：只 setFullscreen 的话窗口可能仍留在
 *  VS Code 等其它应用后面，表现为「手机已投屏但电脑上什么都没出现」 */
/** 切回普通模式：退出全屏偶尔会被窗口管理器吞掉，这里复查并重试一次 */
async function applyFullscreen(on) {
  try {
    const win = getCurrentWindow()
    if (win.label !== 'main') {return}
    const isFull = await win.isFullscreen()
    if (isFull !== on) {await win.setFullscreen(on)}
    if (on) {
      try {await win.unminimize()} catch { /* 已还原则忽略 */ }
      try {await win.setFocus()} catch { /* 浏览器调试环境忽略 */ }
    } else {
      setTimeout(() => {
        void (async () => {
          try {
            const w = getCurrentWindow()
            if (await w.isFullscreen()) {
              await w.setFullscreen(false)
              console.warn('[MobileCastOverlay] 退出全屏被吞掉，已重试一次')
            }
          } catch (e) {
            console.warn('[MobileCastOverlay] 退出全屏失败:', e)
          }
        })()
      }, 350)
    }
  } catch (e) {
    console.warn('[MobileCastOverlay] applyFullscreen 失败:', e)
  }
}

function activate(kind, deviceId, name) {
  const changed = activeKind.value !== kind || activeDeviceId.value !== deviceId
  if (changed) {
    hasImage.value = false
    lastSig = null
    if (lastUrl) {URL.revokeObjectURL(lastUrl)}
    lastUrl = ''
    stopMobileAudio()
    activeKind.value = kind
    activeDeviceId.value = deviceId
    deviceName.value = name || 'Android'
    // 给编码器留出启动时间，别在第一帧到达前就判定「没画面」
    lastFrameAt = Date.now()
    void applyFullscreen(true)
  }
}

function deactivate() {
  if (activeKind.value === null) {return}
  activeKind.value = null
  activeDeviceId.value = null
  deviceName.value = ''
  hasImage.value = false
  lastSig = null
  if (lastUrl) {URL.revokeObjectURL(lastUrl)}
  lastUrl = ''
  stopMobileAudio()
  void applyFullscreen(false)
}

/**
 * 判定「回传已停」的最长等待：编码器在运行时每帧都会来（H.264 固定 12fps、
 * JPEG 路径至少每 700ms 一帧），连续这么久一帧都没有就说明手机确实停了。
 * 状态消息（media screen:false）在断线/竞态时会丢，只靠它退出全屏会留下
 * 「手机停了、教师端还停在投屏画面」的僵死状态。
 */
const STREAM_SILENCE_MS = 4000
/**
 * 因「状态说在投屏但一帧都没有」而退出后的冷却期。
 * 不加这个会闪进闪出：退出后状态仍是投屏中，下一次轮询立刻又进全屏，
 * 4 秒后再退出，教师端反复全屏切换。冷却期内只有画面真的恢复（帧重新到达）才允许再进。
 */
const SILENCE_COOLDOWN_MS = 15000
/** 最近一次真正显示出来的帧的时间戳（JPEG 与 H.264 两条链路都会更新） */
let lastFrameAt = 0
/** 静默退出的冷却截止时间戳 */
let silenceBlockedUntil = 0
/**
 * 本次会话是否进过「原生显示」模式（Rust 侧接管渲染）。
 *
 * 进过之后，下面那套基于 lastFrameAt 的自愈逻辑就永久失效——
 * 原生显示时帧不再经过 WebView，lastFrameAt 恒不更新，那套逻辑恒判「已停」。
 */
let nativeDisplaySeen = false

async function poll() {
  if (!enabled || polling) {return}
  polling = true
  try {
    // 三态互斥的前端一半：原生窗口已开就退位。
    // 判定权在 Rust（收到手机第一帧开、断流 3s 关），这里只跟随，
    // 不自己推断——否则两边各判一次会在切换瞬间叠两层画面。
    const uplink = await getMcUplinkStatus()
    if (uplink?.display_on) {
      if (activeKind.value !== null) {
        console.log(`[MobileCastOverlay] 原生显示已开启（${uplink.capability}），WebView 退位`)
      }
      deactivate()
      nativeDisplaySeen = true
      return
    }

    // **原生显示模式下必须停掉下面那套「没画面就退出」的自愈逻辑。**
    // 那套逻辑靠 lastFrameAt 判断，而 lastFrameAt 只由 WebCodecs 播放器更新。
    // 手机现在走新 TCP 协议，WebView 一个帧都收不到（收到事件=0），
    // 于是它永远认为「流已死」——真机联调实测与后端 3s 看门狗互相打，
    // 表现为窗口开→关→开 反复闪烁。
    if (nativeDisplaySeen) {
      // 后端已经把原生窗口收了（display_on=false）。这时如果状态还说在投屏，
      // 说明手机确实停了、只是状态消息还没同步，属正常回落。
      //
      // 这里以前是裸 `return`，等于原生窗口收起后前端**永远不退出**——
      // 投屏结束了教师端还停在手机画面上。deactivate 是幂等的，没开就空转。
      //
      // 但绝不能因为「WebView 没画面」而退出——那个判断在这里恒为真，
      // 会和后端 3s 看门狗互相打（窗口开→关→开 反复闪烁）。
      deactivate()
      return
    }

    const status = await getMobileControlStatus()
    const controllers = (status && status.controllers) || []
    if (!status?.running || controllers.length === 0) {
      deactivate()
      return
    }
    // 桌面投屏优先（覆盖更大），其次摄像直播
    const withScreen = controllers.find((c) => c.screen)
    const target = withScreen || controllers.find((c) => c.camera)
    if (!target) {
      deactivate()
      return
    }
    // 自愈：状态说在投屏，但已经好几秒一帧都没有 → 实际已停，直接退出。
    // 画面真的停了时，手机那条 screen:false 可能因为断线/竞态而丢失，
    // 只依赖它会让教师端永远僵在投屏画面上。
    if (
      activeKind.value !== null &&
      lastFrameAt > 0 &&
      Date.now() - lastFrameAt > STREAM_SILENCE_MS
    ) {
      console.warn(
        `[MobileCastOverlay] 已 ${Math.round((Date.now() - lastFrameAt) / 1000)}s 没有收到任何画面，` +
        '判定回传已停止，退出全屏'
      )
      deactivate()
      silenceBlockedUntil = Date.now() + SILENCE_COOLDOWN_MS
      return
    }

    // 静默退出后的冷却：状态仍报「投屏中」也不许再进全屏，否则会闪进闪出。
    // 帧重新到达（H.264 播放器在叠加层隐藏时仍在解码，时间戳照样更新）就立即解禁。
    if (activeKind.value === null && Date.now() < silenceBlockedUntil) {
      if (Date.now() - lastFrameAt > STREAM_SILENCE_MS) { return }
      silenceBlockedUntil = 0
    }

    activate(withScreen ? 'screen' : 'camera', target.id, target.name)
  } catch {
    deactivate()
  } finally {
    polling = false
  }
}

function onFrame(frame) {
  if (frame.kind === 'audio') {
    if (activeKind.value === 'screen' && frame.deviceId === activeDeviceId.value) {
      pushMobileAudio(frame.data, frame.sampleRate || 48000)
    }
    return
  }

  // H.264 帧走本地 WS 二进制帧通道（frameChannel），由 H264WebCodecsPlayer
  // 自己订阅；这里只处理旧链路 JPEG 逐帧（kind 与 activeKind 一致：camera / screen）
  if (frame.kind !== activeKind.value || frame.deviceId !== activeDeviceId.value) {return}
  const el = imgEl.value
  if (!el) {return}
  // Rust 静止补发时内容相同的缓存帧：比对长度 + 首尾各 8 字节，
  // 命中就跳过 Blob 创建 + <img> 解码重绘
  const d = frame.data
  if (
    lastSig &&
    lastSig.len === d.length &&
    lastSig.head === sig8(d, 0) &&
    lastSig.tail === sig8(d, d.length - 8)
  ) {return}
  lastSig = { len: d.length, head: sig8(d, 0), tail: sig8(d, d.length - 8) }
  // Blob URL 代替 base64 dataURL：省掉大字符串编码 + 解码
  const url = URL.createObjectURL(new Blob([d], { type: 'image/jpeg' }))
  if (lastUrl) {URL.revokeObjectURL(lastUrl)}
  lastUrl = url
  el.src = url
  hasImage.value = true
  lastFrameAt = Date.now()
}

function sig8(d, off) {
  let h = 0
  for (let i = 0; i < 8 && off + i < d.length; i++) {
    h = (h * 31 + d[off + i]) | 0
  }
  return h
}

onMounted(() => {
  enabled = windowLabel() === 'main'
  if (!enabled) {return}

  unsubscribe = subscribeMobileFrames(onFrame)
  void poll()
  pollTimer = setInterval(() => {
    void poll()
  }, 1000)
})

// 叠加层根节点是 v-if（投屏开始前不渲染），组件 onMounted 时 canvas 必然不存在。
// 播放器初始化必须跟随 canvas 的出现/消失，而不是在 onMounted 里做——
// 否则会静默回退 JPEG 模式，而新版安卓只回传 H.264，表现为永远黑屏。
watch(canvasEl, (el) => {
  if (el) {
    if (h264Player) {
      // 画布重建（投屏再次开启）：换绑画布，解码器状态保持连续
      h264Player.setCanvas(el)
      return
    }
    const webcodecsOk = H264WebCodecsPlayer.isSupported()
    console.log('[MobileCastOverlay] H.264 播放器检查: WebCodecs=' + (webcodecsOk ? '可用' : '不可用') + ', useH264=' + useH264.value)
    if (webcodecsOk) {
      try {
        h264Player = new H264WebCodecsPlayer(el, { maxQueueDepth: 8 })
        h264Player.init()
        h264Player.setFrameDecodedCallback(() => {
          hasImage.value = true
          lastFrameAt = Date.now()
        })
        void h264Player.subscribeTauriEvents().then(() => {
          console.log('[MobileCastOverlay] H.264 WebCodecs 播放器已初始化')
        })
      } catch (err) {
        console.warn('[MobileCastOverlay] H.264 WebCodecs 初始化失败，回退到 JPEG 模式:', err)
        h264Player = null
        useH264.value = false
      }
    } else {
      // 新版安卓只回传 H.264，JPEG 模式收不到画面——明确提示而不是静默降级
      console.warn('[MobileCastOverlay] H.264 播放器不可用，回退 JPEG 模式（该模式下新版安卓无画面）')
      useH264.value = false
    }
  } else {
    // 画布卸载（投屏关闭）：保留播放器与解码器状态。
    // 手机停止推流后不会再有帧进来，空转成本为零；而销毁重建需要
    // 等新的 SPS+IDR 才能出画面（编码器若不周期发 IDR 会永久黑屏），
    // 再次投屏时换绑画布即可无缝续播。
  }
})

onUnmounted(() => {
  if (pollTimer) {clearInterval(pollTimer)}
  pollTimer = null
  if (unsubscribe) {unsubscribe()}
  unsubscribe = null

  // 销毁 H.264 播放器
  if (h264Player) {
    h264Player.destroy()
    h264Player = null
  }

  deactivate()
})
</script>

<style scoped>
.mobile-cast-overlay {
  position: fixed;
  inset: 0;
  z-index: 99999;
  background: #000;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.cast-video {
  width: 100%;
  height: 100%;
}

.cast-video.screen {
  object-fit: contain;
}

.cast-video.camera {
  object-fit: cover;
}

.cast-image {
  width: 100%;
  height: 100%;
}

.cast-image.screen {
  object-fit: contain;
}

.cast-image.camera {
  object-fit: cover;
}

.cast-waiting {
  color: #8ab4f8;
  font-size: 20px;
}

.cast-badge {
  position: absolute;
  top: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 14px;
  border-radius: 999px;
  background: rgba(13, 27, 42, 0.78);
  color: #e6edf5;
  font-size: 14px;
  pointer-events: none;
}

.cast-badge__dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ff4d4f;
}

.cast-badge__title {
  font-weight: 600;
  color: #67c23a;
}

.cast-badge__device {
  color: #cfd8e3;
}

.cast-badge__tip {
  color: #9fb2c8;
  font-size: 13px;
}
</style>
