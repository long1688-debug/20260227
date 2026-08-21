<template>
  <el-dialog
    v-model="visible"
    width="560px"
    :close-on-click-modal="false"
    class="source-props-dialog"
    :show-close="false"
  >
    <!-- 自定义头部 -->
    <template #header>
      <div class="dialog-header">
        <div class="header-left">
          <div class="header-icon">
            <el-icon :size="20"><Setting /></el-icon>
          </div>
          <div class="header-title">
            <span class="title-text">信号源属性</span>
            <span v-if="source" class="source-type-badge" :class="`badge-${source.type}`">
              {{ typeLabel }}
            </span>
          </div>
        </div>
        <el-button text circle @click="visible = false">
          <el-icon :size="18"><Close /></el-icon>
        </el-button>
      </div>
    </template>

    <div v-if="source" class="props-body">
      <!-- 基本信息 -->
      <section class="prop-section">
        <div class="section-header">
          <el-icon :size="15"><EditPen /></el-icon>
          <span>基本信息</span>
        </div>
        <div class="section-content">
          <el-form label-width="72px" label-position="left">
            <el-form-item label="名称">
              <el-input
                v-model="source.name"
                placeholder="输入信号源名称"
                clearable
                :prefix-icon="EditPen"
              />
            </el-form-item>

            <el-form-item v-if="source.type === 'webpage'" label="网页URL">
              <el-input
                v-model="source.properties.url"
                placeholder="https://www.example.com"
                @blur="validateUrl"
                :prefix-icon="Link"
                clearable
              />
              <div v-if="urlError" class="error-tip">
                <el-icon><WarningFilled /></el-icon>
                {{ urlError }}
              </div>
            </el-form-item>

            <el-form-item v-if="source.type === 'video'" label="视频地址">
              <el-input
                v-model="source.properties.src"
                placeholder="视频文件路径或URL"
                :prefix-icon="VideoPlay"
                clearable
              />
            </el-form-item>

            <el-form-item v-if="source.type === 'image'" label="图片地址">
              <el-input
                v-model="source.properties.src"
                placeholder="图片文件路径或URL"
                :prefix-icon="Picture"
                clearable
              />
            </el-form-item>

            <el-form-item v-if="source.type === 'text'" label="文本内容">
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

      <!-- 位置与尺寸 -->
      <section class="prop-section">
        <div class="section-header">
          <el-icon :size="15"><Rank /></el-icon>
          <span>位置与尺寸</span>
          <div class="section-actions">
            <el-button text size="small" @click="centerSource">
              <el-icon><Aim /></el-icon> 居中
            </el-button>
            <el-button text size="small" @click="fillSource">
              <el-icon><FullScreen /></el-icon> 填满
            </el-button>
          </div>
        </div>
        <div class="section-content">
          <div class="position-grid">
            <div class="pos-item">
              <label>X 坐标</label>
              <el-input-number v-model="source.x" :min="0" :max="100" :step="1" size="small" controls-position="right" />
            </div>
            <div class="pos-item">
              <label>Y 坐标</label>
              <el-input-number v-model="source.y" :min="0" :max="100" :step="1" size="small" controls-position="right" />
            </div>
            <div class="pos-item">
              <label>宽度</label>
              <el-input-number v-model="source.width" :min="5" :max="100" :step="1" size="small" controls-position="right" />
            </div>
            <div class="pos-item">
              <label>高度</label>
              <el-input-number v-model="source.height" :min="5" :max="100" :step="1" size="small" controls-position="right" />
            </div>
            <div class="pos-item">
              <label>旋转</label>
              <el-input-number v-model="source.rotation" :min="-180" :max="180" :step="1" size="small" controls-position="right" />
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
      <section class="prop-section">
        <div class="section-header">
          <el-icon :size="15"><MagicStick /></el-icon>
          <span>滤镜效果</span>
          <div class="section-actions">
            <el-button text size="small" @click="resetFilters">
              <el-icon><RefreshLeft /></el-icon> 重置
            </el-button>
          </div>
        </div>
        <div class="section-content">
          <div class="filter-list">
            <div v-for="filter in filterOptions" :key="filter.key" class="filter-row">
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
        </div>
      </section>
    </div>

    <template #footer>
      <div class="dialog-footer">
        <el-button @click="visible = false" round>取消</el-button>
        <el-button type="primary" @click="handleSave" round>
          <el-icon><Check /></el-icon>
          <span>保存</span>
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, computed } from 'vue';
import {
  Setting, Close, EditPen, Link, VideoPlay, Picture,
  WarningFilled, Rank, Aim, FullScreen, MagicStick,
  RefreshLeft, Check
} from '@element-plus/icons-vue';
import { useCanvasStore } from '@/stores/canvasStore';
import { FILTER_OPTIONS, SOURCE_TYPE_LABELS } from '@/constants/canvasSourceTypes';

const canvasStore = useCanvasStore();

const visible = ref(false);
const sourceId = ref(null);
const urlError = ref('');

const source = computed(() => {
  if (!sourceId.value) return null;
  return canvasStore.sources.find(s => s.id === sourceId.value);
});

const typeLabel = computed(() => {
  if (!source.value) return '';
  return SOURCE_TYPE_LABELS[source.value.type] || source.value.type;
});

const opacityPercent = computed({
  get: () => source.value ? Math.round(source.value.opacity * 100) : 100,
  set: (val) => {
    if (source.value) {
      source.value.opacity = val / 100;
    }
  }
});

const filterOptions = FILTER_OPTIONS;

function open(sourceIdParam) {
  sourceId.value = sourceIdParam;
  urlError.value = '';
  visible.value = true;
}

function validateUrl() {
  if (!source.value || source.value.type !== 'webpage') return;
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
  if (source.value) {
    canvasStore.resetFilters(source.value.id);
  }
}

function centerSource() {
  if (!source.value) return;
  source.value.x = (100 - source.value.width) / 2;
  source.value.y = (100 - source.value.height) / 2;
}

function fillSource() {
  if (!source.value) return;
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
  overflow-y: auto;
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

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 14px 20px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  background: rgba(0, 0, 0, 0.02);
}
</style>
