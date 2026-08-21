<template>
  <div class="mindmap-core" :class="{ editable }">
    <div v-if="editable" class="core-toolbar">
      <el-button-group>
        <el-button size="small" @click="addChildSelected" title="插入下级主题 (Tab)"><el-icon><Plus /></el-icon> 下级</el-button>
        <el-button size="small" @click="addSiblingSelected" title="插入同级主题 (Enter)"><el-icon><CirclePlus /></el-icon> 同级</el-button>
        <el-button size="small" @click="editSelected" title="编辑 (F2)"><el-icon><EditPen /></el-icon> 编辑</el-button>
        <el-button size="small" type="danger" plain @click="removeSelected" title="删除 (Delete)"><el-icon><Delete /></el-icon> 删除</el-button>
      </el-button-group>
      <el-divider direction="vertical" />
      <el-button-group>
        <el-button size="small" @click="zoomIn"><el-icon><ZoomIn /></el-icon></el-button>
        <el-button size="small" disabled><span class="zoom-text">{{ Math.round(zoom * 100) }}%</span></el-button>
        <el-button size="small" @click="zoomOut"><el-icon><ZoomOut /></el-icon></el-button>
        <el-button size="small" @click="fitToScreen" title="适应屏幕"><el-icon><FullScreen /></el-icon></el-button>
      </el-button-group>
      <el-divider direction="vertical" />
      <el-button-group>
        <el-button size="small" @click="toggleTheme"><el-icon><Brush /></el-icon> 样式</el-button>
        <el-button size="small" @click="undo" :disabled="!canUndo" title="撤销"><el-icon><RefreshLeft /></el-icon></el-button>
      </el-button-group>
      <el-divider direction="vertical" />
      <el-button-group>
        <el-button size="small" @click="importMindmap" title="导入文件"><el-icon><FolderOpened /></el-icon> 导入</el-button>
        <el-button size="small" @click="exportJSON"><el-icon><Download /></el-icon> JSON</el-button>
        <el-button size="small" @click="exportSVG"><el-icon><Download /></el-icon> SVG</el-button>
        <el-button size="small" @click="exportPNG"><el-icon><Download /></el-icon> PNG</el-button>
        <el-button size="small" type="success" @click="save"><el-icon><DocumentChecked /></el-icon> 完成</el-button>
      </el-button-group>
    </div>

    <div
      ref="viewportRef"
      class="core-viewport"
      tabindex="0"
      @wheel.prevent="onWheel"
      @mousedown="onViewportMouseDown"
      @keydown="onKeyDown"
    >
      <svg ref="svgRef" class="core-svg" @click="onSvgClick" @dblclick="onSvgDblClick">
        <g :transform="`translate(${panX},${panY}) scale(${zoom})`">
          <path
            v-for="(e, i) in layout.edges"
            :key="'e' + i"
            :d="edgePath(e)"
            :stroke="palette[e.depth % palette.length]"
            stroke-width="2"
            fill="none"
            opacity="0.7"
          />
          <g
            v-for="n in layout.nodes"
            :key="n.node.id"
            :transform="`translate(${n.cx},${n.cy})`"
            class="mm-node"
            :class="{ selected: n.node.id === selectedId }"
            @click.stop="selectNode(n.node)"
            @dblclick="onNodeDblClick(n.node, $event)"
          >
            <rect
              :x="-n.w / 2"
              :y="-n.h / 2"
              :width="n.w"
              :height="n.h"
              rx="6"
              :fill="palette[n.depth % palette.length]"
              :stroke="n.node.id === selectedId ? '#ffffff' : 'rgba(0,0,0,0.2)'"
              :stroke-width="n.node.id === selectedId ? 2 : 1"
            />
            <text
              text-anchor="middle"
              dominant-baseline="central"
              font-size="14"
              fill="#ffffff"
              style="pointer-events: none; user-select: none"
            >{{ n.node.topic }}</text>
            <g
              v-if="n.node.children && n.node.children.length"
              :transform="`translate(${n.dir * n.w / 2},0)`"
              class="fold-btn"
              @click.stop="toggleExpand(n.node)"
            >
              <circle r="9" fill="#ffffff" stroke="#888" stroke-width="1" />
              <text text-anchor="middle" dominant-baseline="central" font-size="13" fill="#333" style="pointer-events:none">{{ n.node.expanded === false ? '+' : '−' }}</text>
            </g>
          </g>
        </g>
      </svg>
      <input
        v-if="editingId"
        ref="editInputRef"
        v-model="editingText"
        class="mm-edit-overlay"
        :style="editOverlayStyle"
        @blur="commitEdit"
        @keydown.enter.prevent="commitEdit"
        @keydown.esc.prevent="cancelEdit"
        @mousedown.stop
      />
      <div v-if="editable" class="core-hint">双击编辑 · Tab 下级 · Enter 同级 · Del 删除 · 滚轮缩放 · 拖拽平移</div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount, nextTick } from 'vue'
