<template>
  <div class="license-guard">
    <!-- 许可证未激活状态 -->
    <div
      v-if="!isActivated"
      class="license-activation"
    >
      <div class="activation-header">
        <h2>软件许可证激活</h2>
        <p>请激活软件许可证以继续使用教师端功能</p>
      </div>

      <div class="activation-content">
        <!-- 机器码显示 -->
        <div class="machine-code-section">
          <h3>机器码</h3>
          <div class="machine-code-display">
            <el-input
              v-model="machineCode"
              readonly
              size="large"
            >
              <template #append>
                <el-button
                  icon="CopyDocument"
                  @click="copyMachineCode"
                >
                  复制
                </el-button>
              </template>
            </el-input>
          </div>
          <p class="machine-code-hint">
            请将此机器码提供给管理员获取许可证密钥（也可先获取未绑定授权码，激活时联网自动绑定本机）
          </p>
        </div>

        <!-- 许可证激活输入 -->
        <div class="license-activation-section">
          <h3>许可证激活</h3>
          <el-form
            :model="activationForm"
            :rules="activationRules"
            @submit.prevent="activateLicense"
          >
            <el-form-item
              label="许可证密钥"
              prop="registrationCode"
            >
              <el-input
                v-model="activationForm.registrationCode"
                placeholder="请输入许可证密钥"
                size="large"
                :disabled="activating"
              />
            </el-form-item>
            <el-form-item
              label="用户名（选填）"
              prop="userName"
            >
              <el-input
                v-model="activationForm.userName"
                placeholder="选填，如学校名称；留空可在控制台补充"
                size="large"
                :disabled="activating"
              />
            </el-form-item>
            <el-form-item label="服务器地址">
              <el-input
                v-model="activationForm.serverUrl"
                placeholder="留空使用默认授权服务"
                size="large"
                :disabled="activating"
                @change="checkServerStatus"
                @keyup.enter="checkServerStatus"
              />
            </el-form-item>
            <el-form-item>
              <el-button
                type="primary"
                size="large"
                :loading="activating"
                style="width: 100%;"
                @click="activateLicense"
              >
                {{ activating ? '激活中...' : '激活许可证' }}
              </el-button>
            </el-form-item>
          </el-form>
        </div>

        <!-- 试用信息 -->
        <div
          v-if="trialActive && !isActivated"
          class="trial-info"
        >
          <el-alert
            title="试用版"
            type="warning"
            show-icon
            :closable="false"
          >
            <template #default>
              <div class="trial-countdown">
                <span>剩余试用时间：</span>
                <span
                  class="countdown-time"
                  :class="{ 'countdown-warning': isWarning }"
                >
                  {{ remainingFormatted }}
                </span>
              </div>
            </template>
          </el-alert>
        </div>

        <!-- 服务器状态 -->
        <div class="server-status">
          <el-descriptions
            :column="1"
            border
            size="small"
          >
            <el-descriptions-item label="许可证服务器">
              <el-tag :type="serverOnline ? 'success' : 'danger'">
                {{ serverOnline ? '在线' : '离线' }}
              </el-tag>
            </el-descriptions-item>
            <el-descriptions-item label="服务器地址">
              {{ activationForm.serverUrl || DEFAULT_AUTH_SERVER_URL }}
            </el-descriptions-item>
          </el-descriptions>
        </div>

        <!-- 试用已用完提示（30 分钟试用到期后不再发放新试用） -->
        <div
          v-if="trialExhausted"
          class="trial-exhausted-section"
        >
          <el-alert
            title="30 分钟试用已结束"
            type="error"
            show-icon
            :closable="false"
          >
            <template #default>
              <p class="trial-exhausted-hint">
                您的 30 分钟试用次数已用完，请激活许可证后才能继续使用软件。
              </p>
            </template>
          </el-alert>
        </div>

        <!-- 试用按钮 -->
        <div
          v-if="!trialExhausted"
          class="trial-button-section"
        >
          <el-button
            type="warning"
            size="large"
            plain
            :loading="startingTrial"
            style="width: 100%;"
            @click="startTrial"
          >
            ⏳ 未注册试用30分钟
          </el-button>
          <p class="trial-hint">
            试用期间可体验全部功能，到期后需激活许可证才能继续使用
          </p>
        </div>

        <!-- 退出应用按钮 -->
        <div class="exit-section">
          <el-button
            type="info"
            size="large"
            plain
            style="width: 100%;"
            @click="exitApplication"
          >
            退出应用
          </el-button>
        </div>
      </div>
    </div>

    <!-- 许可证已激活状态 -->
    <div
      v-else
      class="license-activated"
    >
      <div class="activation-success">
        <el-result
          icon="success"
          title="许可证已激活"
          :sub-title="`欢迎使用 ${registrationInfo?.user_name || '用户'}`"
        >
          <template #extra>
            <el-button
              type="primary"
              @click="$emit('license-verified')"
            >
              进入系统
            </el-button>
            <el-button @click="showLicenseDetails = true">
              查看详情
            </el-button>
          </template>
        </el-result>
      </div>
    </div>

    <!-- 许可证详情对话框 -->
    <el-dialog
      v-model="showLicenseDetails"
      title="许可证信息"
      width="500px"
    >
      <el-descriptions
        :column="1"
        border
      >
        <el-descriptions-item label="激活状态">
          <el-tag type="success">
            已激活
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="用户名">
          {{ registrationInfo?.user_name }}
        </el-descriptions-item>
        <el-descriptions-item label="机器码">
          {{ registrationInfo?.machine_code }}
        </el-descriptions-item>
        <el-descriptions-item label="许可证密钥">
          {{ registrationInfo?.registration_code }}
        </el-descriptions-item>
        <el-descriptions-item label="许可证类型">
          {{ registrationInfo?.license_type === 'permanent' ? '永久版' : '试用版' }}
        </el-descriptions-item>
        <el-descriptions-item label="激活时间">
          {{ formatDate(registrationInfo?.register_date) }}
        </el-descriptions-item>
        <el-descriptions-item
          v-if="registrationInfo?.expiry_date"
          label="到期时间"
        >
          {{ formatDate(registrationInfo?.expiry_date) }}
        </el-descriptions-item>
      </el-descriptions>

      <template #footer>
        <el-button @click="showLicenseDetails = false">
          关闭
        </el-button>
        <el-button
          type="danger"
          @click="deactivateLicense"
        >
          停用许可证
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, watch } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { useTrial } from '../composables/useTrial';
import { exitApplication } from '../utils/tauri-api';

