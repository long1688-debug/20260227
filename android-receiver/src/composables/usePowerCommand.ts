import { useReceiverStore } from '../stores/receiverStore';
import { PowerCommandPlugin } from '../plugins/capacitor-plugins';
import type { SignalingMessage } from '../types/receiver';

export function usePowerCommand() {
  const store = useReceiverStore();

  async function handlePowerCommand(msg: SignalingMessage): Promise<boolean> {
    if (msg.type !== 'power-command') {
      return false;
    }

    const action = msg.action as string;
    console.log(`[电源命令] 收到: action=${action}`);

    if (!store.config.allow_remote_desktop) {
      console.warn('[电源命令] 未允许远程桌面');
      reportResult(action, false, true, '未允许远程桌面');
      return true;
    }

    try {
      let result: any;
      switch (action) {
        case 'shutdown':
          result = await PowerCommandPlugin.shutdown();
          break;
        case 'restart':
          result = await PowerCommandPlugin.restart();
          break;
        case 'sleep':
          result = await PowerCommandPlugin.sleep();
          break;
        default:
          console.warn(`[电源命令] 未知操作: ${action}`);
          return false;
      }
      console.log(`[电源命令] 执行结果:`, result);
      return true;
    } catch (error) {
      console.error(`[电源命令] 执行失败: ${action}`, error);
      reportResult(action, false, true, (error as Error).message);
      return false;
    }
  }

  function reportResult(action: string, success: boolean, degraded: boolean, message?: string) {
    console.log(`[电源命令] 上报结果: action=${action}, success=${success}, degraded=${degraded}`);
  }

  return {
    handlePowerCommand,
  };
}
