<template>
  <el-dialog
    v-model="visible"
    fullscreen
    :close-on-click-modal="false"
    class="source-props-dialog"
    :show-close="false"
  >
    <!-- 自定义头部 -->
    <template #header>
      <div class="dialog-header">
        <div class="header-left">
          <div class="header-icon">
            <el-icon :size="20">
              <Setting />
            </el-icon>
          </div>
          <div class="header-title">
            <span class="title-text">信号源属性</span>
            <span
              v-if="source"
              class="source-type-badge"
              :class="`badge-${source.type}`"
            >
              {{ typeLabel }}
            </span>
          </div>
        </div>
        <el-button
          text
          circle
          @click="visible = false"
        >
          <el-icon :size="18">
            <Close />
          </el-icon>
        </el-button>
      </div>
    </template>

    <div
      v-if="source"
      class="props-body"
    >
      <!-- 基本信息 -->
      <section class="prop-section">
        <div class="section-header">
          <el-icon :size="15">
            <EditPen />
          </el-icon>
          <span>基本信息</span>
        </div>
        <div class="section-content">
          <el-form
            label-width="72px"
            label-position="left"
          >
            <el-form-item label="名称">
              <el-input
                v-model="source.name"
                placeholder="输入信号源名称"
                clearable
                :prefix-icon="EditPen"
              />
            </el-form-item>

            <el-form-item
              v-if="source.type === 'webpage'"
              label="网页URL"
            >
              <el-input
                v-model="source.properties.url"
                placeholder="https://www.example.com"
                :prefix-icon="Link"
                clearable
                @blur="validateUrl"
              />
              <div
                v-if="urlError"
                class="error-tip"
              >
                <el-icon><WarningFilled /></el-icon>
                {{ urlError }}
              </div>
            </el-form-item>

            <el-form-item
              v-if="source.type === 'video'"
              label="视频地址"
            >
              <el-input
                v-model="source.properties.src"
                placeholder="视频文件路径或URL"
                :prefix-icon="VideoPlay"
                clearable
              />
            </el-form-item>

            <el-form-item
              v-if="source.type === 'image'"
              label="图片地址"
            >
              <el-input
                v-model="source.properties.src"
                placeholder="图片文件路径或URL"
                :prefix-icon="Picture"
                clearable
              />
            </el-form-item>

            <el-form-item
              v-if="source.type === 'text'"
              label="文本内容"
            >
              <el-input
                v-model="source.properties.content"
                type="textarea"
                :rows="3"
                placeholder="输入文本内容"
                resize="vertical"
              />
            </el-form-item>
          </el-form>
        </div>
      </section>

      <!-- 位置与尺寸（仅自由布局画布图层有几何属性；网格信号源的位置/尺寸由布局决定） -->
      <section
        v-if="isCanvasLayer"
        class="prop-section"
      >
        <div class="section-header">
          <el-icon :size="15">
            <Rank />
          </el-icon>
          <span>位置与尺寸</span>
          <div class="section-actions">
            <el-button
              text
              size="small"
              @click="centerSource"
            >
              <el-icon><Aim /></el-icon> 居中
            </el-button>
            <el-button
              text
              size="small"
              @click="fillSource"
            >
              <el-icon><FullScreen /></el-icon> 填满
            </el-button>
          </div>
        </div>
        <div class="section-content">
          <div class="position-grid">
            <div class="pos-item">
              <label>X 坐标</label>
              <el-input-number
                v-model="source.x"
                :min="0"
                :max="100"
                :step="1"
                size="small"
                controls-position="right"
              />
            </div>
            <div class="pos-item">
              <label>Y 坐标</label>
              <el-input-number
                v-model="source.y"
                :min="0"
                :max="100"
                :step="1"
                size="small"
                controls-position="right"
              />
            </div>
            <div class="pos-item">
              <label>宽度</label>
              <el-input-number
                v-model="source.width"
                :min="5"
                :max="100"
                :step="1"
                size="small"
                controls-position="right"
              />
            </div>
            <div class="pos-item">
              <label>高度</label>
              <el-input-number
                v-model="source.height"
                :min="5"
                :max="100"
                :step="1"
                size="small"
                controls-position="right"
              />
            </div>
            <div class="pos-item">
              <label>旋转</label>
              <el-input-number
                v-model="source.rotation"
                :min="-180"
                :max="180"
                :step="1"
                size="small"
                controls-position="right"
              />
            </div>
            <div class="pos-item">
              <label>透明度</label>
              <div class="opacity-control">
                <el-slider
                  v-model="opacityPercent"
                  :min="0"
                  :max="100"
                  :step="1"
                  :show-tooltip="false"
                  style="flex: 1"
                />
                <span class="opacity-value">{{ opacityPercent }}%</span>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- 滤镜效果 -->
      <section
        ref="filterSectionRef"
        class="prop-section"
      >
        <div class="section-header">
          <el-icon :size="15">
            <MagicStick />
          </el-icon>
          <span>滤镜效果</span>
          <div class="section-actions">
            <el-button
              text
              size="small"
              @click="resetFilters"
            >
              <el-icon><RefreshLeft /></el-icon> 重置
            </el-button>
          </div>
        </div>
        <div class="section-content">
          <div class="filter-list">
            <div
              v-for="filter in filterOptions"
              :key="filter.key"
              class="filter-row"
            >
              <div class="filter-label">
                <span>{{ filter.label }}</span>
              </div>
              <el-slider
                v-model="source.filters[filter.key]"
                :min="filter.min"
                :max="filter.max"
                :step="filter.step || 1"
                :show-tooltip="false"
                class="filter-slider"
              />
              <div class="filter-value">
                {{ source.filters[filter.key] }}{{ filter.unit }}
              </div>
            </div>
          </div>

          <!-- 🎬 蓝绿背景抠像（色键） -->
          <div
            v-if="supportsChromaKey && chromaKey"
            class="chroma-key-block"
          >
            <div class="chroma-key-header">
              <span class="chroma-key-name">背景抠像</span>
              <span class="chroma-key-sub">蓝幕 / 绿幕</span>
              <el-switch
                v-model="chromaKey.enabled"
                size="small"
              />
            </div>

            <div
              v-if="chromaKey.enabled"
              class="chroma-key-body"
            >
              <div class="chroma-row">
                <span class="chroma-row-label">抠像色</span>
                <el-select
                  v-model="chromaColorPreset"
                  size="small"
                  class="chroma-select"
                  @change="handleChromaPresetChange"
                >
                  <el-option
                    label="绿幕"
                    value="green"
                  />
                  <el-option
                    label="蓝幕"
                    value="blue"
                  />
                  <el-option
                    label="自定义"
                    value="custom"
                  />
                </el-select>
                <el-color-picker
                  v-if="chromaColorPreset === 'custom'"
                  v-model="chromaCustomColor"
                  size="small"
                  @change="handleCustomColorChange"
                />
                <span class="chroma-value chroma-color-text">{{ chromaKey.color }}</span>
              </div>

              <div class="chroma-row">
                <span class="chroma-row-label">相似度</span>
                <el-slider
                  v-model="chromaKey.similarity"
                  :min="0.05"
                  :max="0.8"
                  :step="0.05"
                  :show-tooltip="false"
                  class="filter-slider"
                />
                <span class="chroma-value">{{ chromaKey.similarity.toFixed(2) }}</span>
              </div>

              <div class="chroma-row">
                <span class="chroma-row-label">边缘混合</span>
                <el-slider
                  v-model="chromaKey.blend"
                  :min="0"
                  :max="0.3"
                  :step="0.01"
                  :show-tooltip="false"
                  class="filter-slider"
                />
                <span class="chroma-value">{{ chromaKey.blend.toFixed(2) }}</span>
              </div>

              <div class="chroma-tip">
                背景残留多 → 加大相似度；人物边缘生硬/泛绿 → 加大边缘混合。
                绿幕偏暗或偏黄时，相似度可试 0.4 ~ 0.6
              </div>
            </div>
          </div>
        </div>
      </section>
    </div>

    <template #footer>
      <div class="dialog-footer">
        <el-button
          round
          @click="visible = false"
        >
          取消
        </el-button>
        <el-button
          type="primary"
          round
          @click="handleSave"
        >
          <el-icon><Check /></el-icon>
          <span>保存</span>
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, computed, nextTick } from 'vue';
import {
  Setting, Close, EditPen, Link, VideoPlay, Picture,
  WarningFilled, Rank, Aim, FullScreen, MagicStick,
  RefreshLeft, Check
} from '@element-plus/icons-vue';
import { useCanvasStore } from '@/stores/canvasStore';
import { useSourceStore } from '@/stores/sourceStore';
import {
  FILTER_OPTIONS,
  SOURCE_TYPE_LABELS,
  SOURCE_TYPES,
  CHROMA_KEY_PRESETS,
  createDefaultFilters
} from '@/constants/canvasSourceTypes';