// Props
// 授权服务器默认地址（与 license.rs 的 DEFAULT_AUTH_SERVER_URL 保持一致）
// 【预留】上线部署后替换为公网授权服务器地址，例如 "https://license.example.com"
// 激活表单中的服务器地址留空时即使用此默认值
// 注意：未绑定授权码（签发时机器码留空）必须联网激活，地址不可用时无法完成绑定
const DEFAULT_AUTH_SERVER_URL = 'http://localhost:8083';

const props = defineProps({
  autoCheck: {
    type: Boolean,
    default: true
  }
});

// Emits
const emit = defineEmits(['license-verified', 'license-failed', 'trial-expired']);

// 响应式数据
const machineCode = ref('');
const isActivated = ref(false);
const registrationInfo = ref(null);
const serverOnline = ref(false);
const activating = ref(false);
const showLicenseDetails = ref(false);

const activationForm = ref({
  registrationCode: '',
  userName: '',
  serverUrl: ''
});

const activationRules = {
  registrationCode: [
    { required: true, message: '请输入许可证密钥', trigger: 'blur' },
    { min: 20, message: '授权码格式不正确', trigger: 'blur' }
  ],
  // 用户名选填：填了会同步到控制台的学校名称，留空由管理员在控制台后期编辑补充
  userName: [
    {
      validator: (rule, value, callback) => {
        if (!value || value.trim().length >= 2) {
          callback();
        } else {
          callback(new Error('填写时至少 2 个字符，可留空'));
        }
      },
      trigger: 'blur'
    }
  ]
};

