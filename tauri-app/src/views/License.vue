<template>
  <div class="license-management">
    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="title">
        LicenseService 控制台
      </div>
      <div class="window-controls">
        <button
          class="control-btn"
          @click="minimize"
        >
          －
        </button>
        <button
          class="control-btn"
          @click="maximize"
        >
          □
        </button>
        <button
          class="control-btn close"
          @click="closeWindow"
        >
          ×
        </button>
      </div>
    </div>

    <!-- 主体：左右分栏布局 -->
    <div class="main-content">
      <!-- 左侧：查询 + 签发记录 -->
      <div class="left-panel">
        <!-- 查询签发记录 -->
        <div class="panel-card">
          <div class="panel-title">
            签发记录
          </div>
          <div class="query-form">
            <div class="query-row">
              <div class="query-item query-item-wide">
                <label>关键字</label>
                <input
                  v-model="queryForm.keyword"
                  class="query-input"
                  placeholder="机器码 / 授权码 / 学校 / 备注"
                  @keyup.enter="runQuery"
                >
              </div>
              <div class="query-item">
                <label>类型</label>
                <select
                  v-model="queryForm.type"
                  class="query-select"
                >
                  <option value="">
                    全部
                  </option>
                  <option value="permanent">
                    永久
                  </option>
                  <option value="temporary">
                    临时
                  </option>
                  <option value="trial">
                    试用
                  </option>
                </select>
              </div>
              <div class="query-item">
                <label>动作</label>
                <select
                  v-model="queryForm.action"
                  class="query-select"
                >
                  <option value="">
                    全部
                  </option>
                  <option value="issue">
                    签发
                  </option>
                  <option value="bind">
                    绑定
                  </option>
                  <option value="activate">
                    激活
                  </option>
                </select>
              </div>
              <div class="query-item">
                <label>产品</label>
                <select
                  v-model="queryForm.product"
                  class="query-select"
                >
                  <option value="">
                    全部
                  </option>
                  <option value="teacher">
                    教师端
                  </option>
                  <option value="vms">
                    视频管理系统
                  </option>
                  <option value="none">
                    通用
                  </option>
                </select>
              </div>
              <div class="query-item query-actions">
                <button
                  class="btn-query"
                  :disabled="recordsLoading"
                  @click="loadRecords"
                >
                  {{ recordsLoading ? '加载中...' : '查询' }}
                </button>
              </div>
            </div>
            <!-- 分页 -->
            <div class="pagination">
              <button
                class="btn-page"
                :disabled="currentPage <= 1"
                @click="currentPage--"
              >
                上一页
              </button>
              <span class="page-info">第 {{ currentPage }} 页 / 共 {{ filteredRecords.length }} 条</span>
              <button
                class="btn-page"
                :disabled="currentPage >= totalPages"
                @click="currentPage++"
              >
                下一页
              </button>
            </div>
          </div>
        </div>

        <!-- 签发记录表格 -->
        <div class="panel-card table-card">
          <table class="data-table">
            <thead>
              <tr>
                <th>时间</th>
                <th>激活时间</th>
                <th>动作</th>
                <th>类型</th>
                <th>产品</th>
                <th>到期</th>
                <th>目标机器码</th>
                <th>MAC地址</th>
                <th>学校</th>
                <th>授权码</th>
                <th>密钥</th>
                <th>结果</th>
                <th>操作</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="item in paginatedRecords"
                :key="item.id"
              >
                <td>{{ formatTime(item.time) }}</td>
                <td>{{ item.activatedAt ? formatTime(item.activatedAt) : '-' }}</td>
                <td>
                  <span
                    class="action-tag"
                    :class="`action-${item.action}`"
                  >
                    {{ actionText(item.action) }}
                  </span>
                </td>
                <td>{{ typeText(item.licenseType) }}</td>
                <td>{{ productText(item.product) }}</td>
                <td>{{ item.licenseType === 'permanent'
                    ? '永久'
                    : (item.expiryDate ? formatTime(item.expiryDate) : '-')
                  }}</td>
                <td class="code-cell">
                  {{ item.machineId || (item.action === 'issue' ? '未绑定' : '-') }}
                </td>
                <td class="code-cell">
                  {{ item.macAddress || '-' }}
                </td>
                <td>{{ item.school || '-' }}</td>
                <td
                  class="code-cell code-ellipsis"
                  :title="item.code || item.codePrefix"
                >
                  {{ shortCode(item) }}
                </td>
                <td>{{ item.keyId || '-' }}</td>
                <td>
                  <span
                    class="status-tag"
                    :class="`tag-${item.result}`"
                  >{{ resultText(item.result) }}</span>
                </td>
                <td>
                  <div class="row-actions">
                    <button
                      class="btn-edit"
                      :disabled="!item.code"
                      :title="item.code ? '复制完整授权码' : '仅存有码前缀，无法复制'"
                      @click="copyRecordCode(item)"
                    >
                      复制
                    </button>
                    <button
                      class="btn-edit"
                      :disabled="!item.code"
                      :title="item.code ? '导出离线激活文件' : '仅存有码前缀，无法导出'"
                      @click="exportRecordLic(item)"
                    >
                      导出
                    </button>
                    <button
                      class="btn-edit"
                      title="编辑学校名称/备注"
                      @click="openEdit(item)"
                    >
                      编辑
                    </button>
                    <button
                      class="btn-edit btn-delete"
                      title="删除该签发记录"
                      @click="deleteRecord(item)"
                    >
                      删除
                    </button>
                  </div>
                </td>
              </tr>
              <tr v-if="recordsError">
                <td
                  colspan="13"
                  class="empty-row"
                >
                  {{ recordsError }}
                </td>
              </tr>
              <tr v-else-if="filteredRecords.length === 0">
                <td
                  colspan="13"
                  class="empty-row"
                >
                  {{ recordsLoading ? '加载中...' : '暂无签发记录，点击右侧「创建授权」签发第一张授权码' }}
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <!-- 右侧：新增授权面板 -->
      <div class="right-panel">
        <div class="panel-card">
          <div class="panel-title">
            新增授权
          </div>
          <div class="form-panel">
            <div class="form-row">
              <label class="form-label">授权类型</label>
              <select
                v-model="issueForm.licenseType"
                class="form-input"
              >
                <option value="permanent">
                  永久（无到期时间）
                </option>
                <option value="temporary">
                  临时
                </option>
                <option value="trial">
                  试用
                </option>
              </select>
            </div>
            <div class="form-row">
              <label class="form-label">适用产品</label>
              <select
                v-model="issueForm.product"
                class="form-input"
              >
                <option value="teacher">
                  教师端
                </option>
                <option value="vms">
                  视频管理系统
                </option>
                <option value="">
                  通用（不限产品）
                </option>
              </select>
            </div>
            <div class="form-row">
              <label class="form-label">生成数量</label>
              <input
                v-model.number="issueForm.count"
                type="number"
                min="1"
                max="100"
                class="form-input"
                placeholder="默认 1 张，最多 100 张"
              >
            </div>
            <div class="form-row">
              <label class="form-label">到期时间</label>
              <input
                v-model="issueForm.expiryDate"
                type="datetime-local"
                class="form-input"
                :disabled="isPermanent"
              >
            </div>
            <div class="form-row">
              <label class="form-label">学校名称</label>
              <input
                v-model="issueForm.schoolName"
                class="form-input"
                placeholder="选填，记录在签发记录中"
              >
            </div>
            <div class="form-row">
              <label class="form-label">接收容量</label>
              <input
                v-model="issueForm.receiverCap"
                class="form-input"
                placeholder="选填"
              >
            </div>
            <div class="form-row">
              <label class="form-label">主控容量</label>
              <input
                v-model="issueForm.masterCap"
                class="form-input"
                placeholder="选填"
              >
            </div>
            <div class="form-row">
              <label class="form-label">备注</label>
              <input
                v-model="issueForm.remark"
                class="form-input"
                placeholder="选填，记录在签发记录中"
              >
            </div>
            <div class="form-row">
              <label class="form-label">目标机器码</label>
              <input
                v-model="issueForm.machineId"
                class="form-input"
                placeholder="选填：留空即未绑定码"
              >
              <button
                class="btn-mini"
                type="button"
                @click="issueForm.machineId = machineCode"
              >
                本机
              </button>
            </div>
            <div class="form-row">
              <label class="form-label">密钥ID</label>
              <input
                v-model="issueForm.keyId"
                class="form-input"
                placeholder="密钥ID"
              >
            </div>
            <p class="form-hint">
              💡 机器码留空即可批量生成；目标机联网激活时自动绑定到该机器，绑定结果回传到左侧签发记录
            </p>
            <div class="form-actions">
              <button
                class="btn-create"
                :disabled="issuing"
                @click="issueSignedCode"
              >
                {{ issuing ? '创建中...' : `创建授权 × ${issueForm.count || 1}` }}
              </button>
            </div>
            <!-- 已签发结果 -->
            <div
              v-if="issuedCodes.length"
              class="issued-result"
            >
              <p>已签发 {{ issuedCodes.length }} 张授权码：</p>
              <textarea
                readonly
                rows="6"
                class="code-textarea"
                :value="issuedCodes.join('\n')"
              />
              <div class="issued-actions">
                <button
                  class="btn-copy"
                  @click="copyIssuedCodes"
                >
                  复制全部
                </button>
                <button
                  class="btn-copy"
                  @click="exportLicFiles"
                >
                  导出离线激活文件(.lic)
                </button>
              </div>
              <p class="lic-hint">
                💡 导出的 .lic 文件可在目标机教师端「导入授权文件」处离线激活
              </p>
            </div>
          </div>
        </div>

        <!-- 离线授权工具 -->
        <div class="panel-card">
          <div class="panel-title">
            离线授权（绑定机器）
          </div>
          <div class="form-panel">
            <div class="form-row">
              <label class="form-label">目标机器码</label>
              <input
                v-model="offlineMachineId"
                class="form-input"
                placeholder="粘贴目标机教师端显示的机器码"
              >
            </div>
            <div class="form-row">
              <label class="form-label">授权类型</label>
              <select
                v-model="offlineLicenseType"
                class="form-input"
              >
                <option value="temporary">
                  临时
                </option>
                <option value="trial">
                  试用
                </option>
                <option value="permanent">
                  永久（无到期时间）
                </option>
              </select>
            </div>
            <div class="form-row">
              <label class="form-label">有效期(天)</label>
              <input
                v-model.number="offlineExpiryDays"
                type="number"
                class="form-input"
                placeholder="365"
                :disabled="offlineIsPermanent"
              >
            </div>
            <p class="form-hint">
              💡 签发绑定目标机器的授权码并导出 .lic 文件。该 .lic 仅在指定机器上可激活，其他电脑无法使用
            </p>
            <div class="form-actions">
              <button
                class="btn-create"
                :disabled="!offlineMachineId.trim() || offlineIssuing"
                @click="issueOfflineLic"
              >
                {{ offlineIssuing ? '签发中...' : '签发并导出 .lic' }}
              </button>
            </div>
          </div>
        </div>

        <!-- 当前机器信息 -->
        <div class="panel-card">
          <div class="panel-title">
            本机信息
          </div>
          <div class="machine-info">
            <div class="info-row">
              <span class="info-label">机器码</span>
              <code class="info-value">{{ machineCode || '加载中...' }}</code>
              <button
                class="btn-copy-small"
                @click="copyMachineCode"
              >
                复制
              </button>
            </div>
            <p class="info-hint">
              💡 机器码用于签发授权时绑定目标设备
            </p>
          </div>
        </div>

        <!-- 许可证服务器状态 -->
        <div class="panel-card">
          <div class="panel-title">
            许可证服务器
          </div>
          <div class="server-info">
            <div class="server-row">
              <span
                class="status-dot"
                :class="serverStatusClass"
              />
              <span class="status-text">{{ serverStatusText }}</span>
            </div>
            <div class="server-input-row">
              <input
                v-model="serverAddress"
                class="server-input"
                placeholder="服务器地址（如 http://localhost:8083）"
                @change="checkLicenseServer"
                @keyup.enter="checkLicenseServer"
              >
              <button
                class="btn-refresh"
                @click="checkLicenseServer"
              >
                刷新
              </button>
            </div>
            <p class="server-hint">
              💡 签发与记录查询均需该服务器在线（默认 http://localhost:8083）
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- 编辑签发记录（目标机注册后补充学校名称等业务信息） -->
    <div
      v-if="editingRecord"
      class="modal-mask"
      @click.self="closeEdit"
    >
      <div class="modal-card">
        <div class="panel-title">
          编辑签发记录
        </div>
        <div class="form-panel">
          <p class="modal-meta">
            {{ formatTime(editingRecord.time) }} · {{ actionText(editingRecord.action) }}
            <span
              class="code-cell"
              :title="editingRecord.code || editingRecord.codePrefix"
            >{{ shortCode(editingRecord) }}</span>
          </p>
          <div class="form-row">
            <label class="form-label">学校名称</label>
            <input
              v-model="editForm.school"
              class="form-input"
              placeholder="目标机注册后填写学校名称"
              @keyup.enter="saveEdit"
            >
          </div>
          <div class="form-row">
            <label class="form-label">备注</label>
            <input
              v-model="editForm.remark"
              class="form-input"
              placeholder="选填"
              @keyup.enter="saveEdit"
            >
          </div>
          <p class="form-hint">
            💡 仅更新签发记录中的业务信息，不影响授权码本身与签名
          </p>
          <div class="form-actions modal-actions">
            <button
              class="btn-mini"
              type="button"
              @click="closeEdit"
            >
              取消
            </button>
            <button
              class="btn-save"
              :disabled="editSaving"
              @click="saveEdit"
            >
              {{ editSaving ? '保存中...' : '保存' }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed, watch } from 'vue'