// 抠像默认参数（与 DEFAULT_SOURCE_CONFIG.filters.chromaKey 保持一致，用于兼容历史数据）
const CHROMA_KEY_DEFAULTS = { enabled: false, color: CHROMA_KEY_PRESETS.green, similarity: 0.6, blend: 0.1, algo: 2 };
// 当前抠像算法版本：2 = 主导度(超绿)算法；1/undefined = 旧的 RGB 距离算法（阈值过小，压缩绿幕抠不掉）
const CHROMA_KEY_ALGO = 2;
// 支持背景抠像的信号源类型（需要真实画面输入）
const CHROMA_KEY_TYPES = [
  SOURCE_TYPES.LOCAL_CAMERA,
  SOURCE_TYPES.NETWORK_CAMERA,
  SOURCE_TYPES.CAPTURE_CARD,
  SOURCE_TYPES.LOCAL_VIDEO,
  SOURCE_TYPES.NETWORK_STREAM,
  SOURCE_TYPES.IMAGE,
  SOURCE_TYPES.AIRPLAY,
  SOURCE_TYPES.MOBILE_CAST
];

const canvasStore = useCanvasStore();
const sourceStore = useSourceStore();

const visible = ref(false);
const sourceId = ref(null);
const urlError = ref('');

// 是否自由布局画布图层（画布源有 x/y/width/height 等几何属性，网格信号源没有）
const isCanvasLayer = computed(() => {
  if (!sourceId.value) {return false;}
  return !!canvasStore.sources.find(s => s.id === sourceId.value);
});