// 试用相关 - 使用 useTrial composable
const {
  trialActive,
  remainingFormatted,

  expired,
  isWarning,
  startTrial: trialStart,
  stopTrial,
  // 试用信息以后端为准（见 onMounted 注释），localStorage 仅由 useTrial 内部做倒计时容灾
  initFromBackend
} = useTrial();

// 试用已用完（过期后后端不再发放新试用）：true 时隐藏"开始试用"按钮，强制激活
const trialExhausted = ref(false);

const startingTrial = ref(false);

// 监听试用到期：只向上抛出事件，提示框与"直接退出"由常驻的 TeacherWindow 统一处理
// （开始试用后本组件就会被卸载，这里的 watch 收不到到期事件，因此不能依赖它做 UI）
watch(expired, (isExpired) => {
  if (isExpired) {
    emit('trial-expired');
  }
});

// 方法
onMounted(async () => {
  // 每次启动都显示激活页：试用状态以后端为准（未激活时后端每次启动发放 30 分钟），
  // 不再用 localStorage 倒计时静默进入——激活表单必须始终可见、可操作
  if (props.autoCheck) {
    await checkLicenseStatus();
    // 总是检测服务器状态：不填地址时也要按默认地址检测，
    // 否则 serverOnline 停留在初始 false，明明通着也显示"离线"
    await checkServerStatus();
  }
});

async function checkLicenseStatus() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const status = await invoke('get_registration_status');

      machineCode.value = status.machine_code;
      isActivated.value = status.activated;

      if (status.activated && status.info) {
        registrationInfo.value = status.info;
        // 已激活，停止试用倒计时
        if (trialActive.value) {
          stopTrial();
        }
      }

      // 从后端同步试用状态
      if (status.trial && !status.activated) {
        const ok = initFromBackend(status.trial);
        // 后端返回的试用已过期（remaining=0）：标记试用已用完，禁用再次开始试用
        if (!ok) {
          trialExhausted.value = true;
        }
      }
    } else {
      // 浏览器模式下无法获取真实机器码，提示使用桌面应用
      machineCode.value = '（请在桌面应用中查看机器码）';
      isActivated.value = false;
    }
  } catch (error) {
    console.error('检查许可证状态失败:', error);
    ElMessage.error('检查许可证状态失败');
    emit('license-failed', error);
  }
}

async function checkServerStatus() {
  try {
    const base = (activationForm.value.serverUrl || DEFAULT_AUTH_SERVER_URL).replace(/\/+$/, '');
    const response = await fetch(`${base}/health`);
    serverOnline.value = response.ok;
  } catch (error) {
    serverOnline.value = false;
  }
}

// 开始试用
async function startTrial() {
  startingTrial.value = true;

  try {
    // 调用后端获取试用状态（会复用已有未过期试用）
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const result = await invoke('get_registration_status');

      if (result.trial) {
        // 使用后端返回的试用信息初始化倒计时
        const ok = initFromBackend(result.trial);
        if (ok) {
          emit('license-verified');
        } else {
          // 试用已用完（后端不再发放新试用）
          trialExhausted.value = true;
          ElMessage.error('30 分钟试用次数已用完，请激活许可证后使用');
        }
      } else if (result.activated) {
        // 已激活，无需试用
        isActivated.value = true;
        if (result.info) {registrationInfo.value = result.info;}
        emit('license-verified');
      }
    } else {
      // 浏览器模式 - 纯前端试用
      trialStart();
      emit('license-verified');
    }
  } catch (error) {
    console.error('启动试用失败:', error);
    // 降级：纯前端试用
    trialStart();
    emit('license-verified');
  } finally {
    startingTrial.value = false;
  }
}