import { minimizeWindow, maximizeWindow, closeApp } from '../utils/tauri-api.js'

// 查询表单（作用于签发记录，本地过滤）
const queryForm = ref({
  keyword: '',
  type: '',
  action: '',
  product: ''
})

// 分页
const currentPage = ref(1)
const pageSize = 10

// 机器码
const machineCode = ref('')

// 服务器状态
const licenseServerStatus = ref('unconfigured')
// 许可证服务器默认地址（license-final-server.js 默认监听 8083，从统一配置读取）
const DEFAULT_AUTH_SERVER_URL = 'http://127.0.0.1:8083'
const SERVER_ADDR_STORAGE_KEY = 'license.serverAddress'
const serverAddress = ref(localStorage.getItem(SERVER_ADDR_STORAGE_KEY) ?? DEFAULT_AUTH_SERVER_URL)

function persistServerAddress() {
  localStorage.setItem(SERVER_ADDR_STORAGE_KEY, serverAddress.value.trim())
}

const serverStatusClass = computed(() => {
  return {
    unconfigured: 'dot-unconfigured',
    online: 'dot-online',
    offline: 'dot-offline'
  }[licenseServerStatus.value] || 'dot-offline'
})

const serverStatusText = computed(() => {
  return {
    unconfigured: '未配置',
    online: '在线',
    offline: '离线'
  }[licenseServerStatus.value] || '未知'
})

