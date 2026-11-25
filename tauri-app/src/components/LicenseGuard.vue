<template>
  <div class="license-guard">
    <!-- 正在检测许可证：永久码检测到后会直接进入系统，
         这里只做极短过渡，避免激活表单先闪一下再消失 -->
    <div
      v-if="checking"
      class="license-checking"
    >
      <div class="checking-card">
        <el-icon
          class="is-loading"
          :size="22"
        >
          <Loading />
        </el-icon>
        <p>正在检测许可证…</p>
      </div>
    </div>

    <!-- 两种状态共用同一张卡片：
         ① 无任何注册 → 保留现有状态（30 分钟试用倒计时 + 激活表单）
         ② 已激活的试用/临时码 → 显示剩余试用天数倒计时（可展开表单换正式码） -->
    <div
      v-else-if="!isActivated || isTrialLicense"
      class="license-activation"
    >
      <div class="activation-header">
        <p>{{ isTrialLicense ? '当前为试用授权，激活正式许可证后可长期使用' : '请激活软件许可证以继续使用教师端功能' }}</p>
      </div>

      <div class="activation-content">
        <!-- 试用码：剩余试用天数倒计时 -->
        <div
          v-if="isTrialLicense"
          class="trial-days-box"
        >
          <div class="trial-days-label">
            剩余试用天数
          </div>
          <div
            class="trial-days-value"
            :class="{ 'trial-days-warning': trialDaysLeft <= 3 }"
          >
            {{ trialDaysLeft }}
            <span class="trial-days-unit">天</span>
          </div>
          <div class="trial-expiry">
            到期时间：{{ formatDate(registrationInfo?.expiry_date) }}
          </div>
        </div>

        <!-- 试用码：进入系统（永久码启动时不会停留在此页） -->
        <div
          v-if="isTrialLicense"
          class="trial-enter-section"
        >
          <el-button
            type="primary"
            size="default"
            style="width: 100%; --el-button-bg-color: var(--oem-text-dim, #7D8DA1); --el-button-border-color: var(--oem-text-dim, #7D8DA1); --el-button-text-color: var(--oem-text, #D6DFE9); --el-button-hover-bg-color: var(--oem-text-dim, #7D8DA1); --el-button-hover-border-color: var(--oem-text-dim, #7D8DA1); --el-button-hover-text-color: var(--oem-app-bg, #05070C); --el-color-primary: var(--oem-primary, #3B82F6); --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1); --el-color-primary-light-5: #9aabc0; --el-color-primary-light-7: #bdc8d6; --el-color-primary-light-9: #e8edf2; --el-color-primary-dark-2: #31465f;"
            @click="$emit('license-verified')"
          >
            进入系统{{ trialCountdown > 0 ? ` (${trialCountdown}s)` : '' }}
          </el-button>
          <el-button
            type="primary"
            size="default"
            style="width: 100%; margin-top: 12px; --el-button-bg-color: var(--oem-panel-bg, #0A0F18); --el-button-border-color: var(--oem-text-dim, #7D8DA1); --el-button-text-color: var(--oem-text, #D6DFE9); --el-button-hover-bg-color: var(--oem-text-dim, #7D8DA1); --el-button-hover-border-color: var(--oem-text-dim, #7D8DA1); --el-button-hover-text-color: var(--oem-text, #D6DFE9); --el-color-primary: var(--oem-primary, #3B82F6); --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1); --el-color-primary-light-5: #9aabc0; --el-color-primary-light-7: #bdc8d6; --el-color-primary-light-9: #e8edf2; --el-color-primary-dark-2: #31465f;"
            @click="showUpgradeForm = !showUpgradeForm"
          >
            {{ showUpgradeForm ? '收起许可证输入' : '已有正式许可证？立即激活' }}
          </el-button>
        </div>

        <!-- 机器码显示（试用码默认收起，展开后可换正式许可证） -->
        <div
          v-if="!isActivated || showUpgradeForm"
          class="machine-code-section"
        >
          <h3>机器码</h3>
          <div class="machine-code-display">
            <el-input
              v-model="machineCode"
              readonly
              size="default"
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
        </div>

        <!-- 许可证激活输入（试用码默认收起，展开后可换正式许可证） -->
        <div
          v-if="!isActivated || showUpgradeForm"
          class="license-activation-section"
        >
          <el-form
            :model="activationForm"
            :rules="activationRules"
            @submit.prevent="activateLicense"
          >
            <el-form-item
              label="许可证密钥"
              prop="registrationCode"
              class="required-field"
            >
              <el-input
                v-model="activationForm.registrationCode"
                placeholder="请输入许可证密钥"
                size="default"
                :disabled="activating"
              />
            </el-form-item>
            <el-form-item>
              <el-button
                type="primary"
                size="default"
                :loading="activating"
                style="width: 100%;"
                @click="activateLicense"
              >
                {{ activating ? '激活中...' : '激活许可证' }}
              </el-button>
            </el-form-item>
            <el-form-item>
              <el-button
                type="primary"
                size="default"
                plain

                :loading="importing"
                style="width: 100%;"
                @click="triggerLicenseFileInput"
              >
                {{ importing ? '导入中...' : '导入授权文件(.lic)' }}
              </el-button>
              <input
                ref="licenseFileInput"
                type="file"
                accept=".lic"
                style="display: none;"
                @change="importLicenseFile"
              >
            </el-form-item>
          </el-form>
        </div>

        <!-- 试用信息 -->
        <div
          v-if="trialActive && !isActivated"
          class="trial-info"
        >
          <div class="trial-info-content">
            <el-icon class="trial-icon">
              <WarningFilled />
            </el-icon>
            <div class="trial-text">
              <span class="trial-title">试用版</span>
              <span class="trial-countdown">
                剩余试用时间：
                <span
                  class="countdown-time"
                  :class="{ 'countdown-warning': isWarning }"
                >
                  {{ remainingFormatted }}
                </span>
              </span>
            </div>
          </div>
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

        <!-- 试用按钮（仅无任何注册时显示；已激活的试用码不重复发 30 分钟试用） -->
        <div
          v-if="!trialExhausted && !isActivated"
          class="trial-button-section"
        >
          <el-button
            type="warning"
            size="default"
            :loading="startingTrial"
            style="width: 100%; background: var(--oem-panel-bg-2, #0E1522) !important; border-color: var(--oem-border, #1B2432) !important; color: var(--oem-text, #D6DFE9) !important;"
            @click="startTrial"
          >
            未注册试用30分钟
          </el-button>
          <el-button
            type="danger"
            size="default"
            style="width: 100%; background: var(--oem-panel-bg-2, #0E1522) !important; border-color: var(--oem-border, #1B2432) !important; color: var(--oem-text, #D6DFE9) !important;"
            @click="handleExit"
          >
            退出
          </el-button>
        </div>
      </div>
    </div>

    <!-- 已激活的永久码：启动时不再弹出本页（检查阶段直接向上抛 license-verified 进入系统），
         此处仅作为兜底渲染，正常情况下不会停留在此状态 -->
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
              进入系统{{ activatedCountdown > 0 ? ` (${activatedCountdown}s)` : '' }}
            </el-button>
          </template>
        </el-result>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { WarningFilled, Loading } from '@element-plus/icons-vue';