/**
 * 同时兼容两套信号源：
 * - 自由布局画布图层（canvasStore，LayerPanel / 画布右键「属性」）
 * - 视频网格信号源（sourceStore，VideoGrid 右键「属性 / 滤镜」）
 * 以前只查 canvasStore，导致网格信号源打开本对话框时一片空白
 */
const source = computed(() => {
  if (!sourceId.value) {return null;}
  return canvasStore.sources.find(s => s.id === sourceId.value)
    || sourceStore.sources.find(s => s.id === sourceId.value)
    || null;
});

const typeLabel = computed(() => {
  if (!source.value) {return '';}
  return SOURCE_TYPE_LABELS[source.value.type] || source.value.type;
});

const opacityPercent = computed({
  get: () => (typeof source.value?.opacity === 'number' ? Math.round(source.value.opacity * 100) : 100),
  set: (val) => {
    if (source.value) {
      source.value.opacity = val / 100;
    }
  }
});

const filterOptions = FILTER_OPTIONS;

// ============================================
// 🎬 蓝绿背景抠像（色键）
// ============================================

const chromaColorPreset = ref('green');
const chromaCustomColor = ref('#00ff00');

const supportsChromaKey = computed(() => {
  return !!source.value && CHROMA_KEY_TYPES.includes(source.value.type);
});

const chromaKey = computed(() => source.value?.filters?.chromaKey || null);