// 签发记录（来自许可证服务器的审计日志）
const recordList = ref([])
const recordsLoading = ref(false)
const recordsError = ref('')

// 签发授权
const issuing = ref(false)
const issuedCodes = ref([])
// 长签名码（导出 .lic 用），与 issuedCodes（展示用 SN）分离
const issuedFullCodes = ref([])
const isPermanent = computed(() => issueForm.value.licenseType === 'permanent')
const issueForm = ref({
  licenseType: 'permanent',
  // 适用产品：写入签名 payload；留空即通用码
  product: 'teacher',
  count: 1,
  expiryDate: '',
  maxDevices: 1,
  machineId: '',
  keyId: 'v1',
  receiverCap: '',
  masterCap: '',
  schoolName: '',
  remark: ''
})

// 过滤 + 分页计算
const filteredRecords = computed(() => {
  const kw = queryForm.value.keyword.trim().toLowerCase()
  const { type, action, product } = queryForm.value
  return recordList.value.filter(r => {
    if (type && r.licenseType !== type) {return false}
    if (action && r.action !== action) {return false}
    if (product) {
      // 'none' 表示通用码（审计里没有 product 字段）
      const rp = r.product || ''
      if (product === 'none' ? rp !== '' : rp !== product) {return false}
    }
    if (kw) {
      const haystack = [r.machineId, r.code, r.codePrefix, r.school, r.remark, r.keyId, productText(r.product)]
        .filter(Boolean).join(' ').toLowerCase()
      if (!haystack.includes(kw)) {return false}
    }
    return true
  })
})