import { ElMessage } from 'element-plus'
import {
  Plus, CirclePlus, EditPen, Delete, ZoomIn, ZoomOut, FullScreen,
  Brush, RefreshLeft, Download, DocumentChecked, FolderOpened
} from '@element-plus/icons-vue'
import { createEmptyMindmap, inferAndConvert, readMindmapFile } from '@/utils/mindmapConverter'

interface MindNode {
  topic: string
  id: string
  children?: MindNode[]
  expanded?: boolean
}
interface MindData { nodeData: MindNode }

const props = withDefaults(defineProps<{
  modelValue?: MindData | null
  editable?: boolean
}>(), { modelValue: null, editable: false })

const emit = defineEmits<{ 'update:modelValue': [data: MindData]; 'save': [data: MindData]; 'request-edit': [] }>()

const NODE_H = 34
const MIN_W = 72
const LEVEL_GAP = 64
const SIB_GAP = 12
const CHAR_W = 16

const THEMES: string[][] = [
  ['#E73A3A', '#F88747', '#E6A23C', '#67C23A', '#409EFF', '#9254DE'],
  ['#4ECDC4', '#FF6B6B', '#FFE66D', '#1A535C', '#F7FFF7', '#FF9F1C']
]
const themeIdx = ref(0)
const palette = computed(() => THEMES[themeIdx.value])

const viewportRef = ref<HTMLDivElement | null>(null)
const svgRef = ref<SVGSVGElement | null>(null)
const editInputRef = ref<HTMLInputElement | null>(null)

const rootData = ref<MindData>(cloneData(props.modelValue) || createEmptyMindmap('中心主题'))
const selectedId = ref<string>(rootData.value.nodeData.id)
const editingId = ref<string | null>(null)
const editingText = ref('')
const zoom = ref(1)
const panX = ref(0)
const panY = ref(0)

const history: string[] = []
const canUndo = ref(false)

function cloneData(d: MindData | null): MindData | null {
  if (!d || !d.nodeData) return null
  try { return JSON.parse(JSON.stringify(d)) } catch { return null }
}
function genId(): string { return `mm_${Date.now()}_${Math.random().toString(36).slice(2, 8)}` }
function ensureNode(n: MindNode) { if (!n.children) n.children = []; if (n.expanded === undefined) n.expanded = true }

function nodeWidth(n: MindNode): number { return Math.max(MIN_W, (n.topic || '').length * CHAR_W + 28) }

function measure(n: MindNode, memo: Map<string, number>): number {
  if (memo.has(n.id)) return memo.get(n.id)!
  let h = NODE_H
  if (n.expanded !== false && n.children && n.children.length) {
    let sum = 0
    for (const c of n.children) sum += measure(c, memo)
    sum += (n.children.length - 1) * SIB_GAP
    h = Math.max(NODE_H, sum)
  }
  memo.set(n.id, h)
  return h
}

interface PlacedNode { node: MindNode; cx: number; cy: number; w: number; h: number; dir: number; depth: number }
interface Edge { from: { x: number; y: number }; to: { x: number; y: number }; dir: number; depth: number }

function placeGroup(children: MindNode[], pCx: number, pCy: number, pW: number, dir: number, depth: number, out: { nodes: PlacedNode[]; edges: Edge[] }, memo: Map<string, number>) {
  if (!children.length) return
  let total = 0
  for (const c of children) total += measure(c, memo)
  total += (children.length - 1) * SIB_GAP
  let top = pCy - total / 2
  for (const c of children) {
    const ch = measure(c, memo)
    const cw = nodeWidth(c)
    const ccx = pCx + dir * (pW / 2 + LEVEL_GAP + cw / 2)
    const ccy = top + ch / 2
    place(c, ccx, ccy, dir, depth, out, memo)
    out.edges.push({ from: { x: pCx + dir * pW / 2, y: pCy }, to: { x: ccx - dir * cw / 2, y: ccy }, dir, depth })
    top += ch + SIB_GAP
  }
}