async function activateLicense() {
  const code = (activationForm.value.registrationCode || '').trim();
  const userName = (activationForm.value.userName || '').trim();
  if (!code) {
    ElMessage.warning('请填写许可证密钥');
    return;
  }
  // 用户名选填：填了同步到控制台学校名称，留空由控制台后期编辑补充
  if (userName && userName.length < 2) {
    ElMessage.warning('用户名至少 2 个字符，或留空');
    return;
  }

  activating.value = true;

  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const result = await invoke('activate_registration', {
        request: {
          registrationCode: code,
          userName,
          serverUrl: activationForm.value.serverUrl || null
        }
      });

      if (result.success) {
        ElMessage.success('许可证激活成功！');
        await checkLicenseStatus(); // 重新检查状态
        emit('license-verified');
      } else {
        const errorMessages = {
          LICENSE_LEGACY_CODE: '该授权码为旧格式，请联系销售换取新版授权码',
          LICENSE_MACHINE_MISMATCH: '授权码与当前机器不匹配，请使用本机机器码重新申请',
          LICENSE_PRODUCT_MISMATCH: '该授权码仅限视频管理系统使用，无法在教师端激活',
          LICENSE_KEY_ID_UNKNOWN: '授权码使用的密钥版本未知，请更新教师端或联系销售',
          LICENSE_SIGNATURE_INVALID: '授权码无效或已被篡改',
          LICENSE_EXPIRED: '授权码已过期，请续期或重新申请',
          LICENSE_ALREADY_BOUND: '该授权码已绑定到其它设备，无法在本机激活',
          LICENSE_BIND_REQUIRED: '该授权码为未绑定码，需联网激活：请检查网络与服务器地址',
        };
        const msg = (result.error_code && errorMessages[result.error_code]) || result.message || '激活失败';
        ElMessage.error(msg);
      }
    } else {
      ElMessage.info('浏览器模式下无法执行激活操作');
    }
  } catch (error) {
    console.error('激活许可证失败:', error);
    ElMessage.error('激活失败: ' + error.message);
  } finally {
    activating.value = false;
  }
}

async function deactivateLicense() {
  try {
    await ElMessageBox.confirm(
      '确定要停用许可证吗？停用后需要重新激活才能使用。',
      '确认停用',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning',
      }
    );

    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const result = await invoke('deactivate_registration');

      if (result.success) {
        ElMessage.success('许可证已停用');
        await checkLicenseStatus();
        showLicenseDetails.value = false;
      } else {
        ElMessage.error(result.message || '停用失败');
      }
    }
  } catch (error) {
    if (error !== 'cancel') {
      console.error('停用许可证失败:', error);
      ElMessage.error('停用失败: ' + error.message);
    }
  }
}

function copyMachineCode() {
  navigator.clipboard.writeText(machineCode.value).then(() => {
    ElMessage.success('机器码已复制到剪贴板');
  }).catch(() => {
    // 降级方案：创建临时输入框
    const textArea = document.createElement('textarea');
    textArea.value = machineCode.value;
    document.body.appendChild(textArea);
    textArea.select();
    document.execCommand('copy');
    document.body.removeChild(textArea);
    ElMessage.success('机器码已复制到剪贴板');
  });
}

function formatDate(dateStr) {
  if (!dateStr) {return '未知';}
  try {
    const date = new Date(dateStr);
    return date.toLocaleString('zh-CN');
  } catch {
    return dateStr;
  }
}

// 退出应用：统一走 utils/tauri-api 的 exitApplication（调用后端 exit_application 结束进程）
// 原先用 @tauri-apps/api/app 的 app.exit(0)，Tauri 2 中该导出不存在，调用会直接抛错

// 暴露方法供父组件调用
defineExpose({
  checkLicenseStatus,
  activateLicense,
  deactivateLicense,
  startTrial,
  stopTrial
});
</script>

<style scoped>
.license-guard {
  width: 100%;
  height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
  padding: 20px;
  box-sizing: border-box;
  overflow: hidden; /* 防止外层滚动 */
}