const totalPages = computed(() => Math.max(1, Math.ceil(filteredRecords.value.length / pageSize)))
const paginatedRecords = computed(() => {
  const start = (currentPage.value - 1) * pageSize
  return filteredRecords.value.slice(start, start + pageSize)
})

// 过滤条件变化时回到第一页
watch(queryForm, () => { currentPage.value = 1 }, { deep: true })

// 窗口控制
const minimize = () => minimizeWindow()
const maximize = () => maximizeWindow()
const closeWindow = () => closeApp()

onMounted(async () => {
  // 授权端后端固定监听 127.0.0.1:8083，不从 networkConfig 读取（避免读到教师端网络配置）
  const saved = localStorage.getItem(SERVER_ADDR_STORAGE_KEY)
  if (!saved || !saved.includes('8083')) {
    serverAddress.value = DEFAULT_AUTH_SERVER_URL
    persistServerAddress()
  }
  await loadMachineCode()
  await checkLicenseServer()
  await loadRecords()
})

async function loadMachineCode() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      machineCode.value = await invoke('get_machine_code')
    } else {
      machineCode.value = '（请在桌面应用中查看机器码）'
    }
  } catch (error) {
    console.error('Failed to load machine code:', error)
  }
}

async function checkLicenseServer() {
  const addr = serverAddress.value.trim().replace(/\/+$/, '')
  serverAddress.value = addr
  persistServerAddress()
  if (!addr) {
    licenseServerStatus.value = 'unconfigured'
    return
  }
  try {
    const response = await fetch(`${addr}/health`)
    licenseServerStatus.value = response.ok ? 'online' : 'offline'
  } catch {
    licenseServerStatus.value = 'offline'
  }
}

function copyMachineCode() {
  navigator.clipboard.writeText(machineCode.value)
}

function formatTime(dateStr) {
  if (!dateStr) {return '-'}
  const d = new Date(dateStr)
  if (isNaN(d.getTime())) {return dateStr}
  return d.toLocaleString('zh-CN', { hour12: false })
}

// ==================== 签发记录 ====================

// 服务端审计记录有两套字段名：签发记录（issue）与激活记录（activate），统一成一种结构
function normalizeRecord(r) {
  return {
    id: r.id,
    time: r.timestamp || r.activatedAt || '',
    action: ['issue', 'bind'].includes(r.action) ? r.action : 'activate',
    licenseType: r.license_type || '',
    product: r.product || '',
    expiryDate: r.expiry_date || '',
    machineId: r.target_machine_id || r.machineCode || '',
    macAddress: r.mac_address || r.macAddress || '',
    sn: r.sn || '',
    school: r.school_name || '',
    remark: r.remark || '',
    code: r.code || r.registrationCode || '',
    codePrefix: r.code_prefix || '',
    keyId: r.key_id || '',
    result: r.result || 'success'
  }
}

async function loadRecords() {
  recordsError.value = ''
  const base = serverAddress.value.trim().replace(/\/+$/, '')
  if (!base) {
    recordList.value = []
    recordsError.value = '未配置许可证服务器地址，无法加载签发记录'
    return
  }

  recordsLoading.value = true
  try {
    const response = await fetch(`${base}/api/admin/activations?page=1&limit=500`)
    const contentType = response.headers.get('content-type') || ''
    if (!contentType.includes('application/json')) {
      throw new Error(`HTTP ${response.status}（非 JSON 响应）`)
    }
    const data = await response.json()
    if (!data.success) {throw new Error(data.message || '服务端返回失败')}
    // 构建激活时间映射：sn/code → 激活时间（activate/bind 记录的 timestamp）
    const activateMap = new Map()
    for (const r of (data.data || [])) {
      if (r.action === 'activate' || r.action === 'bind') {
        if (r.sn) {activateMap.set(`sn:${r.sn}`, r.timestamp)}
        if (r.code) {activateMap.set(`code:${r.code}`, r.timestamp)}
      }
    }
    recordList.value = (data.data || []).map(r => {
      const rec = normalizeRecord(r)
      rec.activatedAt = (rec.sn && activateMap.get(`sn:${rec.sn}`))
        || (rec.code && activateMap.get(`code:${rec.code}`))
        || ''
      return rec
    })
    currentPage.value = 1
  } catch (error) {
    recordList.value = []
    recordsError.value = `加载签发记录失败：${error.message}`
  } finally {
    recordsLoading.value = false
  }
}