import { useTrial } from '../composables/useTrial';
import { exitApplication } from '../utils/tauri-api';

// Props
// 授权服务器默认地址（与 license.rs 的 DEFAULT_AUTH_SERVER_URL 保持一致）
// 【预留】上线部署后替换为公网授权服务器地址，例如 "https://license.example.com"
// 激活表单中的服务器地址留空时即使用此默认值
// 注意：未绑定授权码（签发时机器码留空）必须联网激活，地址不可用时无法完成绑定
// 默认地址在 onMounted 时从统一配置（config/network.ini）更新为真实局域网 IP
let DEFAULT_AUTH_SERVER_URL = 'http://127.0.0.1:8083';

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

const importing = ref(false);
const licenseFileInput = ref(null);
const showLicenseDetails = ref(false);

// 许可证检测中：只在拿到结果前渲染"检测中"过渡，
// 避免永久码场景下激活表单先闪一下再消失
const checking = ref(true);

// 试用码卡片上"换正式许可证"表单的展开状态
const showUpgradeForm = ref(false);

// 到期时间戳（毫秒），配合 nowRef 每秒刷新试用天数倒计时
const expiryTs = ref(0);
const nowRef = ref(Date.now());
let expiryTimer = null;

// 已激活的试用/临时码：显示剩余试用天数（永久码不走这个分支）
const isTrialLicense = computed(() => {
  if (!isActivated.value || !registrationInfo.value) {return false;}
  if (registrationInfo.value.license_type === 'permanent') {return false;}
  return expiryTs.value > 0;
});

const trialDaysLeft = computed(() => {
  if (!isTrialLicense.value) {return 0;}
  const ms = expiryTs.value - nowRef.value;
  if (ms <= 0) {return 0;}
  return Math.ceil(ms / (24 * 60 * 60 * 1000));
});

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
  // 从统一配置（config/network.ini）更新授权服务器默认地址
  try {
    const { getServiceUrl } = await import('../utils/networkConfig.js');
    const url = await getServiceUrl('license');
    if (url) { DEFAULT_AUTH_SERVER_URL = url; }
  } catch (e) {
    console.warn('[LicenseGuard] 读取授权服务器配置失败，使用默认地址:', e?.message);
  }
  // 启动时按许可证类型分流：
  //   永久码 → 不弹激活页，直接进入系统
  //   试用码 → 弹出本页，显示剩余试用天数倒计时
  //   无任何注册 → 保留原状态（30 分钟试用 + 激活表单）
  if (props.autoCheck) {
    await checkLicenseStatus(true);
    // 永久码已直接进入，无需再检测服务器状态（组件即将卸载）
    if (checking.value) {
      await checkServerStatus();
    }
  } else {
    // 停留在激活页：渲染卡片后把窗口设为固定尺寸（见 restoreWindowSize）
    checking.value = false;
    await nextTick();
    await restoreWindowSize();
  }
});

/** 授权页固定窗口尺寸（宽 x 高，逻辑像素），改尺寸只需改这里 */
const LICENSE_WINDOW_WIDTH = 600;
const LICENSE_WINDOW_HEIGHT = 446;