function place(n: MindNode, cx: number, cy: number, dir: number, depth: number, out: { nodes: PlacedNode[]; edges: Edge[] }, memo: Map<string, number>) {
  const w = nodeWidth(n)
  out.nodes.push({ node: n, cx, cy, w, h: NODE_H, dir, depth })
  if (n.expanded !== false && n.children && n.children.length) {
    placeGroup(n.children, cx, cy, w, dir, depth + 1, out, memo)
  }
}

const layout = computed(() => {
  const out = { nodes: [] as PlacedNode[], edges: [] as Edge[] }
  const memo = new Map<string, number>()
  const root = rootData.value.nodeData
  const rw = nodeWidth(root)
  out.nodes.push({ node: root, cx: 0, cy: 0, w: rw, h: NODE_H, dir: 1, depth: 0 })
  if (root.expanded !== false && root.children && root.children.length) {
    const mid = Math.ceil(root.children.length / 2)
    const left = root.children.slice(0, mid)
    const right = root.children.slice(mid)
    placeGroup(left, 0, 0, rw, -1, 1, out, memo)
    placeGroup(right, 0, 0, rw, 1, 1, out, memo)
  }
  return out
})

const editOverlayStyle = computed(() => {
  if (!editingId.value) return { display: 'none' }
  const n = layout.value.nodes.find(x => x.node.id === editingId.value)
  if (!n) return { display: 'none' }
  const left = panX.value + n.cx * zoom.value - (n.w * zoom.value) / 2
  const top = panY.value + n.cy * zoom.value - (n.h * zoom.value) / 2
  return {
    left: left + 'px',
    top: top + 'px',
    width: n.w * zoom.value + 'px',
    height: n.h * zoom.value + 'px',
    fontSize: 14 * zoom.value + 'px'
  }
})

function edgePath(e: Edge): string {
  const { from, to } = e
  const mx = (from.x + to.x) / 2
  return `M ${from.x} ${from.y} C ${mx} ${from.y}, ${mx} ${to.y}, ${to.x} ${to.y}`
}

function emitUpdate() {
  emit('update:modelValue', JSON.parse(JSON.stringify(rootData.value)))
}

function pushHistory() {
  history.push(JSON.stringify(rootData.value))
  if (history.length > 50) history.shift()
  canUndo.value = true
}

function selectNode(n: MindNode) { selectedId.value = n.id }

function findParent(root: MindNode, id: string, parent: MindNode | null = null): { parent: MindNode; index: number } | null {
  if (root.children) {
    for (let i = 0; i < root.children.length; i++) {
      if (root.children[i].id === id) return { parent: root, index: i }
      const r = findParent(root.children[i], id, root)
      if (r) return r
    }
  }
  return null
}

function findNode(root: MindNode, id: string): MindNode | null {
  if (root.id === id) return root
  if (root.children) for (const c of root.children) { const r = findNode(c, id); if (r) return r }
  return null
}

function addChildSelected() {
  const n = findNode(rootData.value.nodeData, selectedId.value)
  if (!n) return
  pushHistory()
  ensureNode(n)
  const child: MindNode = { topic: '子主题', id: genId(), children: [], expanded: true }
  n.children!.push(child)
  n.expanded = true
  selectedId.value = child.id
  emitUpdate()
  if (props.editable) startEdit(child)
  nextTick(() => fitToScreen())
}

function addSiblingSelected() {
  const r = findParent(rootData.value.nodeData, selectedId.value)
  if (!r) { addChildSelected(); return }
  pushHistory()
  const sib: MindNode = { topic: '同级主题', id: genId(), children: [], expanded: true }
  r.parent.children!.splice(r.index + 1, 0, sib)
  selectedId.value = sib.id
  emitUpdate()
  if (props.editable) startEdit(sib)
  nextTick(() => fitToScreen())
}

function removeSelected() {
  const r = findParent(rootData.value.nodeData, selectedId.value)
  if (!r) { ElMessage.warning('不能删除中心主题'); return }
  pushHistory()
  r.parent.children!.splice(r.index, 1)
  selectedId.value = r.parent.id
  emitUpdate()
  nextTick(() => fitToScreen())
}

function toggleExpand(n: MindNode) { n.expanded = n.expanded === false ? true : false; emitUpdate() }