function runQuery() {
  currentPage.value = 1
}

const actionText = a => ({ issue: '签发', bind: '绑定' }[a] || '激活')

// 产品分类（审计里 product 缺省即通用码）
const productText = p => ({ teacher: '教师端', vms: '视频管理' }[p] || '通用')
const typeText = t => ({ permanent: '永久', temporary: '临时', trial: '试用' }[t] || '-')
const resultText = r => ({ success: '成功', failed: '失败', expired: '已过期' }[r] || r || '-')

function shortCode(item) {
  // 优先显示 SN（16 位短码），无 SN 回退到长码截断
  if (item.sn) {return item.sn}
  const code = item.code || item.codePrefix
  if (!code) {return '-'}
  return code.length > 28 ? `${code.slice(0, 28)}…` : code
}

async function copyRecordCode(item) {
  if (!item.code) {
    alert('该记录只保存了码前缀，无法复制完整授权码')
    return
  }
  await navigator.clipboard.writeText(item.code)
  alert('已复制授权码')
}

// ==================== 编辑记录（目标机注册后补充学校名称） ====================
const editingRecord = ref(null)
const editSaving = ref(false)
const editForm = ref({ school: '', remark: '' })

function openEdit(item) {
  editingRecord.value = item
  editForm.value = { school: item.school || '', remark: item.remark || '' }
}

function closeEdit() {
  editingRecord.value = null
}

async function saveEdit() {
  const record = editingRecord.value
  if (!record) {return}
  const base = serverAddress.value.trim().replace(/\/+$/, '')
  if (!base) {
    alert('保存失败: 未配置许可证服务器地址，请先在右下角"许可证服务器"中填写')
    return
  }
  editSaving.value = true
  try {
    const response = await fetch(`${base}/api/admin/activation-update`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        id: record.id,
        school_name: editForm.value.school,
        remark: editForm.value.remark
      })
    })
    const contentType = response.headers.get('content-type') || ''
    if (!contentType.includes('application/json')) {throw new Error(`HTTP ${response.status}（非 JSON 响应）`)}
    const result = await response.json()
    if (!response.ok || !result.success) {throw new Error(result.message || '服务端返回失败')}

    const school = editForm.value.school.trim()
    const remark = editForm.value.remark.trim()
    const target = recordList.value.find(r => r.id === record.id)
    if (target) {
      target.school = school
      target.remark = remark
    }
    closeEdit()
  } catch (error) {
    alert(`保存失败：${error.message}`)
  } finally {
    editSaving.value = false
  }
}

async function deleteRecord(item) {
  const desc = [
    formatTime(item.time),
    actionText(item.action),
    typeText(item.licenseType),
    item.school || '',
    item.machineId ? `机器码:${item.machineId.slice(0, 16)}…` : '',
    item.sn ? `SN:${item.sn}` : ''
  ].filter(Boolean).join(' · ')
  if (!confirm(`确定删除该签发记录？\n\n${desc}\n\n删除后该授权码(SN)将被释放，可重新签发。此操作不可撤销。`)) {return}
  const base = serverAddress.value.trim().replace(/\/+$/, '')
  if (!base) {
    alert('删除失败: 未配置许可证服务器地址')
    return
  }
  try {
    const response = await fetch(`${base}/api/admin/activation-delete`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: item.id })
    })
    const contentType = response.headers.get('content-type') || ''
    if (!contentType.includes('application/json')) {throw new Error(`HTTP ${response.status}（非 JSON 响应）`)}
    const result = await response.json()
    if (!response.ok || !result.success) {throw new Error(result.message || '服务端返回失败')}
    await loadRecords()
  } catch (error) {
    alert(`删除失败：${error.message}`)
  }
}

// 服务端错误码 → 中文提示
function issueErrorText(code) {
  if (!code) {return ''}
  const map = {
    INVALID_LICENSE_TYPE: '授权类型无效',
    INVALID_EXPIRY_DATE: '到期时间格式无效',
    PERMANENT_NO_EXPIRY: '永久授权不能设置到期时间',
    EXPIRY_IN_PAST: '到期时间不能早于当前时间',
    LICENSE_PRIVATE_KEY_MISSING: '服务端缺少该密钥ID对应的私钥',
    LICENSE_PRIVATE_KEY_INVALID: '服务端私钥无效'
  }
  return map[code] || code
}

async function copyIssuedCodes() {
  if (!issuedCodes.value.length) {return}
  await navigator.clipboard.writeText(issuedCodes.value.join('\n'))
  alert(`已复制 ${issuedCodes.value.length} 张授权码`)
}

async function exportLicFiles() {
  if (!issuedFullCodes.value.length) {return}
  for (const code of issuedFullCodes.value) {
    await downloadLicFile(code)
  }
}

