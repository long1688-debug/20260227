<script setup>
import { ref, onMounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ElMessage } from 'element-plus';

const currentWin = getCurrentWindow();

// 窗口尺寸控制
const windowWidth = ref(85);
const windowHeight = ref(85);

// 工具栏状态
const isExpanded = ref(false);
const isAnnotating = ref(false);
const activeTool = ref('select');

// 预设尺寸
const presets = [
  { name: '收缩态', width: 85, height: 85 },
  { name: '展开态', width: 320, height: 72 },
  { name: '批注态', width: 800, height: 72 },
  { name: '自定义1', width: 400, height: 80 },
  { name: '自定义2', width: 500, height: 90 },
];

// 调整窗口尺寸
async function resizeWindow() {
  try {
    await invoke('resize_toolbar', {
      width: windowWidth.value,
      height: windowHeight.value
    });
    ElMessage.success(`窗口已调整为 ${windowWidth.value}×${windowHeight.value}`);
    console.log('[ToolbarDebugger] 窗口尺寸已调整:', windowWidth.value, 'x', windowHeight.value);
  } catch (e) {
    ElMessage.error('调整窗口失败: ' + e.message);
    console.error('[ToolbarDebugger] resize failed:', e);
  }
}

// 应用预设
function applyPreset(preset) {
  windowWidth.value = preset.width;
  windowHeight.value = preset.height;
  resizeWindow();
}

// 切换展开/收缩
async function toggleExpanded() {
  isExpanded.value = !isExpanded.value;
  ElMessage.info(`已切换到${isExpanded.value ? '展开' : '收缩'}态`);
}

// 切换批注模式
async function toggleAnnotating() {
  isAnnotating.value = !isAnnotating.value;
  ElMessage.info(`批注模式已${isAnnotating.value ? '开启' : '关闭'}`);
}

// 切换工具
function setTool(tool) {
  activeTool.value = tool;
  ElMessage.info(`工具已切换为: ${tool}`);
}

// 刷新工具栏
async function refreshToolbar() {
  try {
    // 先隐藏再显示
    await invoke('exit_annotation_mode');
    await new Promise(resolve => setTimeout(resolve, 500));
    await invoke('enter_annotation_mode', { isRecording: false });
    ElMessage.success('工具栏已刷新');
  } catch (e) {
    ElMessage.error('刷新失败: ' + e.message);
  }
}

// 获取窗口信息
async function getWindowInfo() {
  try {
    const size = await currentWin.innerSize();
    const position = await currentWin.outerPosition();
    console.log('[ToolbarDebugger] 窗口信息:', {
      size: { width: size.width, height: size.height },
      position: { x: position.x, y: position.y }
    });
    ElMessage.success(`窗口信息已输出到控制台`);
  } catch (e) {
    console.error('[ToolbarDebugger] 获取窗口信息失败:', e);
  }
}

// 显示/隐藏工具栏
async function showToolbar() {
  try {
    await invoke('enter_annotation_mode', { isRecording: false });
    ElMessage.success('工具栏已显示');
  } catch (e) {
    ElMessage.error('显示失败: ' + e.message);
  }
}

async function hideToolbar() {
  try {
    await invoke('exit_annotation_mode');
    ElMessage.success('工具栏已隐藏');
  } catch (e) {
    ElMessage.error('隐藏失败: ' + e.message);
  }
}

onMounted(() => {
  console.log('[ToolbarDebugger] 调试面板已加载');
});
</script>