/**
 * 把主窗口还原成授权页固定尺寸并居中（激活页渲染后调用）。
 *
 * 场景：上一次进入过教师端主界面（窗口已最大化），按 F5 刷新后窗口仍是最大化态，
 * 而激活页的 body 背景是不透明深色 —— 于是一整块全屏背景压在其它软件上，
 * 既"尺寸不对"，也挡住并吃掉了对其他软件的点击。
 *
 * 尺寸固定，不再随卡片内容动态计算：内容变化（出现试用倒计时、展开正式码表单等）
 * 也不会再挤压底部按钮的显示空间。
 * 只做必要动作：非全屏时 setFullscreen(false) 是空操作；未最大化时跳过 unmaximize；
 * setSize 后调用 center() 重新居中（setSize 本身保持左上角不动，缩小后窗口会偏向屏幕左上）。
 */
async function restoreWindowSize() {
  if (!window.__TAURI__) {return;}
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const win = getCurrentWindow();
    // 非全屏时 tao 直接 return，不会影响最大化状态
    await win.setFullscreen(false);
    if (await win.isMaximized()) {
      await win.unmaximize();
    }

    await win.setSize({ type: 'Logical', width: LICENSE_WINDOW_WIDTH, height: LICENSE_WINDOW_HEIGHT });
    // setSize 只改尺寸、保持左上角不动，缩小后会偏向屏幕左上；
    // 因此调整尺寸后必须重新居中，否则激活窗不会居中显示。
    await win.center();
    console.log('[LicenseGuard] 激活页窗口固定尺寸:', LICENSE_WINDOW_WIDTH, 'x', LICENSE_WINDOW_HEIGHT);
  } catch (error) {
    // 还原失败不阻断激活流程（权限缺失、窗口已销毁等）
    console.warn('[LicenseGuard] 还原窗口尺寸失败:', error);
  }
}

/**
 * 查询注册/试用状态
 * @param {boolean} autoEnter 永久码是否直接进入系统（仅启动检测时为 true，
 *                            激活成功后的复检不走自动进入，由调用方自己 emit）
 * @param {{restoreWindow?: boolean}} opts 是否在渲染激活页前把窗口还原成 600×640。
 *        启动检测（autoEnter=true）默认还原；激活成功后的复检默认不还原，
 *        否则窗口会先被缩回 600×640、紧接着又被主界面 maximize，来回跳一下。
 */
async function checkLicenseStatus(autoEnter = false, opts = {}) {
  const restoreWindow = opts.restoreWindow ?? autoEnter;
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const status = await invoke('get_registration_status');

      machineCode.value = status.machine_code;
      isActivated.value = status.activated;

      if (status.activated && status.info) {
        registrationInfo.value = status.info;
        // 到期时间：永久码为 null（或 license_type=permanent），
        // 有到期时间即视为试用/临时码，渲染剩余天数倒计时
        const expiry = status.info.expiry_date ? Date.parse(status.info.expiry_date) : 0;
        expiryTs.value = Number.isFinite(expiry) ? expiry : 0;

        // 已激活，停止 30 分钟试用倒计时
        if (trialActive.value) {
          stopTrial();
        }

        // 永久码启动不弹激活页：保持 checking（渲染过渡态）并直接进入系统
        if (autoEnter && !isTrialLicense.value) {
          emit('license-verified', { auto: true });
          // 兜底：若父组件未因 license-verified 卸载本组件（异常情况），
          // 800ms 后结束过渡态，落到"已激活/进入系统"页，避免一直卡在检测中
          setTimeout(() => {
            checking.value = false;
          }, 800);
          return;
        }

        // 试用码：启动每秒刷新剩余天数
        if (isTrialLicense.value) {
          startExpiryTicker();
        }
      } else {
        expiryTs.value = 0;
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
  } finally {
    // 未走"永久码直接进入"的分支，结束过渡态，渲染真正的页面
    if (!(autoEnter && isActivated.value && !isTrialLicense.value)) {
      // 先结束过渡态让卡片渲染，再按卡片实际高度调整窗口，避免底部大片留白
      checking.value = false;
      if (restoreWindow) {
        await nextTick();
        await restoreWindowSize();
      }
    }
  }
}

function startExpiryTicker() {
  stopExpiryTicker();
  nowRef.value = Date.now();
  expiryTimer = setInterval(() => {
    nowRef.value = Date.now();
    // 到期后停止刷新（页面停留期间由用户点"进入系统"或后端下次启动清理）
    if (expiryTs.value && nowRef.value >= expiryTs.value) {
      stopExpiryTicker();
    }
  }, 1000);
}

function stopExpiryTicker() {
  if (expiryTimer) {
    clearInterval(expiryTimer);
    expiryTimer = null;
  }
}

// 试用码进入系统倒计时：5秒后自动进入
const trialCountdown = ref(0);
let trialCountdownTimer = null;

function startTrialCountdown() {
  if (trialCountdownTimer) {clearInterval(trialCountdownTimer);}
  trialCountdown.value = 5;
  trialCountdownTimer = setInterval(() => {
    trialCountdown.value--;
    if (trialCountdown.value <= 0) {
      clearInterval(trialCountdownTimer);
      trialCountdownTimer = null;
      emit('license-verified');
    }
  }, 1000);
}

