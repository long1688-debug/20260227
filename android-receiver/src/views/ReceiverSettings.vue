<template>
  <div class="settings-view">
    <div class="settings-header">
      <button class="back-btn" @click="goBack">返回</button>
      <h1>接收端设置</h1>
    </div>

    <div class="settings-content">
      <el-form :model="form" label-width="120px" class="settings-form">
        <el-form-item label="教师端 IP">
          <el-input v-model="form.server_ip" placeholder="请输入教师端 IP" />
        </el-form-item>

        <el-form-item label="教师端端口">
          <el-input-number v-model="form.server_port" :min="1" :max="65535" />
        </el-form-item>

        <el-form-item label="接收端 ID">
          <el-input v-model="form.receiver_id" placeholder="请输入接收端 ID" />
        </el-form-item>

        <el-form-item label="自动发现">
          <el-switch v-model="form.auto_discover" />
        </el-form-item>

        <el-form-item label="开机自启">
          <el-switch v-model="form.auto_start" />
        </el-form-item>

        <el-form-item label="硬件解码">
          <el-select v-model="form.hardware_decode">
            <el-option label="自动" value="auto" />
            <el-option label="MediaCodec 硬解" value="mediacodec" />
            <el-option label="软解" value="none" />
          </el-select>
        </el-form-item>
      </el-form>

      <div class="settings-actions">
        <el-button type="primary" @click="saveConfig">保存</el-button>
        <el-button @click="resetConfig">重置默认</el-button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useRouter } from 'vue-router';
import { ElMessage } from 'element-plus';
import { useReceiverStore } from '../stores/receiverStore';
import { DEFAULT_CONFIG, type ReceiverConfig } from '../types/receiver';
import { ConfigPlugin } from '../plugins/capacitor-plugins';

const router = useRouter();
const store = useReceiverStore();

const form = ref<ReceiverConfig>({ ...DEFAULT_CONFIG });

onMounted(async () => {
  try {
    const result = await ConfigPlugin.get({ key: 'receiver_config' });
    if (result.value) {
      form.value = JSON.parse(result.value);
    }
  } catch (e) {
    console.warn('[设置] 加载配置失败，使用默认配置', e);
    form.value = { ...DEFAULT_CONFIG };
  }
});

function goBack() {
  router.push('/receiver');
}

async function saveConfig() {
  try {
    await ConfigPlugin.set({ key: 'receiver_config', value: JSON.stringify(form.value) });
    store.updateConfig(form.value);
    ElMessage.success('配置已保存');
  } catch (e) {
    console.error('[设置] 保存失败', e);
    ElMessage.error('保存失败');
  }
}

function resetConfig() {
  form.value = { ...DEFAULT_CONFIG };
}
</script>

<style scoped>
.settings-view {
  width: 100%;
  height: 100%;
  background: #f5f5f5;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
}

.settings-header {
  display: flex;
  align-items: center;
  padding: 16px 20px;
  background: #fff;
  border-bottom: 1px solid #e0e0e0;
}

.back-btn {
  margin-right: 16px;
  padding: 8px 16px;
  background: #409eff;
  color: #fff;
  border: none;
  border-radius: 4px;
  font-size: 14px;
}

.back-btn:active {
  background: #3a8ee6;
}

.settings-header h1 {
  font-size: 18px;
  color: #333;
}

.settings-content {
  flex: 1;
  padding: 20px;
  max-width: 600px;
  margin: 0 auto;
  width: 100%;
}

.settings-form {
  background: #fff;
  padding: 20px;
  border-radius: 8px;
}

.settings-actions {
  margin-top: 20px;
  display: flex;
  gap: 12px;
  justify-content: center;
}
</style>