function onNodeDblClick(n: MindNode, e: MouseEvent) {
  if (props.editable) { e.stopPropagation(); startEdit(n) }
  else { e.stopPropagation(); emit('request-edit') }
}

function startEdit(n: MindNode) {
  if (!props.editable) return
  editingId.value = n.id
  editingText.value = n.topic
  selectedId.value = n.id
  nextTick(() => { editInputRef.value?.focus(); editInputRef.value?.select() })
}
function commitEdit() {
  if (!editingId.value) return
  const n = findNode(rootData.value.nodeData, editingId.value)
  if (n) { pushHistory(); n.topic = editingText.value.trim() || '未命名'; emitUpdate() }
  editingId.value = null
}
function cancelEdit() { editingId.value = null }

function editSelected() { const n = findNode(rootData.value.nodeData, selectedId.value); if (n) startEdit(n) }

function onWheel(e: WheelEvent) {
  const factor = e.deltaY < 0 ? 1.1 : 0.9
  const nz = Math.min(3, Math.max(0.3, zoom.value * factor))
  if (viewportRef.value) {
    const rect = viewportRef.value.getBoundingClientRect()
    const mx = e.clientX - rect.left
    const my = e.clientY - rect.top
    panX.value = mx - (mx - panX.value) * (nz / zoom.value)
    panY.value = my - (my - panY.value) * (nz / zoom.value)
  }
  zoom.value = nz
}

let panning = false
let panStart = { x: 0, y: 0, px: 0, py: 0 }
function onViewportMouseDown(e: MouseEvent) {
  if ((e.target as Element).closest('.mm-node')) return
  panning = true
  panStart = { x: e.clientX, y: e.clientY, px: panX.value, py: panY.value }
  window.addEventListener('mousemove', onPanMove)
  window.addEventListener('mouseup', onPanUp)
}
function onPanMove(e: MouseEvent) {
  if (!panning) return
  panX.value = panStart.px + (e.clientX - panStart.x)
  panY.value = panStart.py + (e.clientY - panStart.y)
}
function onPanUp() { panning = false; window.removeEventListener('mousemove', onPanMove); window.removeEventListener('mouseup', onPanUp) }

function onSvgClick() { if (!panning) selectedId.value = rootData.value.nodeData.id }
function onSvgDblClick(e: MouseEvent) { if (!props.editable) { e.stopPropagation(); emit('request-edit') } }

function onKeyDown(e: KeyboardEvent) {
  if (!props.editable) return
  if (editingId.value) return
  if (e.key === 'Tab') { e.preventDefault(); addChildSelected() }
  else if (e.key === 'Enter') { e.preventDefault(); addSiblingSelected() }
  else if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); removeSelected() }
  else if (e.key === 'F2') { e.preventDefault(); editSelected() }
}

function zoomIn() { zoom.value = Math.min(3, zoom.value * 1.15) }
function zoomOut() { zoom.value = Math.max(0.3, zoom.value / 1.15) }
function fitToScreen() {
  const vp = viewportRef.value
  if (!vp || !layout.value.nodes.length) return
  const ns = layout.value.nodes
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity
  for (const n of ns) {
    minX = Math.min(minX, n.cx - n.w / 2); maxX = Math.max(maxX, n.cx + n.w / 2)
    minY = Math.min(minY, n.cy - n.h / 2); maxY = Math.max(maxY, n.cy + n.h / 2)
  }
  const bw = maxX - minX, bh = maxY - minY
  const z = Math.min(vp.clientWidth / (bw + 80), vp.clientHeight / (bh + 80))
  zoom.value = Math.min(3, Math.max(0.3, z))
  panX.value = vp.clientWidth / 2 - (minX + bw / 2) * zoom.value
  panY.value = vp.clientHeight / 2 - (minY + bh / 2) * zoom.value
}

function toggleTheme() { themeIdx.value = (themeIdx.value + 1) % THEMES.length }

function undo() {
  if (!history.length) return
  const prev = history.pop()!
  rootData.value = JSON.parse(prev)
  canUndo.value = history.length > 0
  emitUpdate()
}

function save() { commitEdit(); emit('save', JSON.parse(JSON.stringify(rootData.value))) }

function download(filename: string, content: string, type: string) {
  const blob = new Blob([content], { type })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url; a.download = filename; a.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}