function stopTrialCountdown() {
  if (trialCountdownTimer) {
    clearInterval(trialCountdownTimer);
    trialCountdownTimer = null;
  }
  trialCountdown.value = 0;
}

watch(isTrialLicense, (val) => {
  if (val) {startTrialCountdown();}
  else {stopTrialCountdown();}
});

// 已激活正式码进入系统倒计时：5秒后自动进入
const activatedCountdown = ref(0);
let activatedCountdownTimer = null;

function startActivatedCountdown() {
  if (activatedCountdownTimer) {clearInterval(activatedCountdownTimer);}
  activatedCountdown.value = 5;
  activatedCountdownTimer = setInterval(() => {
    activatedCountdown.value--;
    if (activatedCountdown.value <= 0) {
      clearInterval(activatedCountdownTimer);
      activatedCountdownTimer = null;
      emit('license-verified');
    }
  }, 1000);
}

function stopActivatedCountdown() {
  if (activatedCountdownTimer) {
    clearInterval(activatedCountdownTimer);
    activatedCountdownTimer = null;
  }
  activatedCountdown.value = 0;
}

watch(isActivated, (val) => {
  if (val && !isTrialLicense.value) {startActivatedCountdown();}
  else {stopActivatedCountdown();}
});

onUnmounted(() => {
  stopExpiryTicker();
  stopTrialCountdown();
  stopActivatedCountdown();
});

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

// 退出应用
async function handleExit() {
  try {
    ElMessageBox.confirm(
      '确定要退出软件吗？',
      '确认退出',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    ).then(async () => {
      await exitApplication();
    }).catch(() => {
      // 用户取消
    });
  } catch (error) {
    console.error('退出失败:', error);
    // 降级：直接退出
    await exitApplication();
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
    const errMsg = typeof error === 'string' ? error : (error?.message || JSON.stringify(error));
    ElMessage.error('激活失败: ' + errMsg);
  } finally {
    activating.value = false;
  }
}


function triggerLicenseFileInput() {
  licenseFileInput.value?.click();
}