async function downloadLicFile(code) {
  const codeBytes = new TextEncoder().encode(code)
  const encrypted = new Uint8Array(4 + codeBytes.length)
  encrypted[0] = 0x54; encrypted[1] = 0x4C; encrypted[2] = 0x46; encrypted[3] = 0x31
  for (let i = 0; i < codeBytes.length; i++) {encrypted[4 + i] = codeBytes[i] ^ 0xA5}
  const defaultName = `license_${code.slice(0, 8)}.lic`
  if (window.__TAURI__) {
    const { save } = await import('@tauri-apps/plugin-dialog')
    const { writeFile } = await import('@tauri-apps/plugin-fs')
    const filePath = await save({ defaultPath: defaultName, filters: [{ name: 'License', extensions: ['lic'] }] })
    if (!filePath) {return}
    await writeFile(filePath, encrypted)
  } else {
    const blob = new Blob([encrypted], { type: 'application/octet-stream' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = defaultName
    document.body.appendChild(a)
    a.click()
    document.body.removeChild(a)
    URL.revokeObjectURL(url)
  }
}

const offlineMachineId = ref('')
const offlineLicenseType = ref('temporary')
const offlineExpiryDays = ref(365)
const offlineIssuing = ref(false)
const offlineIsPermanent = computed(() => offlineLicenseType.value === 'permanent')

async function issueOfflineLic() {
  const machineId = offlineMachineId.value.trim()
  if (!machineId) {return}
  const base = serverAddress.value.trim().replace(/\/+$/, '')
  if (!base) {
    alert('请先配置许可证服务器地址')
    return
  }
  offlineIssuing.value = true
  try {
    const expiryDate = new Date()
    expiryDate.setDate(expiryDate.getDate() + (offlineExpiryDays.value || 365))
    const body = {
      license_type: offlineLicenseType.value,
      max_devices: 1,
      machine_id: machineId,
      count: 1,
      product: 'teacher'
    }
    if (!offlineIsPermanent.value) {
      body.expiry_date = expiryDate.toISOString().slice(0, 10)
    }
    const resp = await fetch(`${base}/api/admin/issue-signed`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body)
    })
    const data = await resp.json()
    if (!data.success || !data.codes?.length) {
      alert('签发失败: ' + (data.error || data.message || '未知错误'))
      return
    }
    const code = data.codes[0].code
    const sn = data.codes[0].sn || ''
    await downloadLicFile(code)
    alert(`✅ 签发成功并导出 .lic 文件\n\n授权码(SN): ${sn}\n该授权已绑定机器码: ${machineId.slice(0, 16)}...\n仅该机器可激活，其他电脑无法使用`)
  } catch (e) {
    alert('签发失败: ' + (e?.message || e))
  } finally {
    offlineIssuing.value = false
  }
}

async function exportRecordLic(item) {
  if (!item.code) {
    alert('该记录只保存了码前缀，无法导出')
    return
  }
  await downloadLicFile(item.code)
}

async function issueSignedCode() {
  const base = serverAddress.value.trim().replace(/\/+$/, '')
  if (!base) {
    alert('签发失败: 未配置许可证服务器地址，请先在右下角"许可证服务器"中填写（如 http://localhost:8083）')
    return
  }
  if (!isPermanent.value && !issueForm.value.expiryDate) {
    alert('签发失败: 临时/试用授权必须选择到期时间')
    return
  }
  const count = Math.min(Math.max(parseInt(issueForm.value.count, 10) || 1, 1), 100)
  issueForm.value.count = count

  issuing.value = true
  try {
    const response = await fetch(`${base}/api/admin/issue-signed`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        license_type: issueForm.value.licenseType,
        // 产品分类：进签名 payload，客户端激活时按此隔离（留空即通用码）
        product: issueForm.value.product,
        expiry_date: isPermanent.value ? null : issueForm.value.expiryDate,
        max_devices: issueForm.value.maxDevices,
        machine_id: issueForm.value.machineId.trim(),
        key_id: issueForm.value.keyId,
        count,
        // 附加业务信息：仅写入签发审计记录，不参与签名 payload
        school_name: issueForm.value.schoolName,
        remark: issueForm.value.remark,
        receiver_cap: issueForm.value.receiverCap,
        master_cap: issueForm.value.masterCap
      })
    })

    const contentType = response.headers.get('content-type') || ''
    if (!contentType.includes('application/json')) {
      const text = await response.text()
      console.error('非 JSON 响应:', response.status, text)
      alert(`签发失败: 服务器返回 HTTP ${response.status}（非 JSON）\n地址: ${base}\n请确认填写的是许可证服务器地址（默认 http://localhost:8083），而不是本页面的开发服务器。`)
      licenseServerStatus.value = 'offline'
      return
    }

    const result = await response.json()
    if (response.ok && result.success) {
      // 展示用 SN（16 位短码），导出 .lic 用长签名码
      const snList = Array.isArray(result.codes) && result.codes.length
        ? result.codes.map(c => c.sn || c.code)
        : (result.sn ? [result.sn] : (result.code ? [result.code] : []))
      const fullList = Array.isArray(result.codes) && result.codes.length
        ? result.codes.map(c => c.code)
        : (result.code ? [result.code] : [])
      issuedCodes.value = snList
      issuedFullCodes.value = fullList
      await loadRecords()
    } else {
      alert('签发失败: ' + (issueErrorText(result.error) || `HTTP ${response.status}`))
    }
  } catch (error) {
    alert(`签发失败: ${error}\n地址: ${base}\n请确认许可证服务器已启动（默认 http://localhost:8083）。`)
    licenseServerStatus.value = 'offline'
  } finally {
    issuing.value = false
  }
}

</script>

