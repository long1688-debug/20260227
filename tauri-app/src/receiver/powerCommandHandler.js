/**
 * 接收端/学生端电源命令处理器
 *
 * 此模块用于在学生端/接收端接收并执行来自教师端的电源管理命令
 * 当WebSocket收到 power-command 消息时，调用相应的Tauri命令执行本地电源操作
 *
 * 使用方式：
 * 1. 在WebSocket消息处理函数中调用 handlePowerCommand()
 * 2. 确保学生端/接收端应用有执行电源操作的权限
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 处理来自教师端的电源管理命令
 *
 * @param {Object} message - WebSocket接收到的消息对象
 * @returns {Promise<boolean>} - 是否成功处理了电源命令
 */
export async function handlePowerCommand(message) {
  // 检查是否是电源命令
  if (message.type !== 'power-command') {
    return false
  }

  const { action, targetId, timestamp } = message

  console.log(`[电源命令] 收到电源命令: action=${action}, targetId=${targetId}`)

  try {
    let result

    switch (action) {
      case 'shutdown':
        console.log('[电源命令] 执行本地关机')
        result = await invoke('local_shutdown')
        break

      case 'restart':
        console.log('[电源命令] 执行本地重启')
        result = await invoke('local_restart')
        break

      case 'sleep':
        console.log('[电源命令] 执行本地休眠')
        result = await invoke('local_sleep')
        break

      default:
        console.warn(`[电源命令] 不支持的电源操作: ${action}`)
        return false
    }

    console.log(`[电源命令] 电源命令执行成功: ${action}`)
    return true
  } catch (error) {
    console.error(`[电源命令] 电源命令执行失败: ${action}`, error)
    return false
  }
}

/**
 * 在WebSocket消息处理中集成电源命令处理
 *
 * 示例用法：
 *
 * websocket.onmessage = async (event) => {
 *   const message = JSON.parse(event.data)
 *
 *   // 先尝试处理为电源命令
 *   const handled = await handlePowerCommand(message)
 *   if (handled) return // 已处理，不再继续
 *
 *   // 处理其他类型的消息...
 * }
 */