/** '0x00FF00' → '#00ff00'（给 el-color-picker 用） */
function keyColorToCss(color) {
  const hex = (color || '').replace(/^0x/i, '').replace(/^#/, '').padStart(6, '0');
  return `#${hex.toLowerCase()}`;
}

/** '#00ff00' → '0x00FF00'（存进 filters.chromaKey.color） */
function cssToKeyColor(css) {
  const hex = (css || '#00ff00').replace(/^#/, '');
  return `0x${hex.toUpperCase()}`;
}

/**
 * 历史信号源可能没有（或缺少）chromaKey 字段，打开对话框时补齐默认值；
 * 同时把 v1 算法（RGB 距离，阈值 = similarity*100，压缩绿幕基本抠不掉）的数据迁移到 v2。
 */
function ensureChromaKeyDefaults() {
  const filters = source.value?.filters;
  if (!filters) {return;}

  const cfg = { ...CHROMA_KEY_DEFAULTS, ...(filters.chromaKey || {}) };
  if (cfg.algo !== CHROMA_KEY_ALGO) {
    // v1 的 similarity 语义与 v2 完全不同，旧值没有参考价值（旧值 ≤0.5 在 v1 下必然抠不动）
    // 统一归一到新默认值，仅迁移一次（迁移后打上 algo 标记，之后尊重用户手动调整）
    cfg.algo = CHROMA_KEY_ALGO;
    cfg.similarity = CHROMA_KEY_DEFAULTS.similarity;
    cfg.blend = CHROMA_KEY_DEFAULTS.blend;
  }
  filters.chromaKey = cfg;
}

/**
 * 补齐对话框需要的字段（网格信号源 sourceStore 历史上可能既没有 filters 也没有 properties，
 * 缺 properties 时模板里的 URL/路径输入框会直接报错）
 */
function ensureEditableDefaults() {
  if (!source.value) {return;}
  if (!source.value.properties) {
    source.value.properties = {};
  }
  if (!source.value.filters) {
    source.value.filters = createDefaultFilters();
  }
  ensureChromaKeyDefaults();
}

/** 按当前键控色回填「绿幕/蓝幕/自定义」下拉与取色器 */
function syncChromaColorPreset() {
  const color = (chromaKey.value?.color || '').toLowerCase();
  if (color === CHROMA_KEY_PRESETS.green.toLowerCase()) {
    chromaColorPreset.value = 'green';
  } else if (color === CHROMA_KEY_PRESETS.blue.toLowerCase()) {
    chromaColorPreset.value = 'blue';
  } else {
    chromaColorPreset.value = 'custom';
  }
  chromaCustomColor.value = keyColorToCss(chromaKey.value?.color);
}

function handleChromaPresetChange(preset) {
  if (!chromaKey.value) {return;}
  if (preset === 'green') {
    chromaKey.value.color = CHROMA_KEY_PRESETS.green;
  } else if (preset === 'blue') {
    chromaKey.value.color = CHROMA_KEY_PRESETS.blue;
  } else {
    chromaKey.value.color = cssToKeyColor(chromaCustomColor.value);
  }
}

function handleCustomColorChange(value) {
  if (!chromaKey.value || chromaColorPreset.value !== 'custom') {return;}
  chromaKey.value.color = cssToKeyColor(value);
}

const filterSectionRef = ref(null)

function open(sourceIdParam, section) {
  sourceId.value = sourceIdParam;
  urlError.value = '';
  ensureEditableDefaults();
  syncChromaColorPreset();
  visible.value = true;
  if (section === 'filter') {
    nextTick(() => {
      filterSectionRef.value?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    });
  }
}

function validateUrl() {
  if (!source.value || source.value.type !== 'webpage') {return;}
  const url = source.value.properties.url;
  if (!url) {
    urlError.value = '';
    return;
  }
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
      urlError.value = '仅支持 http:// 或 https:// 协议';
    } else {
      urlError.value = '';
    }
  } catch {
    urlError.value = 'URL 格式不正确';
  }
}

function resetFilters() {
  if (!source.value) {return;}
  if (isCanvasLayer.value) {
    canvasStore.resetFilters(source.value.id);
    return;
  }
  // 网格信号源：直接替换成独立的一份默认值
  source.value.filters = createDefaultFilters();
}

function centerSource() {
  if (!source.value) {return;}
  source.value.x = (100 - source.value.width) / 2;
  source.value.y = (100 - source.value.height) / 2;
}

function fillSource() {
  if (!source.value) {return;}
  source.value.x = 0;
  source.value.y = 0;
  source.value.width = 100;
  source.value.height = 100;
}

function handleSave() {
  if (source.value?.type === 'webpage' && urlError.value) {
    return;
  }
  visible.value = false;
}

defineExpose({ open });
</script>

<style scoped lang="scss">
.source-props-dialog {
  :deep(.el-dialog__header) {
    padding: 0;
    margin: 0;
  }
  :deep(.el-dialog__body) {
    padding: 0;
  }
  :deep(.el-dialog__footer) {
    padding: 0;
  }
}