<style lang="scss" scoped>
$bg-deep: var(--oem-app-bg, #05070C);
$bg-mid: var(--oem-panel-bg, #0A0F18);
$bg-elevated: var(--oem-panel-bg-2, #0E1522);
$bg-hover: var(--oem-border, #1B2432);
$accent: var(--oem-primary, #3B82F6);
$text-primary: var(--oem-text, #D6DFE9);
$text-regular: #C9D1D9;
$text-secondary: #8B949E;
$text-muted: #6E7681;
$border-default: var(--oem-border, #1B2432);
$border-light: #21262D;
$success: #4ade80;
$warning: #facc15;
$danger: #ef4444;
$radius-card: 4px;
$radius-btn: 3px;

.license-management {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: $bg-deep;
  color: $text-regular;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
  overflow: hidden;
}

// 标题栏
.title-bar {
  height: 40px;
  background: var(--oem-app-bg, #05070C);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 12px;
  -webkit-app-region: drag;
  flex-shrink: 0;
  border-bottom: 1px solid $border-default;

  .title {
    font-size: 14px;
    font-weight: 600;
    color: #FFFFFF;
  }

  .window-controls {
    display: flex;
    -webkit-app-region: no-drag;
  }

  .control-btn {
    width: 40px;
    height: 40px;
    border: none;
    background: transparent;
    color: #FFFFFF;
    font-size: 16px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: var(--oem-border, #1B2432);
      color: var(--oem-primary, #3B82F6);
    }

    &.close:hover {
      background: #FF4500;
      color: #FFFFFF;
    }
  }
}

// 主体布局：左右分栏
.main-content {
  flex: 1;
  display: flex;
  gap: 16px;
  padding: 16px;
  overflow: hidden;
}

.left-panel {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
  overflow: hidden;

  // 查询卡片不参与压缩（同右侧面板，避免 overflow:hidden 导致内容被裁剪）
  > .panel-card:first-child {
    flex: 0 0 auto;
  }
}

.right-panel {
  width: 320px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow-y: auto;

  // 卡片不能被压缩：.panel-card 带 overflow:hidden 会让 flex 的 min-height 归零，
  // 内容超高时卡片被裁剪（底部的“创建授权”按钮会被切掉）。改为保持固有高度，由面板滚动。
  > .panel-card {
    flex: 0 0 auto;
  }
}

// 面板卡片
.panel-card {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  overflow: hidden;

  .panel-title {
    padding: 10px 14px;
    font-size: 14px;
    font-weight: 600;
    color: $text-primary;
    border-bottom: 1px solid $border-default;
    background: rgba(0, 0, 0, 0.15);
  }
}

// 查询表单
.query-form {
  padding: 12px 14px;
}

.query-row {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  align-items: flex-end;
}

.query-item {
  display: flex;
  flex-direction: column;
  gap: 4px;

  &.query-item-wide {
    flex: 1;
    min-width: 220px;
  }

  label {
    font-size: 12px;
    color: $text-secondary;
  }

  .query-input,
  .query-select {
    background: $bg-deep;
    color: $text-primary;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 5px 8px;
    font-size: 12px;
    outline: none;
    min-width: 100px;

    &:focus {
      border-color: $accent;
    }
  }

  .query-select {
    cursor: pointer;
  }

  &.query-actions {
    align-self: flex-end;
  }
}

.btn-query {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 5px 16px;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: $bg-hover;
    border-color: $accent;
    color: $accent;
  }
}

// 分页
.pagination {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid $border-default;

  .btn-page {
    background: $bg-elevated;
    color: $text-regular;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 3px 10px;
    font-size: 11px;
    cursor: pointer;

    &:hover:not(:disabled) {
      background: $bg-hover;
      border-color: $accent;
    }

    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }

  .page-info {
    font-size: 12px;
    color: $text-secondary;
  }
}

// 数据表格
.table-card {
  flex: 1;
  overflow: auto;
}

.data-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;

  th {
    text-align: left;
    padding: 8px 10px;
    color: $text-secondary;
    font-weight: 600;
    border-bottom: 1px solid $border-default;
    background: rgba(0, 0, 0, 0.1);
    white-space: nowrap;
    position: sticky;
    top: 0;
  }

  td {
    padding: 7px 10px;
    color: $text-regular;
    border-bottom: 1px solid $border-light;
    white-space: nowrap;
  }

  .code-cell {
    font-family: 'Courier New', monospace;
    color: $accent;
    font-size: 11px;
  }

  .empty-row {
    text-align: center;
    color: $text-muted;
    padding: 30px;
  }
}

// 状态标签
.status-tag {
  display: inline-block;
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 11px;

  &.tag-active,
  &.tag-used,
  &.tag-success { background: rgba(59, 130, 246, 0.15); color: $accent; }
  &.tag-failed,
  &.tag-revoked { background: rgba(239,68,68,0.15); color: $danger; }
  &.tag-expired { background: rgba(250,204,21,0.15); color: $warning; }
}

// 动作标签（签发 / 绑定 / 激活）
.action-tag {
  display: inline-block;
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 11px;

  &.action-issue { background: rgba(59, 130, 246, 0.15); color: $accent; }
  &.action-bind { background: rgba(163,230,53,0.15); color: #A3E635; }
  &.action-activate { background: rgba(250,204,21,0.15); color: $warning; }
}

// 长码单元格
.code-ellipsis {
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

// 「本机」快捷按钮
.btn-mini {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 0 10px;
  font-size: 12px;
  cursor: pointer;
  align-self: center;

  &:hover {
    background: $bg-hover;
    border-color: $accent;
    color: $accent;
  }
}

// 复制按钮
.btn-edit {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 3px 10px;
  font-size: 11px;
  cursor: pointer;

  &:hover:not(:disabled) {
    background: $bg-hover;
    border-color: $accent;
    color: $accent;
  }

  &:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
}

.btn-delete {
  &:hover:not(:disabled) {
    border-color: $danger;
    color: $danger;
    background: rgba(239, 68, 68, 0.1);
  }
}

// 操作列按钮组
.row-actions {
  display: flex;
  gap: 6px;
  white-space: nowrap;
}

// 编辑记录弹窗
.modal-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}

.modal-card {
  width: 460px;
  max-width: calc(100vw - 40px);
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  overflow: hidden;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
}

.modal-meta {
  margin: 0;
  font-size: 11px;
  color: $text-muted;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;

  .code-cell {
    color: $accent;
  }
}

.modal-actions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;

  .btn-mini {
    align-self: auto;
  }
}

.btn-save {
  background: $accent;
  color: $bg-deep;
  border: none;
  border-radius: $radius-btn;
  padding: 6px 20px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;

  &:hover:not(:disabled) {
    background: #5B95F8;
  }

  &:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
}

// 右侧表单面板
.form-panel {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.form-row {
  display: flex;
  align-items: center;
  gap: 8px;

  .form-label {
    width: 80px;
    font-size: 12px;
    color: $text-secondary;
    flex-shrink: 0;
  }

  .form-input {
    flex: 1;
    background: $bg-deep;
    color: $text-primary;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 5px 8px;
    font-size: 12px;
    outline: none;
    min-width: 0;

    &:focus {
      border-color: $accent;
    }

    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }
  }
}

.form-hint {
  margin: 4px 0 0;
  font-size: 11px;
  line-height: 1.5;
  color: $text-muted;
}

.form-actions {
  padding-top: 8px;
  border-top: 1px solid $border-default;
}

.btn-create {
  width: 100%;
  background: $accent;
  color: $bg-deep;
  border: none;
  border-radius: $radius-btn;
  padding: 7px 16px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;

  &:hover:not(:disabled) {
    background: #5B95F8;
  }

  &:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
}

// 已签发结果
.issued-result {
  margin-top: 10px;
  padding: 10px;
  background: rgba(0, 0, 0, 0.15);
  border-radius: $radius-card;

  p {
    font-size: 11px;
    color: $text-secondary;
    margin-bottom: 6px;
  }

  .code-textarea {
    width: 100%;
    background: $bg-deep;
    color: $accent;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 6px 8px;
    font-size: 10px;
    font-family: 'Courier New', monospace;
    resize: vertical;
    outline: none;
    box-sizing: border-box;
    margin-bottom: 6px;
  }

  .btn-copy {
    background: $bg-elevated;
    color: $text-regular;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 3px 10px;
    font-size: 11px;
    cursor: pointer;

    &:hover {
      background: $bg-hover;
      border-color: $accent;
    }
  }
}

// 本机信息
.machine-info {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.info-row {
  display: flex;
  align-items: center;
  gap: 8px;

  .info-label {
    width: 60px;
    font-size: 12px;
    color: $text-secondary;
    flex-shrink: 0;
  }

  .info-value {
    flex: 1;
    font-size: 12px;
    color: $text-primary;
    word-break: break-all;
  }

  code {
    font-family: 'Courier New', monospace;
    color: $accent;
    font-size: 11px;
  }
}

.info-hint {
  font-size: 11px;
  color: $text-muted;
  margin: 4px 0 0;
  padding-left: 68px;
  line-height: 1.5;
}

.btn-copy-small {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 2px 8px;
  font-size: 10px;
  cursor: pointer;
  flex-shrink: 0;

  &:hover {
    background: $bg-hover;
    border-color: $accent;
  }
}

// 服务器信息
.server-info {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.server-row {
  display: flex;
  align-items: center;
  gap: 8px;

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;

    &.dot-online { background: $success; }
    &.dot-offline { background: $text-muted; }
    &.dot-unconfigured { background: $warning; }
  }

  .status-text {
    font-size: 12px;
    color: $text-primary;
  }
}

.server-input-row {
  display: flex;
  gap: 6px;

  .server-input {
    flex: 1;
    background: $bg-deep;
    color: $text-primary;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 5px 8px;
    font-size: 11px;
    outline: none;

    &:focus {
      border-color: $accent;
    }
  }

  .btn-refresh {
    background: $bg-elevated;
    color: $text-regular;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 5px 10px;
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;

    &:hover {
      background: $bg-hover;
      border-color: $accent;
    }
  }
}

.server-hint {
  font-size: 11px;
  color: $text-muted;
  margin: 0;
}

// 滚动条
::-webkit-scrollbar {
  width: 6px;
  height: 6px;
}

::-webkit-scrollbar-track {
  background: $bg-deep;
}

::-webkit-scrollbar-thumb {
  background: $bg-hover;
  border-radius: 3px;
}

::-webkit-scrollbar-thumb:hover {
  background: $text-muted;
}
</style>