.license-activation,
.license-activated {
  width: 600px;
  max-width: 90vw;
  max-height: 100vh; /* 使用完整视口高度 */
  background: white;
  border-radius: 12px;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.1);
  overflow: hidden; /* 隐藏滚动条 */
  display: flex;
  flex-direction: column;
}

.activation-header {
  background: #409eff;
  color: white;
  padding: 16px 30px; /* 进一步减小头部padding */
  text-align: center;
  flex-shrink: 0;
}

.activation-header h2 {
  margin: 0 0 6px 0;
  font-size: 22px; /* 缩小标题 */
  font-weight: 600;
  line-height: 1.2;
}

.activation-header p {
  margin: 0;
  opacity: 0.9;
  font-size: 13px; /* 缩小副标题 */
}

.activation-content {
  padding: 16px 30px 20px 30px; /* 减小padding */
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 10px; /* 进一步减小间距 */
  overflow: hidden; /* 隐藏内部滚动 */
}

.machine-code-section,
.registration-code-section {
  margin-bottom: 0;
}

.machine-code-section h3,
.registration-code-section h3 {
  margin: 0 0 6px 0;
  color: #303133;
  font-size: 15px; /* 缩小标题 */
  font-weight: 500;
}

.machine-code-display {
  margin-bottom: 4px;
}

.machine-code-hint {
  color: #909399;
  font-size: 11px; /* 进一步缩小字体 */
  margin: 0;
  line-height: 1.3;
}

.trial-info {
  margin-bottom: 0;
}

/* 优化试用版提示框 */
.trial-info :deep(.el-alert) {
  padding: 8px 12px; /* 减小内边距 */
}

.trial-info :deep(.el-alert__title) {
  font-size: 13px; /* 缩小标题 */
}

.trial-info :deep(.el-alert__description) {
  font-size: 12px; /* 缩小描述 */
  margin-top: 2px;
}

.trial-countdown {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
}

.countdown-time {
  font-weight: 700;
  font-size: 16px;
  color: #e6a23c;
  font-variant-numeric: tabular-nums;
}

.countdown-warning {
  color: #f56c6c;
  animation: blink 1s ease-in-out infinite;
}

@keyframes blink {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.server-status {
  margin-top: 0;
}

/* 优化服务器状态表 */
.server-status :deep(.el-descriptions) {
  font-size: 12px; /* 缩小表格字体 */
}

.trial-button-section {
  margin-top: 0;
  text-align: center;
}

.trial-hint {
  margin-top: 4px;
  font-size: 10px; /* 进一步缩小提示文字 */
  color: #909399;
  line-height: 1.3;
}

.trial-exhausted-section {
  margin-top: 0;
}

.trial-exhausted-hint {
  margin: 4px 0 0 0;
  font-size: 12px;
  color: #f56c6c;
  line-height: 1.3;
}

.exit-section {
  margin-top: 0;
  text-align: center;
}

.activation-success {
  padding: 40px;
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 1;
}

.license-activated {
  background: white;
  border-radius: 12px;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.1);
}

/* 响应式设计 */
@media (max-width: 768px) {
  .license-guard {
    padding: 10px;
    align-items: flex-start;
    padding-top: 20px;
  }

  .license-activation,
  .license-activated {
    width: 100%;
    max-width: none;
    max-height: 100vh;
    border-radius: 8px;
  }

  .activation-header {
    padding: 12px 20px;
  }

  .activation-header h2 {
    font-size: 18px;
  }

  .activation-header p {
    font-size: 11px;
  }

  .activation-content {
    padding: 12px 20px 16px 20px;
    gap: 8px;
  }

  .machine-code-section h3,
  .registration-code-section h3 {
    font-size: 13px;
  }
}

@media (max-width: 480px) {
  .license-guard {
    padding: 5px;
  }

  .activation-header {
    padding: 10px 15px;
  }

  .activation-header h2 {
    font-size: 16px;
  }

  .activation-content {
    padding: 10px 15px 14px 15px;
    gap: 6px;
  }
}
</style>
