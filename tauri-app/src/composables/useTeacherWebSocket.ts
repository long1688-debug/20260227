import { invoke } from '@tauri-apps/api/core'

export function useTeacherWebSocket(receiverStore: any) {
  let teacherWs: WebSocket | null = null
  let teacherHeartbeatTimer: ReturnType<typeof setInterval> | null = null

  const connectToNodeServer = async () => {
    try {
      let wsBase = 'ws://127.0.0.1:8082'
      try {
        const { getServiceUrl } = await import('../utils/networkConfig.js')
        const url = await getServiceUrl('websocket')
        if (url) { wsBase = url }
      } catch (e) {
        console.warn('[教师端] 读取WebSocket配置失败，使用默认地址:', e?.message)
      }
      const wsUrl = `${wsBase}/ws`
      teacherWs = new WebSocket(wsUrl)
      console.log('[教师端] 正在连接 Node.js 服务器:', wsUrl)

      teacherWs.onopen = () => {
        console.log('[教师端] ✅ 已连接 Node.js 服务器')

        const registerMsg = {
          type: 'register',
          clientId: 'teacher_main',
          clientName: '教师端主控',
          clientType: 'teacher'
        }
        teacherWs!.send(JSON.stringify(registerMsg))
        console.log('[教师端] 已发送注册消息:', registerMsg)

        teacherHeartbeatTimer = setInterval(() => {
          if (teacherWs && teacherWs.readyState === WebSocket.OPEN) {
            teacherWs.send(JSON.stringify({ type: 'ping' }))
          }
        }, 30000)
      }

      teacherWs.onmessage = async (event) => {
        try {
          const data = JSON.parse(event.data)
          console.log('[教师端] 收到消息:', data.type)

          if (data.type === 'register' && data.clientType !== 'teacher') {
            console.log('[教师端] 收到接收端注册:', data)
            const existingReceiver = receiverStore.genericReceivers.find(
              (r: any) => r.receiverId === data.receiverId || r.id === data.clientId
            )
            if (!existingReceiver) {
              let teacherIP = '127.0.0.1'
              try {
                const { getPublicHost } = await import('../utils/networkConfig.js')
                const cfgIp = await getPublicHost('teacher')
                if (cfgIp && cfgIp !== '127.0.0.1' && !cfgIp.startsWith('0.')) {
                  teacherIP = cfgIp
                } else {
                  const localIp = await invoke('get_local_ip')
                  if (localIp && localIp !== '127.0.0.1' && !localIp.startsWith('0.')) {
                    teacherIP = localIp
                  }
                }
              } catch (e) {
                console.warn('[教师端] 获取本机IP失败，使用 127.0.0.1:', e)
              }
              const newId = receiverStore.addGenericReceiver({
                name: data.name || data.clientName || '未知接收端',
                receiverId: data.receiverId || data.clientId,
                teacherIP: teacherIP,
                capabilities: data.capabilities || { camera: true, remoteDesktop: true, audio: true, handRaise: true }
              })
              console.log('[教师端] 已添加接收端:', data.name || data.clientName, 'ID:', newId, 'IP:', teacherIP)
              setTimeout(() => { receiverStore.connectReceiver(newId) }, 500)
            } else {
              console.log('[教师端] 接收端已存在:', existingReceiver.name)
            }
            console.log('[教师端] 接收端已接入，等待教师手动开始直播')
          }

          if (data.type === 'receiver_disconnected') {
            console.log('[教师端] 接收端断开:', data.receiverId)
          }

          if (data.type === 'live_stream_started') {
            console.log('[教师端] 收到直播流开始通知:', data.streamInfo)
          }

          if (data.type === 'live_stream_stopped') {
            console.log('[教师端] 收到直播流停止通知')
          }
        } catch (e) {
          console.warn('[教师端] 消息解析失败:', e)
        }
      }

      teacherWs.onerror = (error) => {
        console.warn('[教师端] Node.js 服务器连接失败:', error.message)
      }

      teacherWs.onclose = () => {
        console.log('[教师端] Node.js 服务器连接断开')
        if (teacherHeartbeatTimer) {
          clearInterval(teacherHeartbeatTimer)
          teacherHeartbeatTimer = null
        }
        setTimeout(() => {
          if (!teacherWs || teacherWs.readyState === WebSocket.CLOSED) {
            connectToNodeServer()
          }
        }, 3000)
      }
    } catch (error) {
      console.warn('[教师端] Node.js 服务器连接异常:', error.message)
    }
  }

  const disconnectFromNodeServer = () => {
    if (teacherHeartbeatTimer) {
      clearInterval(teacherHeartbeatTimer)
      teacherHeartbeatTimer = null
    }
    if (teacherWs) {
      teacherWs.close()
      teacherWs = null
    }
  }

  return {
    connectToNodeServer,
    disconnectFromNodeServer
  }
}
