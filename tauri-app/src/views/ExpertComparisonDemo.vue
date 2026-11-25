<template>
  <div class="expert-comparison-demo">
    <div class="demo-header">
      <h1>🎯 专家动作比对系统 - 演示</h1>
      <p>AI动作识别 + 专家库比对 + 实时修正提示</p>
    </div>

    <div class="demo-content">
      <!-- 左侧：专家库管理 -->
      <div class="demo-section">
        <h2>📚 专家动作库</h2>
        <ExpertLibraryPanel />
      </div>

      <!-- 中间：视频预览与骨骼对比 -->
      <div class="demo-section">
        <h2>📹 视频预览</h2>
        <div class="video-preview">
          <div class="video-placeholder">
            <p>摄像头视频流将显示在这里</p>
            <p class="hint">
              需要启用姿态检测才能看到骨骼叠加
            </p>
          </div>
          <SkeletonComparisonOverlay
            v-if="demoKeypoints.length > 0"
            :current-keypoints="demoKeypoints"
            :standard-keypoints="standardKeypoints"
            :deviation-details="deviationDetails"
            :width="640"
            :height="480"
          />
        </div>
        <div class="demo-controls">
          <button @click="startDemo">
            开始演示
          </button>
          <button @click="stopDemo">
            停止演示
          </button>
          <button @click="loadDemoScenario">
            加载演示场景
          </button>
        </div>
      </div>

      <!-- 右侧：偏差显示 -->
      <div class="demo-section">
        <h2>📊 实时偏差分析</h2>
        <DeviationDisplay
          :current-deviation="demoDeviation"
          :current-step-index="currentStepIndex"
        />
      </div>
    </div>

    <div class="demo-footer">
      <p>💡 提示：完整功能请在"智能视觉分析"窗口中使用"专家比对"模式</p>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import ExpertLibraryPanel from '@/components/ExpertLibraryPanel.vue'
import DeviationDisplay from '@/components/DeviationDisplay.vue'
import SkeletonComparisonOverlay from '@/components/SkeletonComparisonOverlay.vue'
import { getExpertLibrary } from '@/services/expertLibrary'
import { DeviationCalculator } from '@/services/deviationCalculator'

const demoKeypoints = ref([])
const standardKeypoints = ref([])
const deviationDetails = ref([])
const demoDeviation = ref(null)
const currentStepIndex = ref(0)

let demoInterval = null
const expertLibrary = getExpertLibrary()
const calculator = new DeviationCalculator()

function startDemo() {
  // 模拟关键点数据
  demoInterval = setInterval(() => {
    // 生成模拟的当前关键点（带有一些随机偏差）
    const scenario = expertLibrary.getActiveScenario()
    if (scenario && scenario.steps.length > 0) {
      const step = scenario.steps[currentStepIndex.value]
      const standard = step.standardPose.keypoints

      demoKeypoints.value = standard.map(kp => ({
        x: kp.x + (Math.random() - 0.5) * 30,
        y: kp.y + (Math.random() - 0.5) * 30,
        confidence: 0.8 + Math.random() * 0.2,
        name: kp.name
      }))

      standardKeypoints.value = standard

      // 计算偏差
      const deviation = calculator.calculateDeviation(demoKeypoints.value, step)
      demoDeviation.value = deviation
      deviationDetails.value = deviation.deviationDetails
    }
  }, 200)
}

function stopDemo() {
  if (demoInterval) {
    clearInterval(demoInterval)
    demoInterval = null
  }
  demoKeypoints.value = []
  demoDeviation.value = null
}

function loadDemoScenario() {
  // 激活第一个场景
  const scenarios = expertLibrary.getScenarios()
  if (scenarios.length > 0) {
    expertLibrary.setActiveScenario(scenarios[0].id)
    currentStepIndex.value = 0
  }
}

onMounted(() => {
  loadDemoScenario()
})
</script>

<style lang="scss" scoped>
.expert-comparison-demo {
  padding: 20px;
  background: var(--oem-app-bg, #05070C);
  min-height: 100vh;
  color: var(--oem-text, #D6DFE9);
}

.demo-header {
  text-align: center;
  margin-bottom: 30px;

  h1 {
    font-size: 28px;
    margin-bottom: 10px;
    color: #FFFFFF;
  }

  p {
    font-size: 14px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.demo-content {
  display: grid;
  grid-template-columns: 1fr 1.5fr 1fr;
  gap: 20px;
  margin-bottom: 30px;
}

.demo-section {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  padding: 16px;

  h2 {
    font-size: 18px;
    margin-bottom: 16px;
    color: #06B6D4;
  }
}

.video-preview {
  position: relative;
  width: 100%;
  height: 480px;
  background: #000;
  border-radius: 6px;
  overflow: hidden;
  margin-bottom: 16px;
}

.video-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--oem-text-dim, #7D8DA1);

  p {
    margin: 8px 0;
  }

  .hint {
    font-size: 12px;
    color: #4ECDC4;
  }
}

.demo-controls {
  display: flex;
  gap: 10px;

  button {
    flex: 1;
    padding: 10px;
    background: var(--oem-border, #1B2432);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: var(--oem-border, #1B2432);
      border-color: #06B6D4;
    }
  }
}

.demo-footer {
  text-align: center;
  padding: 16px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 6px;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 13px;
}
</style>
