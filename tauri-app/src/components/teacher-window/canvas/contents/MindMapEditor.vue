<template>
  <div class="mindmap-editor-container">
    <MindmapCore v-model="data" :editable="true" @save="onSave" />
  </div>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue'
import MindmapCore from './MindmapCore.vue'
import { createEmptyMindmap } from '@/utils/mindmapConverter'

interface MindNode { topic: string; id: string; children?: MindNode[]; expanded?: boolean }
interface MindData { nodeData: MindNode }

const props = defineProps<{ initialData?: MindData | null }>()
const emit = defineEmits<{ save: [data: MindData]; close: [] }>()

function clone(d: any): MindData | null {
  if (!d || !d.nodeData) return null
  try { return JSON.parse(JSON.stringify(d)) } catch { return null }
}

const data = ref<MindData>(clone(props.initialData) || createEmptyMindmap('中心主题'))

watch(() => props.initialData, (v) => {
  const c = clone(v)
  if (c) data.value = c
})

function onSave(d: MindData) { emit('save', d) }
</script>

<style scoped lang="scss">
.mindmap-editor-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
</style>