<template>
  <div class="toolbar-debugger">
    <h2>🔧 悬浮工具栏调试面板</h2>

    <!-- 窗口尺寸控制 -->
    <div class="section">
      <h3>📐 窗口尺寸调整</h3>
      <div class="size-controls">
        <div class="input-group">
          <label>宽度 (px):</label>
          <el-input-number
            v-model="windowWidth"
            :min="50"
            :max="2000"
            :step="10"
          />
        </div>
        <div class="input-group">
          <label>高度 (px):</label>
          <el-input-number
            v-model="windowHeight"
            :min="50"
            :max="500"
            :step="10"
          />
        </div>
        <el-button
          type="primary"
          @click="resizeWindow"
        >
          应用尺寸
        </el-button>
      </div>

      <div class="presets">
        <h4>预设尺寸:</h4>
        <el-button
          v-for="preset in presets"
          :key="preset.name"
          size="small"
          @click="applyPreset(preset)"
        >
          {{ preset.name }} ({{ preset.width }}×{{ preset.height }})
        </el-button>
      </div>
    </div>

    <!-- 状态控制 -->
    <div class="section">
      <h3>🎛️ 状态控制</h3>
      <div class="state-controls">
        <el-button
          :type="isExpanded ? 'success' : 'info'"
          @click="toggleExpanded"
        >
          {{ isExpanded ? '✓ 已展开' : '收缩态' }}
        </el-button>

        <el-button
          :type="isAnnotating ? 'warning' : 'info'"
          @click="toggleAnnotating"
        >
          {{ isAnnotating ? '✓ 批注中' : '非批注态' }}
        </el-button>
      </div>

      <div class="tool-selector">
        <h4>当前工具: {{ activeTool }}</h4>
        <el-radio-group
          v-model="activeTool"
          size="small"
        >
          <el-radio-button value="select">
            选择
          </el-radio-button>
          <el-radio-button value="pen">
            画笔
          </el-radio-button>
          <el-radio-button value="highlighter">
            荧光
          </el-radio-button>
          <el-radio-button value="eraser">
            橡皮
          </el-radio-button>
        </el-radio-group>
      </div>
    </div>

    <!-- 快捷操作 -->
    <div class="section">
      <h3>⚡ 快捷操作</h3>
      <div class="quick-actions">
        <el-button
          type="primary"
          @click="showToolbar"
        >
          显示工具栏
        </el-button>
        <el-button
          type="danger"
          @click="hideToolbar"
        >
          隐藏工具栏
        </el-button>
        <el-button
          type="warning"
          @click="refreshToolbar"
        >
          刷新工具栏
        </el-button>
        <el-button @click="getWindowInfo">
          获取窗口信息
        </el-button>
      </div>
    </div>

    <!-- 当前状态显示 -->
    <div class="section">
      <h3> 当前状态</h3>
      <div class="status-info">
        <p><strong>窗口尺寸:</strong> {{ windowWidth }} × {{ windowHeight }} px</p>
        <p><strong>展开状态:</strong> {{ isExpanded ? '展开' : '收缩' }}</p>
        <p><strong>批注状态:</strong> {{ isAnnotating ? '开启' : '关闭' }}</p>
        <p><strong>当前工具:</strong> {{ activeTool }}</p>
      </div>
    </div>

    <!-- 使用说明 -->
    <div class="section">
      <h3>💡 使用说明</h3>
      <ul>
        <li>调整窗口尺寸后点击"应用尺寸"立即生效</li>
        <li>使用预设尺寸快速切换到标准状态</li>
        <li>切换状态后，工具栏会自动调整显示内容</li>
        <li>"刷新工具栏"会重新进入桌面批注模式</li>
        <li>所有操作日志会输出到浏览器控制台</li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.toolbar-debugger {
  padding: 20px;
  max-width: 800px;
  margin: 0 auto;
  background: #1a1a2e;
  color: #e0e0e0;
  min-height: 100vh;
}

h2 {
  color: var(--oem-primary, #3B82F6);
  border-bottom: 2px solid var(--oem-primary, #3B82F6);
  padding-bottom: 10px;
  margin-bottom: 30px;
}

h3 {
  color: #f72585;
  margin-bottom: 15px;
  font-size: 18px;
}

h4 {
  color: #7209b7;
  margin: 10px 0;
  font-size: 14px;
}

.section {
  background: #16213e;
  border-radius: 8px;
  padding: 20px;
  margin-bottom: 20px;
  border: 1px solid #0f3460;
}

.size-controls {
  display: flex;
  gap: 15px;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 15px;
}

.input-group {
  display: flex;
  align-items: center;
  gap: 8px;
}

.input-group label {
  font-size: 14px;
  color: #a0a0a0;
}

.presets {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
  align-items: center;
}

.state-controls {
  display: flex;
  gap: 10px;
  margin-bottom: 15px;
}

.tool-selector {
  margin-top: 15px;
}

.quick-actions {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
}

.status-info {
  background: #0f3460;
  padding: 15px;
  border-radius: 6px;
  font-family: monospace;
}

.status-info p {
  margin: 8px 0;
  font-size: 14px;
}

ul {
  padding-left: 20px;
}

ul li {
  margin: 8px 0;
  font-size: 14px;
  color: #a0a0a0;
}
</style>