async function importLicenseFile(event) {
  const file = event.target.files?.[0];
  if (!file) { return; }
  importing.value = true;
  try {
    const buf = await file.arrayBuffer();
    const bytes = new Uint8Array(buf);
    let content;
    if (bytes.length > 4 && bytes[0] === 0x54 && bytes[1] === 0x4C && bytes[2] === 0x46 && bytes[3] === 0x31) {
      const decrypted = new Uint8Array(bytes.length - 4);
      for (let i = 4; i < bytes.length; i++) {decrypted[i - 4] = bytes[i] ^ 0xA5;}
      content = new TextDecoder().decode(decrypted).trim();
    } else {
      content = new TextDecoder().decode(bytes).trim();
    }
    if (!content) {
      ElMessage.warning('授权文件为空');
      return;
    }
    activationForm.value.registrationCode = content;
    await activateLicense();
  } catch (error) {
    console.error('导入授权文件失败:', error);
    ElMessage.error('导入授权文件失败: ' + error.message);
  } finally {
    importing.value = false;
    event.target.value = '';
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
        // 停用后停留在激活页：还原窗口尺寸
        await checkLicenseStatus(false, { restoreWindow: true });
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
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: transparent;
  padding: 10px;
  box-sizing: border-box;
  overflow: hidden !important;
}

.license-activation,
.license-activated {
  width: 360px;
  max-width: 90vw;
  background: var(--oem-app-bg, #05070C);
  border-radius: 8px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
  overflow: hidden !important;
  display: flex;
  flex-direction: column;
  padding: 4px;
  max-height: calc(100vh - 40px);
  border: 1px solid var(--oem-border, #1B2432);

  /* 教师端主题色：蓝灰色调（与 TeacherWindow 保持一致） */
  --el-color-primary: var(--oem-primary, #3B82F6) !important;
  --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1) !important;
  --el-color-primary-light-5: #9aabc0 !important;
  --el-color-primary-light-7: #bdc8d6 !important;
  --el-color-primary-light-8: #d4dde6 !important;
  --el-color-primary-light-9: #e8edf2 !important;
  --el-color-primary-dark-2: #31465f !important;
  --el-color-warning: #facc15 !important;
  --el-color-warning-light-3: #fdd84a !important;
  --el-color-warning-light-5: #fde472 !important;
  --el-color-warning-light-7: #fef09a !important;
  --el-color-warning-light-8: #fef5b2 !important;
  --el-color-warning-light-9: #fefbe6 !important;
  --el-color-warning-dark-2: #eab308 !important;
  --el-color-danger: #ef4444 !important;
  --el-color-danger-light-3: #f27272 !important;
  --el-color-danger-light-5: #f59a9a !important;
  --el-color-danger-light-7: #f8c2c2 !important;
  --el-color-danger-light-8: #fad4d4 !important;
  --el-color-danger-light-9: #fdeaea !important;
  --el-color-danger-dark-2: #dc2626 !important;
  --el-color-success: #4ade80 !important;
  --el-color-success-light-3: #7de8a8 !important;
  --el-color-success-light-5: #a5f0c0 !important;
  --el-color-success-light-7: #cdf8d8 !important;
  --el-color-success-light-8: #e0fcea !important;
  --el-color-success-light-9: #f0fef5 !important;
  --el-color-success-dark-2: #3dc870 !important;
  --el-color-info: #8B949E !important;
  --el-color-info-light-3: #a8b0b8 !important;
  --el-color-info-light-5: #c0c7cd !important;
  --el-color-info-light-7: #d8dde2 !important;
  --el-color-info-light-8: #e4e8ec !important;
  --el-color-info-light-9: #f4f5f6 !important;
  --el-color-info-dark-2: #6E7681 !important;
}

.license-activation *,
.license-activated * {
  scrollbar-width: none !important;
  -ms-overflow-style: none !important;
}

.license-activation ::-webkit-scrollbar,
.license-activated ::-webkit-scrollbar {
  display: none !important;
  width: 0 !important;
  height: 0 !important;
}

.activation-header {
  background: linear-gradient(135deg, var(--oem-hover, #16202E) 0%, var(--oem-panel-bg, #0A0F18) 100%);
  color: var(--oem-text, #D6DFE9);
  padding: 6px 12px;
  text-align: center;
  flex-shrink: 0;
  border-radius: 8px 8px 0 0;
  margin-bottom: 4px;
  border-bottom: 1px solid var(--oem-hover, #16202E);
}

.activation-header p {
  margin: 0;
  color: #C9D1D9;
  font-size: 11px;
  line-height: 1.4;
}

.activation-content {
  padding: 2px 6px 4px 6px;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
  /* 内容超出时仅作为兜底可滚动，但绝不显示滚动条 */
  overflow-y: auto !important;
  overflow-x: hidden !important;
  scrollbar-width: none !important;
  -ms-overflow-style: none !important;
}

.activation-content::-webkit-scrollbar {
  display: none !important;
  width: 0 !important;
  height: 0 !important;
}

.machine-code-section {
  margin-bottom: 0;
}

.machine-code-section h3 {
  margin: 0 0 2px 0;
  color: var(--oem-text, #D6DFE9);
  font-size: 11px;
  font-weight: 500;
}

.machine-code-display {
  margin-bottom: 0;
}

.license-activation-section {
  margin-top: 0;
}

.license-activation-section :deep(.el-form-item) {
  margin-bottom: 6px !important;
}

.license-activation-section :deep(.el-button) {
  height: 28px !important;
  padding: 0 12px !important;
  font-size: 12px !important;
  line-height: 28px !important;
  border-radius: 4px !important;
}

.machine-code-section :deep(.el-input__wrapper) {
  padding: 0 8px !important;
}

.machine-code-section :deep(.el-input__inner) {
  height: 28px !important;
  line-height: 28px !important;
  font-size: 12px !important;
}

.machine-code-section :deep(.el-input-group__append .el-button) {
  height: 28px !important;
  padding: 0 10px !important;
  font-size: 12px !important;
  line-height: 28px !important;
}

.license-activation-section :deep(.el-input__wrapper) {
  padding: 0 8px !important;
}

.license-activation-section :deep(.el-input__inner) {
  height: 28px !important;
  line-height: 28px !important;
  font-size: 12px !important;
}

.trial-info {
  margin-bottom: 0;
}

.trial-info-content {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 2px 4px;
}

.trial-info-content :deep(.el-icon) {
  font-size: 14px !important;
}

.trial-text {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
}

.trial-countdown {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
}

.countdown-time {
  font-weight: 700;
  font-size: 13px;
  color: #facc15;
  font-variant-numeric: tabular-nums;
}

.countdown-warning {
  color: #ef4444;
  animation: blink 1s ease-in-out infinite;
}

@keyframes blink {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.trial-button-section {
  margin-top: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  padding: 0 !important;
}

.trial-button-section :deep(.el-button) {
  height: 26px !important;
  padding: 0 12px !important;
  font-size: 12px !important;
  line-height: 26px !important;
  width: 100% !important;
  margin: 0 !important;
  box-sizing: border-box !important;
  border-radius: 4px !important;
}

.trial-exhausted-section {
  margin-top: 0;
}

.trial-exhausted-hint {
  margin: 4px 0 0 0;
  font-size: 11px;
  color: #ef4444;
  line-height: 1.3;
}

/* ---------- 按钮图标颜色统一（教师端深色主题 - 蓝灰色调） ---------- */
/* 主按钮（激活许可证、进入系统）- 使用教师端亮蓝色 */
.license-activation :deep(.el-button--primary),
.license-activated :deep(.el-button--primary) {
  background: var(--oem-primary, #3B82F6) !important;
  border-color: var(--oem-primary, #3B82F6) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

.license-activation :deep(.el-button--primary:hover),
.license-activated :deep(.el-button--primary:hover) {
  background: #3db8e0 !important;
  border-color: #3db8e0 !important;
  color: var(--oem-app-bg, #05070C) !important;
}

.license-activation :deep(.el-button--primary:active),
.license-activated :deep(.el-button--primary:active) {
  background: #2ea7d0 !important;
  border-color: #2ea7d0 !important;
  color: var(--oem-app-bg, #05070C) !important;
}

/* 警告按钮（未注册试用30分钟）- 教师端工具栏风格 */
.license-activation :deep(.el-button--warning) {
  background: var(--oem-panel-bg-2, #0E1522) !important;
  border-color: var(--oem-border, #1B2432) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.license-activation :deep(.el-button--warning:hover) {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

/* 危险按钮（退出）- 教师端工具栏风格 */
.license-activation :deep(.el-button--danger) {
  background: var(--oem-panel-bg-2, #0E1522) !important;
  border-color: var(--oem-border, #1B2432) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.license-activation :deep(.el-button--danger:hover) {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

/* 链接按钮（已有正式许可证？立即激活） */
.license-activation :deep(.el-button--primary.is-link) {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

.license-activation :deep(.el-button--primary.is-link:hover) {
  color: #9aabc0 !important;
}

/* 复制按钮 */
.license-activation :deep(.el-input-group__append .el-button) {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.license-activation :deep(.el-input-group__append .el-button:hover) {
  background: var(--oem-text-dim, #7D8DA1) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

/* 按钮图标颜色 */
.license-activation :deep(.el-button .el-icon),
.license-activated :deep(.el-button .el-icon) {
  color: inherit !important;
}

/* Loading 图标颜色 - 教师端蓝灰色 */
.license-checking :deep(.el-icon.is-loading) {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

/* 警告图标颜色 */
.trial-info :deep(.el-icon) {
  color: #facc15 !important;
}

/* Alert 图标颜色 */
.trial-exhausted-section :deep(.el-alert .el-alert__icon) {
  color: #ef4444 !important;
}

/* ---------- 输入框样式统一 ---------- */
.license-activation :deep(.el-input__wrapper) {
  background: var(--oem-panel-bg, #0A0F18) !important;
  border-color: var(--oem-border, #1B2432) !important;
  box-shadow: none !important;
}

.license-activation :deep(.el-input__wrapper:hover) {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}

.license-activation :deep(.el-input__wrapper.is-focus) {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}

.license-activation :deep(.el-input__inner) {
  color: var(--oem-text, #D6DFE9) !important;
  background: transparent !important;
}

.license-activation :deep(.el-input__inner::placeholder) {
  color: #6E7681 !important;
}

.license-activation :deep(.el-input-group__append) {
  background: var(--oem-panel-bg, #0A0F18) !important;
  border-color: var(--oem-border, #1B2432) !important;
}

/* ---------- 表单标签颜色 ---------- */
.license-activation :deep(.el-form-item__label) {
  color: var(--oem-text, #D6DFE9) !important;
}

/* ---------- 结果图标颜色 ---------- */
.license-activated :deep(.el-result__icon) {
  color: #4ade80 !important;
}

.license-activated :deep(.el-result__title) {
  color: var(--oem-text, #D6DFE9) !important;
}

.license-activated :deep(.el-result__subtitle) {
  color: #C9D1D9 !important;
}

.activation-success {
  padding: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 1;
}

/* ---------- 启动检测过渡态（永久码不弹页，只短暂显示） ---------- */
.license-checking {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
}

.checking-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 28px 36px;
  background: var(--oem-panel-bg, #0A0F18);
  border-radius: 8px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
  color: #C9D1D9;
  font-size: 13px;
  border: 1px solid var(--oem-hover, #16202E);
}

.checking-card p {
  margin: 0;
}

/* ---------- 试用码：剩余试用天数倒计时 ---------- */
.trial-days-box {
  text-align: center;
  padding: 6px 0 2px;
}

.trial-days-label {
  font-size: 12px;
  color: #8B949E;
}

.trial-days-value {
  margin-top: 4px;
  font-size: 40px;
  line-height: 1.1;
  font-weight: 700;
  color: var(--oem-text-dim, #7D8DA1);
  font-variant-numeric: tabular-nums;
}

.trial-days-unit {
  margin-left: 4px;
  font-size: 15px;
  font-weight: 500;
}

.trial-days-warning {
  color: #ef4444;
}

.trial-expiry {
  margin-top: 6px;
  font-size: 12px;
  color: #8B949E;
}

.trial-enter-section {
  display: flex;
  flex-direction: column;
  gap: 4px;
  align-items: center;
}

.license-activated {
  background: transparent;
  border-radius: 8px;
  box-shadow: none;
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
    padding: 6px 12px;
  }

  .activation-header p {
    font-size: 11px;
  }

  .activation-content {
    padding: 6px 10px 8px 10px;
    gap: 4px;
  }

  .machine-code-section h3 {
    font-size: 13px;
  }
}

@media (max-width: 480px) {
  .license-activation,
  .license-activated {
    width: 100%;
    max-width: none;
    border-radius: 0;
  }
}
</style>

<style>
/* 非 scoped 样式：覆盖全局背景色 */
.teacher-window.license-pending {
  background: transparent !important;
}

.teacher-window.license-pending .main-content,
.teacher-window.license-pending .video-section {
  background: transparent !important;
}

html:has(.teacher-window.license-pending),
body:has(.teacher-window.license-pending),
#app:has(.teacher-window.license-pending) {
  background: transparent !important;
}

/* 授权页任何容器都不显示滚动条（内容区仍可用滚轮，但看不到滚动条） */
html:has(.teacher-window.license-pending),
body:has(.teacher-window.license-pending) {
  overflow: hidden !important;
}

.teacher-window.license-pending,
.teacher-window.license-pending * {
  scrollbar-width: none !important;
  -ms-overflow-style: none !important;
}

.teacher-window.license-pending::-webkit-scrollbar,
.teacher-window.license-pending ::-webkit-scrollbar {
  display: none !important;
  width: 0 !important;
  height: 0 !important;
}

.teacher-window.license-pending .license-guard {
  padding: 0;
  align-items: center;
}

/* 卡片尺寸用 min() 约束：视口小于 600x640 时（缩放/DPI/小窗）不再溢出被四边切掉 */
.teacher-window.license-pending .license-activation,
.teacher-window.license-pending .license-activated {
  width: min(600px, 100%);
  height: min(640px, 100%);
  min-height: 0;
  max-width: 100%;
  max-height: 100%;
  flex: 0 1 auto;
  box-sizing: border-box;
  border-radius: 8px;
  overflow: hidden;
  background: var(--oem-panel-bg, #0A0F18);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
  border: 1px solid var(--oem-hover, #16202E);
}

/* 内容区可滚动：内容（机器码+表单+试用信息+天数倒计时）超出卡片高度时
   走滚动而不是被 overflow:hidden 直接裁掉 */
.teacher-window.license-pending .license-activation .activation-content {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
}

/* ========== 按钮颜色统一（非 scoped，覆盖 Element Plus 默认样式） ========== */

/* 主按钮（激活许可证、进入系统）- 教师端亮蓝色 */
body .teacher-window.license-pending .license-activation .el-button--primary,
body .teacher-window.license-pending .license-activated .el-button--primary,
.license-activation .el-button--primary,
.license-activated .el-button--primary {
  background: var(--oem-primary, #3B82F6) !important;
  border-color: var(--oem-primary, #3B82F6) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

body .teacher-window.license-pending .license-activation .el-button--primary:hover,
body .teacher-window.license-pending .license-activated .el-button--primary:hover,
.license-activation .el-button--primary:hover,
.license-activated .el-button--primary:hover {
  background: #3db8e0 !important;
  border-color: #3db8e0 !important;
  color: var(--oem-app-bg, #05070C) !important;
}

body .teacher-window.license-pending .license-activation .el-button--primary:active,
body .teacher-window.license-pending .license-activated .el-button--primary:active,
.license-activation .el-button--primary:active,
.license-activated .el-button--primary:active {
  background: #2ea7d0 !important;
  border-color: #2ea7d0 !important;
  color: var(--oem-app-bg, #05070C) !important;
}

/* 警告按钮（未注册试用30分钟）- 教师端工具栏风格 */
body .teacher-window.license-pending .license-activation .el-button--warning,
.license-activation .el-button--warning {
  background: var(--oem-panel-bg-2, #0E1522) !important;
  border-color: var(--oem-border, #1B2432) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

body .teacher-window.license-pending .license-activation .el-button--warning:hover,
.license-activation .el-button--warning:hover {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

/* 危险按钮（退出）- 教师端工具栏风格 */
body .teacher-window.license-pending .license-activation .el-button--danger,
.license-activation .el-button--danger {
  background: var(--oem-panel-bg-2, #0E1522) !important;
  border-color: var(--oem-border, #1B2432) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

body .teacher-window.license-pending .license-activation .el-button--danger:hover,
.license-activation .el-button--danger:hover {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

/* 链接按钮（已有正式许可证？立即激活） */
body .teacher-window.license-pending .license-activation .el-button--primary.is-link,
.license-activation .el-button--primary.is-link {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

body .teacher-window.license-pending .license-activation .el-button--primary.is-link:hover,
.license-activation .el-button--primary.is-link:hover {
  color: #9aabc0 !important;
}

/* 复制按钮 */
body .teacher-window.license-pending .license-activation .el-input-group__append .el-button,
.license-activation .el-input-group__append .el-button {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

body .teacher-window.license-pending .license-activation .el-input-group__append .el-button:hover,
.license-activation .el-input-group__append .el-button:hover {
  background: var(--oem-text-dim, #7D8DA1) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

/* 按钮图标颜色继承按钮文字颜色 */
body .teacher-window.license-pending .license-activation .el-button .el-icon,
body .teacher-window.license-pending .license-activated .el-button .el-icon,
.license-activation .el-button .el-icon,
.license-activated .el-button .el-icon {
  color: inherit !important;
}

/* Loading 图标颜色 - 教师端蓝灰色 */
body .teacher-window.license-pending .license-checking .el-icon.is-loading,
.license-checking .el-icon.is-loading {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

/* 警告图标颜色 - 黄色 */
body .teacher-window.license-pending .license-activation .trial-info .el-icon,
.license-activation .trial-info .el-icon {
  color: #facc15 !important;
}

/* Alert 图标颜色 - 红色 */
body .teacher-window.license-pending .license-activation .trial-exhausted-section .el-alert .el-alert__icon,
.license-activation .trial-exhausted-section .el-alert .el-alert__icon {
  color: #ef4444 !important;
}

/* 输入框样式统一 */
body .teacher-window.license-pending .license-activation .el-input__wrapper,
.license-activation .el-input__wrapper {
  background: var(--oem-panel-bg, #0A0F18) !important;
  border-color: var(--oem-border, #1B2432) !important;
  box-shadow: none !important;
}

body .teacher-window.license-pending .license-activation .el-input__wrapper:hover,
.license-activation .el-input__wrapper:hover {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}

body .teacher-window.license-pending .license-activation .el-input__wrapper.is-focus,
.license-activation .el-input__wrapper.is-focus {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}

body .teacher-window.license-pending .license-activation .el-input__inner,
.license-activation .el-input__inner {
  color: var(--oem-text, #D6DFE9) !important;
  background: transparent !important;
}

body .teacher-window.license-pending .license-activation .el-input__inner::placeholder,
.license-activation .el-input__inner::placeholder {
  color: #6E7681 !important;
}

body .teacher-window.license-pending .license-activation .el-input-group__append,
.license-activation .el-input-group__append {
  background: var(--oem-panel-bg, #0A0F18) !important;
  border-color: var(--oem-border, #1B2432) !important;
}

/* 表单标签颜色 */
body .teacher-window.license-pending .license-activation .el-form-item__label,
.license-activation .el-form-item__label {
  color: var(--oem-text, #D6DFE9) !important;
}

/* 结果图标颜色 */
body .teacher-window.license-pending .license-activated .el-result__icon,
.license-activated .el-result__icon {
  color: #4ade80 !important;
}

body .teacher-window.license-pending .license-activated .el-result__title,
.license-activated .el-result__title {
  color: var(--oem-text, #D6DFE9) !important;
}

body .teacher-window.license-pending .license-activated .el-result__subtitle,
.license-activated .el-result__subtitle {
  color: #C9D1D9 !important;
}

/* 试用版文字颜色 */
body .teacher-window.license-pending .license-activation .trial-title,
.license-activation .trial-title {
  color: var(--oem-text, #D6DFE9) !important;
}

body .teacher-window.license-pending .license-activation .trial-text,
.license-activation .trial-text {
  color: #C9D1D9 !important;
}

/* 试用时间倒计时颜色 - 黄色 */
body .teacher-window.license-pending .license-activation .countdown-time,
.license-activation .countdown-time {
  color: #facc15 !important;
}

body .teacher-window.license-pending .license-activation .countdown-warning,
.license-activation .countdown-warning {
  color: #ef4444 !important;
}

/* Alert 组件样式 */
body .teacher-window.license-pending .license-activation .el-alert--error,
.license-activation .el-alert--error {
  background: rgba(239, 68, 68, 0.1) !important;
  border-color: rgba(239, 68, 68, 0.2) !important;
}

body .teacher-window.license-pending .license-activation .el-alert--error .el-alert__title,
.license-activation .el-alert--error .el-alert__title {
  color: #ef4444 !important;
}

/* Match the teacher window's blue-gray palette without changing status colors. */
.teacher-window.license-pending .license-activation,
.teacher-window.license-pending .license-activated {
  --el-color-primary: var(--oem-primary, #3B82F6) !important;
  --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1) !important;
  --el-color-primary-light-5: #9aabc0 !important;
  --el-color-primary-light-7: #bdc8d6 !important;
  --el-color-primary-light-9: #e8edf2 !important;
  --el-color-primary-dark-2: #31465f !important;
}

.teacher-window.license-pending .activation-header {
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-hover, #16202E);
}

.teacher-window.license-pending .activation-header p {
  color: #C9D1D9;
}

.teacher-window.license-pending .trial-days-value,
.teacher-window.license-pending .license-checking .el-icon.is-loading {
  color: var(--oem-text-dim, #7D8DA1);
}

.teacher-window.license-pending .license-activation .el-button--primary,
.teacher-window.license-pending .license-activated .el-button--primary {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.teacher-window.license-pending .license-activation .el-button--primary:hover,
.teacher-window.license-pending .license-activated .el-button--primary:hover {
  background: var(--oem-text-dim, #7D8DA1) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

.teacher-window.license-pending .license-activation .el-button--primary:active,
.teacher-window.license-pending .license-activated .el-button--primary:active {
  background: var(--oem-panel-bg, #0A0F18) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.teacher-window.license-pending .license-activation .el-button--primary.is-link {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

.teacher-window.license-pending .license-activation .el-button--primary.is-link:hover {
  color: #9aabc0 !important;
}

.teacher-window.license-pending .license-activation .el-input-group__append .el-button {
  background: var(--oem-hover, #16202E) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-text, #D6DFE9) !important;
}

.teacher-window.license-pending .license-activation .el-input-group__append .el-button:hover {
  background: var(--oem-text-dim, #7D8DA1) !important;
  border-color: var(--oem-text-dim, #7D8DA1) !important;
  color: var(--oem-app-bg, #05070C) !important;
}

.teacher-window.license-pending .license-activation .el-input__wrapper:hover,
.teacher-window.license-pending .license-activation .el-input__wrapper.is-focus {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}

.teacher-window.license-pending .license-activation .el-input-group__append {
  border-color: var(--oem-text-dim, #7D8DA1) !important;
}
</style>
