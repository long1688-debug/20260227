import { ref, shallowRef } from 'vue'
import { ElMessage } from 'element-plus'
import { LowLatencyPlayer, isLowLatencyAvailable } from '@/utils/low-latency-player'

const isTauriEnv = typeof window !== 'undefined' && window.__TAURI__ !== undefined

let invoke = undefined

async function initTauriInvoke() {
  if (invoke || !isTauriEnv) {return}

  try {
    const core = await import('@tauri-apps/api/core')
    invoke = core.invoke
    console.log('[useRtspPlayer] Tauri API 初始化成功')
  } catch (e) {
    console.warn('[useRtspPlayer] Tauri API 不可用:', e.message)
  }
}

initTauriInvoke()

async function ensureInvoke() {
  if (!invoke) {
    await initTauriInvoke()
  }
  return invoke
}

let lowLatencyCachedAvailable = null

async function checkLowLatencyAvailable() {
  if (lowLatencyCachedAvailable !== null) {
    return lowLatencyCachedAvailable
  }

  if (!isTauriEnv) {
    lowLatencyCachedAvailable = false
    return false
  }

  try {
    lowLatencyCachedAvailable = await isLowLatencyAvailable()
    return lowLatencyCachedAvailable
  } catch (e) {
    console.warn('[useRtspPlayer] 检查 LowLatencyPlayer 可用性失败:', e)
    lowLatencyCachedAvailable = false
    return false
  }
}