async function importMindmap() {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = '.json,.mm,.xml,.xmind'
  input.onchange = async () => {
    const f = input.files?.[0]
    if (!f) return
    try {
      const { content, ext } = await readMindmapFile(f)
      const d = await inferAndConvert(content, ext)
      pushHistory()
      rootData.value = JSON.parse(JSON.stringify(d))
      selectedId.value = rootData.value.nodeData.id
      emitUpdate()
      nextTick(() => fitToScreen())
      ElMessage.success('导入成功')
    } catch (e: any) { ElMessage.error('导入失败: ' + (e?.message || e)) }
  }
  input.click()
}
function exportJSON() { download(`mindmap_${Date.now()}.json`, JSON.stringify(rootData.value, null, 2), 'application/json') }
function getSvgString(): string {
  const svg = svgRef.value
  if (!svg) return ''
  const ns = layout.value.nodes
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity
  for (const n of ns) { minX = Math.min(minX, n.cx - n.w / 2); maxX = Math.max(maxX, n.cx + n.w / 2); minY = Math.min(minY, n.cy - n.h / 2); maxY = Math.max(maxY, n.cy + n.h / 2) }
  const w = maxX - minX + 40, h = maxY - minY + 40
  const clone = svg.cloneNode(true) as SVGSVGElement
  clone.setAttribute('width', String(w)); clone.setAttribute('height', String(h))
  clone.setAttribute('viewBox', `${minX - 20} ${minY - 20} ${w} ${h}`)
  const g = clone.querySelector('g')
  if (g) g.setAttribute('transform', 'translate(0,0) scale(1)')
  return clone.outerHTML
}
function exportSVG() { download(`mindmap_${Date.now()}.svg`, getSvgString(), 'image/svg+xml') }
function exportPNG() {
  const str = getSvgString()
  const img = new Image()
  img.onload = () => {
    const canvas = document.createElement('canvas')
    canvas.width = img.width; canvas.height = img.height
    const ctx = canvas.getContext('2d')!
    ctx.drawImage(img, 0, 0)
    canvas.toBlob(b => { if (b) { const url = URL.createObjectURL(b); const a = document.createElement('a'); a.href = url; a.download = `mindmap_${Date.now()}.png`; a.click(); setTimeout(() => URL.revokeObjectURL(url), 1000) } })
  }
  img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(str)
}

watch(() => props.modelValue, (v) => {
  const c = cloneData(v)
  if (c) { rootData.value = c; if (!selectedId.value || !findNode(rootData.value.nodeData, selectedId.value)) selectedId.value = rootData.value.nodeData.id }
})

let resizeObserver: ResizeObserver | null = null
onMounted(() => {
  nextTick(() => fitToScreen())
  setTimeout(() => fitToScreen(), 350)
  if (viewportRef.value) {
    resizeObserver = new ResizeObserver(() => fitToScreen())
    resizeObserver.observe(viewportRef.value)
  }
})
onBeforeUnmount(() => { window.removeEventListener('mousemove', onPanMove); window.removeEventListener('mouseup', onPanUp); resizeObserver?.disconnect() })

defineExpose({ addChildSelected, addSiblingSelected, removeSelected, editSelected, fitToScreen, save })
</script>

<style scoped lang="scss">
.mindmap-core {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #f7f8fa;
  overflow: hidden;
}
.core-toolbar {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 6px 10px;
  background: #fff;
  border-bottom: 1px solid #e4e7ed;
  flex-wrap: wrap;
  .zoom-text { font-size: 12px; min-width: 42px; display: inline-block; text-align: center; }
}
.core-viewport {
  flex: 1;
  position: relative;
  overflow: hidden;
  cursor: grab;
  outline: none;
  &:active { cursor: grabbing; }
}
.core-svg {
  width: 100%;
  height: 100%;
  display: block;
}
.mm-node { cursor: pointer; }
.mm-node.selected rect { filter: drop-shadow(0 0 4px rgba(64, 158, 255, 0.8)); }
.fold-btn { cursor: pointer; }
.fold-btn:hover circle { fill: #f0f0f0; }
.mm-edit-overlay {
  position: absolute;
  border: 2px solid #409eff;
  border-radius: 4px;
  text-align: center;
  outline: none;
  box-sizing: border-box;
  z-index: 10;
  background: #fff;
  color: #333;
  padding: 0;
}
.core-hint {
  position: absolute;
  bottom: 8px;
  left: 50%;
  transform: translateX(-50%);
  font-size: 12px;
  color: #909399;
  background: rgba(255, 255, 255, 0.85);
  padding: 3px 10px;
  border-radius: 4px;
  pointer-events: none;
}
</style>