.dialog-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  background: linear-gradient(135deg, rgba(41, 112, 255, 0.12), rgba(41, 112, 255, 0.04));
  border-bottom: 1px solid rgba(255, 255, 255, 0.06);

  .header-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .header-icon {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: rgba(41, 112, 255, 0.15);
    display: flex;
    align-items: center;
    justify-content: center;
    color: #4d9fff;
  }

  .header-title {
    display: flex;
    align-items: center;
    gap: 8px;

    .title-text {
      font-size: 16px;
      font-weight: 600;
      color: #e8eaf0;
    }
  }

  .source-type-badge {
    display: inline-block;
    padding: 2px 8px;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 500;
    background: rgba(255, 255, 255, 0.08);
    color: #8b95a7;
  }
}

.props-body {
  max-height: 62vh;
  overflow: hidden;
  padding: 4px 0;

  &::-webkit-scrollbar {
    width: 6px;
  }
  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.1);
    border-radius: 3px;
  }
}

.prop-section {
  padding: 0 20px;
  margin-bottom: 4px;

  .section-header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 14px 0 10px;
    font-size: 13px;
    font-weight: 600;
    color: #b4bcd0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);

    .el-icon {
      color: #5a6378;
    }

    .section-actions {
      margin-left: auto;
      display: flex;
      gap: 4px;

      .el-button {
        color: #6b7388;
        font-size: 12px;
        padding: 2px 8px;

        &:hover {
          color: #4d9fff;
        }
      }
    }
  }

  .section-content {
    padding: 12px 0 16px;
  }
}

.position-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px 16px;

  .pos-item {
    display: flex;
    flex-direction: column;
    gap: 6px;

    label {
      font-size: 12px;
      color: #7a8298;
      font-weight: 500;
    }

    :deep(.el-input-number) {
      width: 100%;
    }

    .opacity-control {
      display: flex;
      align-items: center;
      gap: 8px;
      height: 32px;

      .opacity-value {
        font-size: 12px;
        color: #8b95a7;
        min-width: 36px;
        text-align: right;
      }
    }
  }
}

.filter-list {
  display: flex;
  flex-direction: column;
  gap: 14px;

  .filter-row {
    display: flex;
    align-items: center;
    gap: 12px;

    .filter-label {
      width: 52px;
      flex-shrink: 0;
      font-size: 12px;
      color: #7a8298;
      font-weight: 500;
    }

    .filter-slider {
      flex: 1;
    }

    .filter-value {
      width: 56px;
      flex-shrink: 0;
      text-align: right;
      font-size: 12px;
      color: #8b95a7;
      font-variant-numeric: tabular-nums;
    }
  }
}

.error-tip {
  display: flex;
  align-items: center;
  gap: 4px;
  color: #e5604e;
  font-size: 12px;
  margin-top: 6px;
}

// 🎬 蓝绿背景抠像
.chroma-key-block {
  margin-top: 14px;
  padding: 10px 12px;
  border: 1px solid rgba(77, 159, 255, 0.18);
  border-radius: 8px;
  background: rgba(77, 159, 255, 0.06);

  .chroma-key-header {
    display: flex;
    align-items: center;
    gap: 8px;

    .chroma-key-name {
      font-size: 12px;
      font-weight: 600;
      color: #b4bcd0;
    }

    .chroma-key-sub {
      flex: 1;
      font-size: 11px;
      color: #6b7388;
    }
  }

  .chroma-key-body {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .chroma-row {
    display: flex;
    align-items: center;
    gap: 12px;

    .chroma-row-label {
      width: 52px;
      flex-shrink: 0;
      font-size: 12px;
      color: #7a8298;
      font-weight: 500;
    }

    .chroma-select {
      width: 96px;
      flex-shrink: 0;
    }

    .filter-slider {
      flex: 1;
    }

    .chroma-value {
      width: 56px;
      flex-shrink: 0;
      text-align: right;
      font-size: 12px;
      color: #8b95a7;
      font-variant-numeric: tabular-nums;
    }

    .chroma-color-text {
      font-family: 'Courier New', monospace;
    }
  }

  .chroma-tip {
    font-size: 11px;
    line-height: 1.5;
    color: #6b7388;
  }
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 14px 20px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  background: rgba(0, 0, 0, 0.02);
}
</style>