export function useRtspPlayer() {
  const players = shallowRef({})
  const initializingSources = new Set()
  const lastInitialized = {}
  const MIN_INIT_INTERVAL = 500
  const lastErrorShown = {}
  const MIN_ERROR_INTERVAL = 5000
  const globalEventListeners = []
  const overlayContainers = new Map()

  const cleanUrl = (url) => {
    if (!url) {return url}
    return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '')
  }

  const addGlobalEventListener = (eventName, handler, options = {}) => {
    window.addEventListener(eventName, handler, options)
    globalEventListeners.push({ eventName, handler, options })
  }

  const removeGlobalEventListener = (eventName, handler, options = {}) => {
    window.removeEventListener(eventName, handler, options)
    const index = globalEventListeners.findIndex(
      item => item.eventName === eventName && item.handler === handler
    )
    if (index !== -1) {
      globalEventListeners.splice(index, 1)
    }
  }

  const cleanupGlobalEventListeners = () => {
    globalEventListeners.forEach(({ eventName, handler, options }) => {
      try {
        window.removeEventListener(eventName, handler, options)
      } catch (e) {
        console.warn('[useRtspPlayer] 移除事件监听器失败:', e)
      }
    })
    globalEventListeners.length = 0
  }

  const showLoadingOverlay = (sourceId) => {
    const previewCard = document.querySelector(`[data-source-id="${sourceId}"]`)
    if (previewCard) {
      hideOverlay(sourceId)
      const overlay = document.createElement('div')
      overlay.className = 'source-loading-overlay'
      overlay.style.cssText = 'position: absolute; top: 0; left: 0; right: 0; bottom: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; background: rgba(255,255,255,0.9); z-index: 10; pointer-events: none;'
      overlay.innerHTML = `
        <el-icon class="is-loading" style="font-size: 32px; color: #409EFF;">
          <svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg">
            <path fill="currentColor" d="M512 64a448 448 0 1 1-447.936 460.8A32 32 0 0 1 96 512a32 32 0 0 0 32 32 384 384 0 1 0 384-384 32 32 0 0 0-32-32 32 32 0 0 1-32-32A448 448 0 0 1 512 64z"></path>
          </svg>
        </el-icon>
        <div style="font-size: 12px; color: #909399; margin-top: 8px;">正在连接...</div>
      `
      previewCard.style.position = 'relative'
      previewCard.appendChild(overlay)
      overlayContainers.set(sourceId, overlay)
    }
  }

  const showFailedOverlay = (sourceId, message = '连接失败') => {
    const previewCard = document.querySelector(`[data-source-id="${sourceId}"]`)
    if (previewCard) {
      hideOverlay(sourceId)
      const overlay = document.createElement('div')
      overlay.className = 'source-failed-overlay'
      overlay.style.cssText = 'position: absolute; top: 0; left: 0; right: 0; bottom: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; background: rgba(255,255,255,0.9); z-index: 10; pointer-events: none; padding: 10px; text-align: center;'
      overlay.innerHTML = `
        <el-icon style="font-size: 32px; color: #F56C6C;"><svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg"><path fill="currentColor" d="M512 64a448 448 0 1 1-447.936 460.8A32 32 0 0 1 96 512a32 32 0 0 0 32 32 384 384 0 1 0 384-384 32 32 0 0 0-32-32 32 32 0 0 1-32-32A448 448 0 0 1 512 64z"></path></svg></el-icon>
        <div style="font-size: 12px; color: #F56C6C; font-weight: 500; margin-top: 8px;">${message}</div>
        <div style="font-size: 10px; color: #909399; margin-top: 4px;">请编辑信号源重新配置</div>
      `
      previewCard.style.position = 'relative'
      previewCard.appendChild(overlay)
      overlayContainers.set(sourceId, overlay)
    }
  }

  const showConfigRequiredOverlay = (sourceId, message = '需要手动配置') => {
    const previewCard = document.querySelector(`[data-source-id="${sourceId}"]`)
    if (previewCard) {
      hideOverlay(sourceId)
      const overlay = document.createElement('div')
      overlay.className = 'source-config-overlay'
      overlay.style.cssText = 'position: absolute; top: 0; left: 0; right: 0; bottom: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; background: rgba(255,255,255,0.9); z-index: 10; pointer-events: none; padding: 10px; text-align: center;'
      overlay.innerHTML = `
        <el-icon style="font-size: 32px; color: #E6A23C; margin-bottom: 8px;"><svg viewBox="0 0 1024 1024" xmlns="http://www.w3.org/2000/svg"><path fill="currentColor" d="M512 64a448 448 0 1 1-447.936 460.8A32 32 0 0 1 96 512a32 32 0 0 0 32 32 384 384 0 1 0 384-384 32 32 0 0 0-32-32 32 32 0 0 1-32-32A448 448 0 0 1 512 64z"></path></svg></el-icon>
        <div style="font-size: 12px; color: #E6A23C; font-weight: 500;">${message}</div>
        <div style="font-size: 10px; color: #909399; margin-top: 4px;">请编辑信号源输入RTSP地址</div>
      `
      previewCard.style.position = 'relative'
      previewCard.appendChild(overlay)
      overlayContainers.set(sourceId, overlay)
    }
  }

  const hideOverlay = (sourceId) => {
    const overlay = overlayContainers.get(sourceId)
    if (overlay && overlay.parentNode) {
      overlay.parentNode.removeChild(overlay)
    }
    overlayContainers.delete(sourceId)
  }

  const destroyPlayer = async (videoEl) => {
    if (!videoEl) {return}

    if (!videoEl._lowLatencyPlayer) {return}

    videoEl._isDestroying = true
    videoEl._playInterrupted = true

    try {
      await videoEl._lowLatencyPlayer.destroy()
      console.log('[useRtspPlayer] LowLatencyPlayer 播放器已销毁')
    } catch (e) {
      console.warn('[useRtspPlayer] LowLatencyPlayer销毁失败:', e)
    } finally {
      videoEl._lowLatencyPlayer = null
    }

    if (videoEl._llp_canvas) {
      try {
        const canvas = videoEl._llp_canvas
        if (canvas.parentNode) {
          canvas.parentNode.removeChild(canvas)
        }
        console.log('[useRtspPlayer] LowLatencyPlayer Canvas 已销毁')
      } catch (e) {
        console.warn('[useRtspPlayer] LowLatencyPlayer Canvas销毁失败:', e)
      }
      videoEl._llp_canvas = null
    }

    try {
      videoEl.src = ''
      videoEl.load()
      videoEl.style.display = 'block'
      console.log('[useRtspPlayer] ✅ video element 状态已重置')
    } catch (e) {
      console.warn('[useRtspPlayer] 重置video element状态失败:', e)
    }

    videoEl._isDestroying = false
    videoEl._playInterrupted = false

    await new Promise(resolve => setTimeout(resolve, 50))
  }

  const destroyPlayerBySourceId = async (sourceId) => {
    const player = players.value[sourceId]
    if (player && player.videoEl) {
      await destroyPlayer(player.videoEl)
    }
    delete players.value[sourceId]
  }

  const destroyAllPlayers = async () => {
    for (const player of Object.values(players.value)) {
      if (player.videoEl) {
        await destroyPlayer(player.videoEl)
      }
    }
    players.value = {}
    cleanupGlobalEventListeners()
  }

  const cleanupOverlay = (sourceId) => {
    hideOverlay(sourceId)
  }

  const discoverOnvifDevice = async (ip, username, password) => {
    console.log(`[useRtspPlayer] 🔍 开始发现ONVIF设备 - IP: ${ip}`)

    const invokeFn = await ensureInvoke()
    if (!invokeFn) {
      console.warn('[useRtspPlayer] Tauri API 不可用，无法发现ONVIF设备')
      return { deviceInfo: null, profiles: [] }
    }

    const onvifPorts = [2000, 80, 8080, 8899, 7001, 7002, 10000]
    let deviceInfo = null
    let profiles = []

    for (const port of onvifPorts) {
      try {
        console.log(`[useRtspPlayer] 尝试连接 ONVIF 端口 ${port}...`)
        const info = await invokeFn('get_onvif_device_info', {
          ip,
          port,
          username: username || '',
          password: password || ''
        })

        if (info) {
          deviceInfo = info
          console.log(`[useRtspPlayer] ✅ 获取设备信息成功:`, JSON.stringify(info, null, 2))

          try {
            const profileList = await invokeFn('get_onvif_profiles', {
              ip,
              port,
              username: username || '',
              password: password || ''
            })
            if (profileList && profileList.length > 0) {
              profiles = profileList
              console.log(`[useRtspPlayer] ✅ 获取流配置文件成功，共 ${profiles.length} 个`)
              profiles.forEach((p, i) => {
                console.log(`  Profile ${i + 1}: ${p.name} - ${p.uri || '无URI'}`)
              })
            }
          } catch (e) {
            console.warn('[useRtspPlayer] 获取流配置文件失败:', e.message)
          }

          break
        }
      } catch (e) {
        console.warn(`[useRtspPlayer] ONVIF端口 ${port} 连接失败:`, e.message)
      }
    }

    return { deviceInfo, profiles }
  }

  const scanOnvifDevices = async (subnet = '192.168.1') => {
    console.log(`[useRtspPlayer] 🖥️ 扫描网络 ${subnet}.1-254 中的 ONVIF 设备...`)

    const foundDevices = []
    for (let i = 1; i <= 254; i += 8) {
      const batch = []
      for (let j = i; j < Math.min(i + 8, 255); j++) {
        const ip = `${subnet}.${j}`
        batch.push(checkOnvifDevice(ip))
      }
      const results = await Promise.all(batch)
      foundDevices.push(...results.filter(d => d))
      await new Promise(resolve => setTimeout(resolve, 100))
    }

    console.log(`[useRtspPlayer] ✅ 扫描完成，发现 ${foundDevices.length} 个ONVIF设备`)
    return foundDevices
  }

  const checkOnvifDevice = async (ip) => {
    const invokeFn = await ensureInvoke()
    if (!invokeFn) {
      return null
    }

    const ports = [2000, 80, 8080, 8899]
    for (const port of ports) {
      try {
        const info = await invokeFn('get_onvif_device_info', {
          ip,
          port,
          username: '',
          password: ''
        })
        if (info && info.manufacturer) {
          return {
            ip,
            port,
            ...info
          }
        }
      } catch (e) {
        // 忽略错误，继续尝试下一个端口
      }
    }
    return null
  }

  const testRtspUrl = async (rtspUrl, timeout = 5000) => {
    console.log(`[useRtspPlayer] 🧪 测试 RTSP URL: ${rtspUrl}`)

    const invokeFn = await ensureInvoke()
    if (!invokeFn) {
      console.warn('[useRtspPlayer] Tauri API 不可用，无法测试RTSP连接')
      return { success: false, error: 'Tauri API 不可用' }
    }

    try {
      const result = await invokeFn('test_rtsp_connection', {
        rtspUrl,
        timeoutMs: timeout
      })
      if (result.success) {
        console.log(`[useRtspPlayer] ✅ RTSP URL 测试通过`)
        return { success: true, latency: result.latency }
      } 
        console.log(`[useRtspPlayer] ❌ RTSP URL 测试失败: ${result.error}`)
        return { success: false, error: result.error }
      
    } catch (error) {
      console.log(`[useRtspPlayer] ❌ RTSP URL 测试异常:`, error.message)
      return { success: false, error: error.message }
    }
  }

  const autoDiscoverRtspUrl = async (ip, username, password, options = {}) => {
    console.log(`[useRtspPlayer] 🤖 自动发现 RTSP 流地址 - IP: ${ip}`)

    const invokeFn = await ensureInvoke()
    if (!invokeFn) {
      console.warn('[useRtspPlayer] Tauri API 不可用，无法自动发现RTSP地址')
      return null
    }

    const { timeout = 3000, maxTests = 20 } = options
    const candidateUrls = []

    console.log('[useRtspPlayer] 步骤1: 尝试 ONVIF GetStreamUri...')
    const onvifPorts = [2000, 80, 8080, 8899]
    for (const port of onvifPorts) {
      try {
        const result = await invokeFn('get_onvif_stream_uri', {
          ip,
          port,
          username: username || '',
          password: password || ''
        })
        if (result?.uri) {
          console.log(`[useRtspPlayer] ✅ ONVIF 发现成功: ${result.uri}`)
          candidateUrls.push(result.uri)
        }
      } catch (e) {
        console.warn(`[useRtspPlayer] ONVIF端口 ${port} 失败:`, e.message)
      }
    }

    console.log(`[useRtspPlayer] 步骤3: 测试候选 URL (共 ${candidateUrls.length} 个)...`)

    const testPromises = candidateUrls.slice(0, maxTests).map(url =>
      testRtspUrl(url, timeout).then(result => ({ url, ...result }))
    )

    const results = await Promise.all(testPromises)
    const successful = results.filter(r => r.success)

    if (successful.length > 0) {
      const priorityPaths = ['/live/av0', '/live/av1']
      successful.sort((a, b) => {
        const aPriority = priorityPaths.findIndex(p => a.url.includes(p))
        const bPriority = priorityPaths.findIndex(p => b.url.includes(p))

        if (aPriority >= 0 && bPriority < 0) {return -1}
        if (bPriority >= 0 && aPriority < 0) {return 1}

        if (aPriority >= 0 && bPriority >= 0) {return aPriority - bPriority}

        return (a.latency || Infinity) - (b.latency || Infinity)
      })

      const bestUrl = successful[0]
      console.log(`[useRtspPlayer] ✅ 发现可用流地址: ${bestUrl.url} (延迟: ${bestUrl.latency}ms)`)
      return bestUrl.url
    }

    console.log('[useRtspPlayer] ❌ 未能自动发现可用的 RTSP 流地址')
    return null
  }

  const resolveOnvifRtspUrl = async (rtspUrl, source, isUserConfiguredPort = false, userUrlPort = null) => {
    console.log(`[useRtspPlayer] 🔍 resolveOnvifRtspUrl 开始解析: ${rtspUrl}, 用户配置端口: ${isUserConfiguredPort}, URL端口: ${userUrlPort}`)

    const invokeFn = await ensureInvoke()
    if (!invokeFn) {
      console.warn('[useRtspPlayer] Tauri API 不可用，无法解析ONVIF地址')
      return null
    }

    const addrMatch = rtspUrl.match(/^https?:\/\/([^:/]+)(?::(\d+))?/)
    if (!addrMatch) {
      console.warn(`[useRtspPlayer] ⚠️ 无法从URL提取IP地址: ${rtspUrl}`)
      return rtspUrl
    }

    const ip = addrMatch[1]
    const originalPort = parseInt(addrMatch[2] || '80', 10)
    const creds = source.credentials || source

    console.log(`[useRtspPlayer] 📍 提取到IP: ${ip}, 端口: ${originalPort}`)

    let onvifPorts
    const effectiveUserPort = userUrlPort || source.onvifPort
    if (isUserConfiguredPort && effectiveUserPort && effectiveUserPort !== 80) {
      onvifPorts = [effectiveUserPort]
      console.log(`[useRtspPlayer] 📡 用户使用自定义ONVIF端口: ${effectiveUserPort}（来自${userUrlPort ? 'URL' : '配置'}），仅尝试该端口`)
    } else if (isUserConfiguredPort) {
      onvifPorts = [originalPort]
      console.log(`[useRtspPlayer] 📡 用户使用ONVIF端口: ${originalPort}，仅尝试该端口`)
    } else {
      onvifPorts = [originalPort, 2000, 80, 8080, 8899, 7001, 7002]
      console.log(`[useRtspPlayer] 📡 自动搜索模式，尝试常见端口列表: ${onvifPorts.join(', ')}`)
    }
    const uniquePorts = [...new Set(onvifPorts)]

    console.log(`[useRtspPlayer] 📡 ONVIF解析开始 - IP: ${ip}, 端口列表: ${uniquePorts.join(', ')}, 用户名: ${creds.username || '(空)'}`)

    for (const port of uniquePorts) {
      try {
        console.log(`[useRtspPlayer] 策略1: 尝试ONVIF GetStreamUri (端口: ${port})...`)

        const uriResult = await invokeFn('get_onvif_stream_uri', {
          ip,
          port,
          username: creds.username || '',
          password: creds.password || '',
        })

        console.log(`[useRtspPlayer] ONVIF端口 ${port} 返回结果:`, uriResult)

        if (uriResult?.uri) {
          console.log('[useRtspPlayer] ✅ ONVIF→RTSP解析成功:', uriResult.uri)
          return uriResult.uri
        } 
          console.log(`[useRtspPlayer] ⚠️ ONVIF端口 ${port} 返回空结果或无uri字段`)
        
      } catch (e) {
        console.warn(`[useRtspPlayer] ONVIF端口 ${port} GetStreamUri失败:`, e.message || e)
        console.warn(`[useRtspPlayer] 错误详情:`, e)
      }
    }

    console.error('[useRtspPlayer] ❌ ONVIF GetStreamUri 所有端口均失败，不再进行猜测')
    return null
  }

  const initNetworkCameraStream = async (source, videoEl, callbacks = {}) => {
    const { onPlaying, onError } = callbacks

    try {
      if (!videoEl || !source) {return}

      const sourceId = source.id
      const streamId = source.streamId || sourceId

      if (initializingSources.has(sourceId)) {
        console.log(`[useRtspPlayer] ⚠️ 网络摄像头 "${source.name}" 正在初始化中，跳过重复调用`)
        return
      }

      const now = Date.now()
      if (lastInitialized[sourceId] && now - lastInitialized[sourceId] < MIN_INIT_INTERVAL) {
        console.log(`[useRtspPlayer] ⚠️ 网络摄像头 "${source.name}" 刚初始化过，跳过`)
        return
      }

      if (videoEl._lowLatencyPlayer && !videoEl._isDestroying) {
        console.log(`[useRtspPlayer] 网络摄像头 "${source.name}" 已初始化，跳过`)
        return
      }

      if (videoEl._isDestroying) {
        console.log(`[useRtspPlayer] 等待旧播放器销毁完成: ${source.name}`)
        await new Promise(resolve => setTimeout(resolve, 300))
      }

      initializingSources.add(sourceId)
      lastInitialized[sourceId] = now

      console.log(`[useRtspPlayer] 正在初始化网络摄像头预览: ${source.name}`)

      if (source.loading) {
        console.log('[useRtspPlayer] ⏳ 信号源正在连接中，显示加载动画...')
        showLoadingOverlay(sourceId)

        const reloadHandler = (event) => {
          if (event.detail.sourceId === source.id) {
            console.log('[useRtspPlayer] 🔄 收到重载事件，重新初始化流...')
            removeGlobalEventListener('reload-preview', reloadHandler)
            setTimeout(() => {
              initNetworkCameraStream(source, videoEl, callbacks)
            }, 500)
          }
        }

        addGlobalEventListener('reload-preview', reloadHandler)
        return
      }

      if (source.connectionStatus === 'failed') {
        console.warn('[useRtspPlayer] ❌ 信号源连接失败，显示错误提示...')
        showFailedOverlay(sourceId, '连接失败')
        return
      }

      let rtspUrl = cleanUrl(source.streamUrl || source.rtspUrl || source.url)

      console.log(`[useRtspPlayer] 📋 URL来源检查:`)
      console.log(`  - source.streamUrl: ${source.streamUrl || '(空)'}`)
      console.log(`  - source.rtspUrl: ${source.rtspUrl || '(空)'}`)
      console.log(`  - source.url: ${source.url || '(空)'}`)
      console.log(`  - source.protocol: ${source.protocol || '(空)'}`)
      console.log(`  - 最终rtspUrl: ${rtspUrl || '(空)'}`)

      const isAlreadyRtsp = rtspUrl && /^rtsp:\/\//i.test(rtspUrl)

      const shouldTryOnvif = !isAlreadyRtsp && (
        source.protocol === 'onvif' ||
        source.onvifUrl ||
        (rtspUrl && (rtspUrl.includes('/stream1') || rtspUrl.includes('/stream2')))
      )

      if (isAlreadyRtsp) {
        console.log('[useRtspPlayer] ✅ URL已是有效RTSP地址，直接使用，跳过ONVIF解析')
      }

      if (shouldTryOnvif) {
        console.log('[useRtspPlayer] 🔍 尝试通过ONVIF获取正确的RTSP地址...')

        let onvifEndpoint = rtspUrl
        const addrMatch = rtspUrl.match(/^https?:\/\/([^:/]+)(?::(\d+))?/)

        if (!/^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
          if (addrMatch) {
            const ip = addrMatch[1]
            const urlPort = addrMatch[2] ? parseInt(addrMatch[2], 10) : null
            const onvifPort = source.onvifPort || urlPort || 2000
            onvifEndpoint = `http://${ip}:${onvifPort}/onvif/device_service`
            console.log(`[useRtspPlayer] 从RTSP URL提取IP构建ONVIF端点: ${onvifEndpoint} (URL端口: ${urlPort}, 配置端口: ${source.onvifPort}, 使用端口: ${onvifPort})`)
          } else if (source.onvifUrl) {
            onvifEndpoint = source.onvifUrl
          }
        }

        const urlPort = addrMatch?.[2] ? parseInt(addrMatch[2], 10) : null
        const isUserConfiguredPort = !!(source.onvifPort && source.onvifPort !== 80) || !!(urlPort && urlPort !== 80)
        const resolvedUrl = await resolveOnvifRtspUrl(onvifEndpoint, source, isUserConfiguredPort, urlPort)
        if (resolvedUrl) {
          console.log(`[useRtspPlayer] ✅ ONVIF解析成功，使用解析后的地址: ${resolvedUrl}`)
          rtspUrl = resolvedUrl
        } else {
          console.warn(`[useRtspPlayer] ⚠️ ONVIF解析失败，回退到原始streamUrl: ${source.streamUrl}`)
          if (source.streamUrl && !/^https?:\/\/[^/]+\/onvif\//i.test(source.streamUrl)) {
            rtspUrl = cleanUrl(source.streamUrl)
          }
        }
      } else if (source.protocol === 'rtsp' || rtspUrl.startsWith('rtsp://')) {
        console.log('[useRtspPlayer] 检测到RTSP协议，直接使用提供的URL')
      } else if (!rtspUrl || rtspUrl.trim() === '') {
        console.warn('[useRtspPlayer] ⚠️ RTSP URL 为空，显示手动配置提示')
        ElMessage.warning({
          message: '此信号源需要手动配置RTSP地址。请编辑信号源并输入正确的RTSP地址（格式：rtsp://IP:554/路径）',
          duration: 10000,
          showClose: true,
          offset: 60
        })
        showConfigRequiredOverlay(sourceId, '需要手动配置')
        return
      }

      if (/^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
        console.error('[useRtspPlayer] ❌ 无法使用 ONVIF 服务端点作为 RTSP 流地址')
        ElMessage.warning({
          message: `ONVIF解析失败，请参考以下故障排除指南后重试或手动输入RTSP地址（格式：rtsp://IP:554/路径）：\n1. 确认摄像头ONVIF功能已启用\n2. 检查用户名和密码是否正确\n3. 确认网络连接正常\n4. 验证ONVIF端口设置是否正确\n5. 确认摄像头型号支持ONVIF协议\n6. 确认摄像头在线且运行正常`,
          duration: 12000,
          showClose: true,
          offset: 60
        })
        showConfigRequiredOverlay(sourceId, '需要手动配置')
        return
      }

      console.log(`[useRtspPlayer] 🎯 准备播放 RTSP 流:`)
      console.log(`  - sourceId: ${sourceId}`)
      console.log(`  - rtspUrl: ${rtspUrl}`)
      console.log(`  - source.name: ${source.name}`)

      await destroyPlayer(videoEl)

      const isLowLatencyAvailable = await checkLowLatencyAvailable()
      if (!isLowLatencyAvailable) {
        console.error('[useRtspPlayer] ❌ LowLatencyPlayer 不可用，无法播放')
        ElMessage.error('低延迟播放器不可用，请确认依赖已正确安装')
        showFailedOverlay(sourceId, '播放器不可用')
        return
      }

      console.log('[useRtspPlayer] 🚀 使用 LowLatencyPlayer 超低延迟播放')

      try {
        const lowLatencyPlayer = new LowLatencyPlayer()

        let targetElement = videoEl._llp_canvas
        if (!targetElement) {
          targetElement = document.createElement('div')
          targetElement.style.width = '100%'
          targetElement.style.height = '100%'
          targetElement.style.objectFit = 'contain'
          targetElement.style.backgroundColor = '#000'
          targetElement.style.position = 'absolute'
          targetElement.style.top = '0'
          targetElement.style.left = '0'
          targetElement.style.zIndex = '10'
          targetElement.style.pointerEvents = 'none'

          const parentEl = videoEl.parentElement
          if (parentEl) {
            const parentStyle = window.getComputedStyle(parentEl)
            if (parentStyle.position === 'static') {
              parentEl.style.position = 'relative'
            }
            videoEl.style.display = 'none'
            parentEl.insertBefore(targetElement, parentEl.firstChild)
            videoEl._llp_canvas = targetElement
          }
        }

        lowLatencyPlayer.on('firstFrame', () => {
          console.log('[useRtspPlayer] ✅ LowLatencyPlayer 第一帧到达')
          hideOverlay(sourceId)
          if (onPlaying) {onPlaying(source)}
        })

        lowLatencyPlayer.on('ready', () => {
          console.log('[useRtspPlayer] ✅ LowLatencyPlayer 播放器就绪')
        })

        lowLatencyPlayer.on('stats', (stats) => {
          console.debug('[useRtspPlayer] LowLatencyPlayer 统计:', stats)
          if (source && stats.width && stats.height) {
            // 🎯 只记录首次收到的分辨率（即摄像头原始分辨率），
            // 防止后续统计更新用不同值覆盖
            if (!source.originalWidth) {
              source.originalWidth = stats.width
              source.originalHeight = stats.height
              console.log(`[useRtspPlayer] 记录原始分辨率: ${stats.width}x${stats.height}`)
            }
          }
        })

        lowLatencyPlayer.on('error', (error) => {
          console.error('[useRtspPlayer] ❌ LowLatencyPlayer 播放错误:', error)
          // 🎯 不立即显示失败，给自动重连机会
          // 仅显示"重连中"提示而非永久错误覆盖
          showLoadingOverlay(sourceId)
          if (onError) {onError(source, error)}
        })

        lowLatencyPlayer.on('reconnecting', (info) => {
          console.log(`[useRtspPlayer] 🔁 正在重连 (第 ${info.attempt} 次，延迟 ${info.delay}ms)...`)
          // 更新覆盖提示文字为重连中
          const previewCard = document.querySelector(`[data-source-id="${sourceId}"]`)
          if (previewCard) {
            const overlay = previewCard.querySelector('.source-loading-overlay')
            if (overlay) {
              const textDiv = overlay.querySelector('div')
              if (textDiv) {textDiv.textContent = `正在重连 (${info.attempt}/${lowLatencyPlayer._maxReconnectAttempts})...`}
            }
          }
        })

        lowLatencyPlayer.on('reconnected', () => {
          console.log('[useRtspPlayer] ✅ LowLatencyPlayer 重连成功')
          hideOverlay(sourceId)
          if (onPlaying) {onPlaying(source)}
        })

        const sessionId = await lowLatencyPlayer.startPlayback({
          url: rtspUrl,
          targetElement,
          windowLabel: 'main',
          enableHwAccel: true,
          nativeResolution: true,  // 🎯 使用原始分辨率解码，CSS 负责缩放显示
          frameRate: 10,
          username: source.username,
          password: source.password,
          useTcp: true,
          bufferSize: 10,
          maxDelay: 50
        })

        videoEl._lowLatencyPlayer = lowLatencyPlayer
        players.value[sourceId] = { videoEl, lowLatencyPlayer, canvas: targetElement }
        // 将播放器和 sessionId 存储到 source 上，供画布复用以避免双重解码
        // 使用不可枚举属性，防止 JSON.stringify 和展开运算符触发循环引用
        if (source) {
          Object.defineProperty(source, '_lowLatencyPlayer', {
            value: lowLatencyPlayer,
            writable: true,
            enumerable: false,
            configurable: true
          })
          Object.defineProperty(source, '_llpSessionId', {
            value: lowLatencyPlayer.sessionId,
            writable: true,
            enumerable: false,
            configurable: true
          })
        }
        console.log('[useRtspPlayer] ✅ LowLatencyPlayer 播放启动成功')
      } catch (error) {
        console.error('[useRtspPlayer] ❌ LowLatencyPlayer 播放失败:', error)
        showFailedOverlay(sourceId, '播放失败')
        if (onError) {onError(source, error)}
      }

    } catch (error) {
      console.error('[useRtspPlayer] 初始化网络摄像头失败:', error)
      showFailedOverlay(source.id, '初始化失败')
      if (onError) {onError(source)}
    } finally {
      if (source?.id) {
        initializingSources.delete(source.id)
      }
    }
  }

  const playSource = (sourceId) => {
    const player = players.value[sourceId]
    if (!player || !player.videoEl) {return}

    const videoEl = player.videoEl

    if (videoEl._lowLatencyPlayer) {
      videoEl._lowLatencyPlayer.resume().catch(e => {
        console.warn(`[useRtspPlayer] 播放失败: ${sourceId}`, e)
      })
    }
  }

  const pauseSource = async (sourceId) => {
    const player = players.value[sourceId]
    if (!player || !player.videoEl) {return}

    const videoEl = player.videoEl

    if (videoEl._lowLatencyPlayer) {
      try {
        await videoEl._lowLatencyPlayer.pause()
        console.log(`[useRtspPlayer] 已暂停: ${sourceId}`)
      } catch (e) {
        console.warn(`[useRtspPlayer] 暂停失败: ${sourceId}`, e)
      }
    }
  }

  const resumeSource = async (sourceId) => {
    const player = players.value[sourceId]
    if (!player || !player.videoEl) {return}

    const videoEl = player.videoEl

    if (videoEl._lowLatencyPlayer) {
      try {
        await videoEl._lowLatencyPlayer.resume()
        console.log(`[useRtspPlayer] 已恢复: ${sourceId}`)
      } catch (e) {
        console.warn(`[useRtspPlayer] 恢复失败: ${sourceId}`, e)
      }
    }
  }

  const togglePlayPause = async (sourceId) => {
    const player = players.value[sourceId]
    if (!player || !player.videoEl) {return}

    const videoEl = player.videoEl

    if (videoEl._lowLatencyPlayer) {
      if (videoEl._lowLatencyPlayer.isPlaying) {
        await videoEl._lowLatencyPlayer.pause()
      } else {
        await videoEl._lowLatencyPlayer.resume()
      }
    }
  }

  const pauseAll = async () => {
    for (const sourceId of Object.keys(players.value)) {
      await pauseSource(sourceId)
    }
    console.log('[useRtspPlayer] 已暂停所有播放')
  }

  const resumeAll = async () => {
    for (const sourceId of Object.keys(players.value)) {
      await resumeSource(sourceId)
    }
    console.log('[useRtspPlayer] 已恢复所有播放')
  }

  const togglePlayPauseAll = async () => {
    let hasPlaying = false

    for (const sourceId of Object.keys(players.value)) {
      const player = players.value[sourceId]
      if (player && player.videoEl && player.videoEl._lowLatencyPlayer && player.videoEl._lowLatencyPlayer.isPlaying) {
         hasPlaying = true
         break
      }
    }

    if (hasPlaying) {
      await pauseAll()
    } else {
      await resumeAll()
    }
  }

  const onUnmount = async () => {
    await destroyAllPlayers()
    overlayContainers.forEach((overlay) => {
      if (overlay.parentNode) {
        overlay.parentNode.removeChild(overlay)
      }
    })
    overlayContainers.clear()
  }

  return {
    players,
    initializingSources,

    initNetworkCameraStream,
    destroyPlayer,
    destroyPlayerBySourceId,
    destroyAllPlayers,
    playSource,
    pauseSource,
    resumeSource,
    togglePlayPause,
    pauseAll,
    resumeAll,
    togglePlayPauseAll,

    showLoadingOverlay,
    showFailedOverlay,
    showConfigRequiredOverlay,
    hideOverlay,
    cleanupOverlay,

    discoverOnvifDevice,
    scanOnvifDevices,
    checkOnvifDevice,
    autoDiscoverRtspUrl,
    testRtspUrl,

    onUnmount,

    addGlobalEventListener,
    removeGlobalEventListener,
    cleanupGlobalEventListeners
  }
}
