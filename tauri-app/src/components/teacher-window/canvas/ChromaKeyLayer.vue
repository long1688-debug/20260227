<template>
  <!--
    🎬 蓝绿背景抠像覆盖层
    与被抠像的画面元素严格对齐，用 canvas 逐像素把键控色（绿幕/蓝幕）变透明。
    为什么必须是 canvas：
      1) CSS 滤镜做不了按像素抠像；
      2) 录制走 regionStreamComposer，只合成「视频展示区域」内的 video/img/canvas，
         而且它直接 drawImage 原始元素，canvas 的透明通道能被如实合成进录制。
  -->
  <canvas
    ref="canvasRef"
    class="chroma-key-layer"
  />
</template>

<script setup>
/**
 * 蓝绿背景抠像（色键 / Chroma Key）覆盖层
 *
 * 用法：放在「画面元素所在容器」（position: relative，例如 .media-content-wrapper）内，
 *       组件会自己找容器里的 video/img/canvas 作为抠像输入，并把原元素临时隐藏（visibility: hidden），
 *       隐藏的元素不会被 regionStreamComposer 合成，因此屏幕上和录制里看到的都是抠像后的画面。
 *
 * 参数来源：source.filters.chromaKey = { enabled, color, similarity, blend }
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { ElMessage } from 'element-plus';

const props = defineProps({
  source: {
    type: Object,
    required: true
  },
  // 需要附加到抠像画布上的 CSS filter（保持与原始元素在屏幕上的观感一致）；
  // 注意 composer 录制时不带 CSS filter（与录制原始元素的行为一致）
  filterCSS: {
    type: String,
    default: 'none'
  }
});

// 处理分辨率上限（px）：逐像素计算，限制处理宽度以保证帧率（输出仍按设备像素放大绘制）
const MAX_PROCESS_WIDTH = 640;
// 抠像帧率上限：25fps 足够录制/预览使用，不必跟满 60Hz
const TARGET_FPS = 25;
// 找不到输入画面多久后提示一次（毫秒）：避免视频还在加载时误报
const NO_TARGET_WARN_DELAY = 3000;
// 抠像算法版本：2 = 主导度(超绿)算法；1/undefined = 旧的 RGB 距离算法（阈值过小，已废弃）
const CHROMA_KEY_ALGO = 2;
// 「一帧都没抠掉」持续多久后提示一次（毫秒）
const NO_EFFECT_WARN_DELAY = 2500;

const canvasRef = ref(null);

let rafId = null;
let lastFrameAt = 0;
let workCanvas = null;
let workCtx = null;
let hiddenEl = null;
let hiddenOriginalVisibility = '';
// 诊断用：长时间无输入画面 / 读不到像素 / 完全抠不到背景时，各给用户一次可见提示（避免"点了没反应"）
let noTargetSince = 0;
let noEffectSince = 0;
let warnedNoTarget = false;
let warnedReadFailure = false;
let warnedNoEffect = false;

const chromaConfig = computed(() => {
  const cfg = props.source?.filters?.chromaKey;
  if (!cfg || !cfg.enabled) {return null;}

  // 老数据（v1 = RGB 距离算法）兼容：那时 similarity*100 是距离阈值，
  // 0.2/0.4 这类取值在压缩过的幕布上根本抠不动，这里做一次等效换算，
  // 保证用户不重开属性对话框也能立刻看到抠像效果（对话框打开时会落库成新值）
  if (cfg.algo !== CHROMA_KEY_ALGO) {
    return {
      ...cfg,
      similarity: cfg.similarity <= 0.5 ? 0.6 : 0.7,
      algo: CHROMA_KEY_ALGO
    };
  }

  return cfg;
});

const enabled = computed(() => !!chromaConfig.value);

/** 数值裁剪 */
function clampNumber(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/** 解析键控颜色，支持 '0x00FF00' / '#00FF00' */
function parseKeyColor(color) {
  if (typeof color === 'string') {
    const hex = color.trim().replace(/^0x/i, '').replace(/^#/, '');
    if (hex.length === 6) {
      const value = parseInt(hex, 16);
      if (!Number.isNaN(value)) {
        return { r: (value >> 16) & 255, g: (value >> 8) & 255, b: value & 255 };
      }
    }
  }
  return { r: 0, g: 255, b: 0 };
}

/** 依据键控色判断「主通道」下标：绿幕 1(G)、蓝幕 2(B)、红幕 0(R) */
function resolveKeyChannel(key) {
  if (key.b > key.g && key.b > key.r) {return 2;}
  if (key.r > key.g && key.r > key.b) {return 0;}
  return 1;
}

/**
 * 就地修改 alpha：按「主通道主导度」判定（即绿幕抠像常用的 Ultra Green / 超绿思路）
 *
 * ⚠️ 不要改回「到 0x00FF00 的 RGB 欧氏距离」判定：
 *   视频经 H.264 压缩 + YUV→RGB 之后，绿幕像素很少等于精确的纯绿
 *   （实测常见 R 0~60 / G 170~230 / B 0~70），到 (0,255,0) 的欧氏距离普遍在 50~120，
 *   而 similarity=0.4 对应阈值只有 40 → 整块幕布判定为「不是背景」，一点都抠不掉，
 *   必须把滑块拉到 0.7 以上，那时人物边缘/阴影又会被吃掉。
 *
 * 主导度 = 主通道值 - 其他两通道中的较大者：
 *   纯绿幕 (20,200,30) → 200-30  = 170（很大 → 稳定抠掉）
 *   偏暗绿幕 (10,120,15) → 120-15 = 105（调高相似度即可抠掉）
 *   肤色/头发 (200,170,150) → 170-200 = -30（负值 → 完整保留）
 *   白墙 / 灰背景 → ≈0 → 保留（不会误抠）
 * 好处：与幕布明暗、深浅无关，压缩噪点不敏感。
 *
 * 相似度语义（与旧算法保持一致：**越大越容易抠掉**）：
 *   threshold = (1 - similarity) * 255 —— 主导度 ≥ threshold 判为背景。
 *   similarity 0.4 → 153、0.6 → 102、0.8 → 51。
 *   blend 为羽化带宽（主导度单位），越大人物边缘过渡越柔和。
 *
 * 同时做去溢色（despill）：把幕布反光造成的绿/蓝边压回中性色，
 * 否则即使背景抠干净了，人物边缘仍会有一圈荧光绿。
 */
function applyChromaKey(imageData, cfg, stats) {
  const data = imageData.data;
  const key = parseKeyColor(cfg.color);
  const similarity = clampNumber(Number.isFinite(cfg.similarity) ? cfg.similarity : 0.6, 0.01, 1);
  const blend = clampNumber(Number.isFinite(cfg.blend) ? cfg.blend : 0.1, 0, 0.5);

  const main = resolveKeyChannel(key);
  const otherA = main === 0 ? 1 : 0;
  const otherB = main === 2 ? 1 : 2;

  // 主导度阈值：≥ cut 完全透明，≤ keep 完全保留，中间线性羽化
  const cut = Math.round((1 - similarity) * 255);
  const feather = Math.max(1, Math.round(blend * 255));
  const keep = Math.max(0, cut - feather);
  const span = Math.max(1, cut - keep);
  // 去溢色上限：主通道最多允许高出次通道这么多（blend 越大去溢色越强）
  const spilCeil = Math.round(30 + blend * 150);

  for (let i = 0; i < data.length; i += 4) {
    const mainValue = data[i + main];
    const otherMax = Math.max(data[i + otherA], data[i + otherB]);
    const dominance = mainValue - otherMax;
    if (stats) {stats.total++;}

    // 去溢色：只作用于「已判定为背景（含羽化区）」的像素。
    // 若对所有偏绿像素都压，会把参数没调够时本该完整保留的幕布/绿色物体压成脏灰绿。
    if (dominance >= keep) {
      const ceil = otherMax + spilCeil;
      if (mainValue > ceil) {
        data[i + main] = ceil;
      }
    }

    if (dominance <= keep) {continue;}

    if (dominance >= cut) {
      data[i + 3] = 0;
      if (stats) {stats.keyed++;}
      continue;
    }

    const ratio = (dominance - keep) / span;
    data[i + 3] = Math.round(data[i + 3] * (1 - ratio));
  }

  return imageData;
}

/** 取出媒体元素的原始像素尺寸（video / img / canvas 通用） */
function getSourceSize(el) {
  if (el.tagName === 'VIDEO') {return { width: el.videoWidth, height: el.videoHeight };}
  if (el.tagName === 'IMG') {return { width: el.naturalWidth, height: el.naturalHeight };}
  return { width: el.width, height: el.height };
}

/** 让元素可被作为抠像输入（已渲染出画面、非隐藏、有尺寸） */
function isUsableTarget(el) {
  const style = window.getComputedStyle(el);
  if (style.display === 'none' || style.visibility === 'hidden') {return false;}
  if (parseFloat(style.opacity || '1') <= 0.02) {return false;}

  if (el.tagName === 'VIDEO') {
    return el.readyState >= 2 && el.videoWidth > 0 && el.videoHeight > 0;
  }
  if (el.tagName === 'IMG') {
    return el.complete && el.naturalWidth > 0 && el.naturalHeight > 0;
  }
  return el.width > 0 && el.height > 0;
}

// 容器里这些 canvas 是交互/提示层，绝不能作为抠像输入
// （批注画布、打点提示画布等：本来几乎全透明，拿它当输入会把画面抠成空白，而视频照旧显示）
const EXCLUDED_CANVAS_CLASSES = [
  'chroma-key-layer',
  'annotation-canvas',
  'marker-toast-canvas',
  'ptz-overlay-canvas'
];

/**
 * 在容器内寻找抠像输入元素
 *
 * 必须分优先级：video/img 是第一梯队，canvas 只在「画面本身就是一个 canvas」时才用
 * （典型场景：AI 抠像把 video 隐藏了，输出在 segmentation-canvas 上）。
 * 若混在一起按 DOM 顺序找，视频尚未就绪（readyState<2）时会退化到批注画布，
 * 结果就是「屏幕上还是原视频、抠像毫无反应」。
 */
function findTargetElement(host) {
  const self = canvasRef.value;
  const all = host.querySelectorAll('video, img, canvas');

  // 第一梯队：video / img（真实画面）
  for (const el of all) {
    if (el === self || el.tagName === 'CANVAS') {continue;}
    if (el === hiddenEl) {return el;} // 已被我们隐藏的元素仍可作为输入（visibility 不影响解码）
    if (isUsableTarget(el)) {return el;}
  }

  // 第二梯队：canvas（排除交互/提示画布，避免把画面抠成空白）
  for (const el of all) {
    if (el === self || el.tagName !== 'CANVAS') {continue;}
    if (EXCLUDED_CANVAS_CLASSES.some((cls) => el.classList.contains(cls))) {continue;}
    if (el === hiddenEl) {return el;}
    if (isUsableTarget(el)) {return el;}
  }

  return null;
}

/** 按照 object-fit 计算 drawImage 的源/目标矩形（与 regionStreamComposer 的映射逻辑一致） */
function computeFitMapping(el, destWidth, destHeight) {
  const size = getSourceSize(el);
  if (!size.width || !size.height) {return null;}

  const objectFit = window.getComputedStyle(el).objectFit || 'fill';
  const sourceWidth = size.width;
  const sourceHeight = size.height;

  if (objectFit === 'cover') {
    const scale = Math.max(destWidth / sourceWidth, destHeight / sourceHeight);
    const cropWidth = destWidth / scale;
    const cropHeight = destHeight / scale;
    return {
      sx: (sourceWidth - cropWidth) / 2,
      sy: (sourceHeight - cropHeight) / 2,
      sw: cropWidth,
      sh: cropHeight,
      dx: 0,
      dy: 0,
      dw: destWidth,
      dh: destHeight
    };
  }

  if (objectFit === 'contain' || objectFit === 'scale-down') {
    const scale = objectFit === 'scale-down'
      ? Math.min(1, destWidth / sourceWidth, destHeight / sourceHeight)
      : Math.min(destWidth / sourceWidth, destHeight / sourceHeight);
    const drawWidth = sourceWidth * scale;
    const drawHeight = sourceHeight * scale;
    return {
      sx: 0,
      sy: 0,
      sw: sourceWidth,
      sh: sourceHeight,
      dx: (destWidth - drawWidth) / 2,
      dy: (destHeight - drawHeight) / 2,
      dw: drawWidth,
      dh: drawHeight
    };
  }

  // fill（默认）：拉伸铺满
  return { sx: 0, sy: 0, sw: sourceWidth, sh: sourceHeight, dx: 0, dy: 0, dw: destWidth, dh: destHeight };
}

/** 隐藏原始画面元素（它不会被合成进录制，取而代之的是抠像画布） */
function hideTargetElement(el) {
  if (hiddenEl === el) {return;}
  restoreTargetElement();
  hiddenEl = el;
  hiddenOriginalVisibility = el.style.visibility;
  el.style.visibility = 'hidden';
}

/** 还原原始画面元素 */
function restoreTargetElement() {
  if (!hiddenEl) {return;}
  hiddenEl.style.visibility = hiddenOriginalVisibility || '';
  hiddenEl = null;
  hiddenOriginalVisibility = '';
}

function clearLayer() {
  const canvas = canvasRef.value;
  if (!canvas) {return;}
  const ctx = canvas.getContext('2d');
  if (ctx) {ctx.clearRect(0, 0, canvas.width, canvas.height);}
}

/** 处理并绘制一帧 */
function renderFrame() {
  const canvas = canvasRef.value;
  if (!canvas) {return;}

  const host = canvas.parentElement;
  if (!host) {return;}

  const target = findTargetElement(host);
  if (!target) {
    // 视频还在加载时会短暂没有可用画面，连续一段时间都没有才提示，避免刷屏/误报
    const now = performance.now();
    if (!noTargetSince) {
      noTargetSince = now;
    } else if (!warnedNoTarget && now - noTargetSince > NO_TARGET_WARN_DELAY) {
      warnedNoTarget = true;
      console.warn('[抠像] 未找到可用的画面元素（video/img/canvas）');
      ElMessage.warning('背景抠像：未找到可用画面，请确认视频已加载/播放');
    }
    restoreTargetElement();
    clearLayer();
    return;
  }
  noTargetSince = 0;

  hideTargetElement(target);

  // 覆盖层与画面元素完全对齐（相对定位容器计算偏移）
  const hostRect = host.getBoundingClientRect();
  const targetRect = target.getBoundingClientRect();
  if (targetRect.width < 2 || targetRect.height < 2) {
    clearLayer();
    return;
  }

  const offsetLeft = targetRect.left - hostRect.left;
  const offsetTop = targetRect.top - hostRect.top;
  canvas.style.left = `${offsetLeft}px`;
  canvas.style.top = `${offsetTop}px`;
  canvas.style.width = `${targetRect.width}px`;
  canvas.style.height = `${targetRect.height}px`;
  if (canvas.style.filter !== props.filterCSS) {
    canvas.style.filter = props.filterCSS;
  }

  // 显示画布按设备像素绘制，保证清晰度
  const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
  const outputWidth = Math.max(2, Math.round(targetRect.width * dpr));
  const outputHeight = Math.max(2, Math.round(targetRect.height * dpr));
  if (canvas.width !== outputWidth || canvas.height !== outputHeight) {
    canvas.width = outputWidth;
    canvas.height = outputHeight;
  }

  // 处理画布（离屏）：限制处理分辨率，逐像素抠像后再放大绘制
  if (!workCanvas) {
    workCanvas = document.createElement('canvas');
    // 注意：只有离屏画布能用 willReadFrequently，DOM 里的画布用它会不被合成为图层（WebView2 限制）
    workCtx = workCanvas.getContext('2d', { willReadFrequently: true });
  }

  const processScale = Math.min(1, MAX_PROCESS_WIDTH / targetRect.width);
  const processWidth = Math.max(2, Math.round(targetRect.width * processScale));
  const processHeight = Math.max(2, Math.round(targetRect.height * processScale));
  if (workCanvas.width !== processWidth || workCanvas.height !== processHeight) {
    workCanvas.width = processWidth;
    workCanvas.height = processHeight;
  }

  const mapping = computeFitMapping(target, processWidth, processHeight);
  if (!mapping) {
    clearLayer();
    return;
  }

  workCtx.clearRect(0, 0, processWidth, processHeight);
  workCtx.drawImage(
    target,
    mapping.sx, mapping.sy, mapping.sw, mapping.sh,
    mapping.dx, mapping.dy, mapping.dw, mapping.dh
  );

  try {
    const imageData = workCtx.getImageData(0, 0, processWidth, processHeight);
    const frameStats = { total: 0, keyed: 0 };
    applyChromaKey(imageData, chromaConfig.value, frameStats);
    workCtx.putImageData(imageData, 0, 0);
    checkKeyEffectiveness(frameStats);
  } catch (error) {
    // 跨域素材（部分网络流）读像素会抛异常：退回显示未抠像的原始帧
    console.warn('[抠像] 无法读取画面像素，已退回原始画面:', error?.message || error);
    if (!warnedReadFailure) {
      warnedReadFailure = true;
      ElMessage.warning('背景抠像：该画面无法读取像素（跨域视频源），抠像不生效');
    }
  }

  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, outputWidth, outputHeight);
  ctx.drawImage(workCanvas, 0, 0, outputWidth, outputHeight);
}

/**
 * 参数自检：如果连续一段时间「一个像素都没抠掉」，说明相似度太低或抠像色选错了，
 * 给用户一次可见提示（否则就是"我打开了开关但画面毫无反应"）
 */
function checkKeyEffectiveness(stats) {
  if (!stats.total || warnedNoEffect) {return;}

  if (stats.keyed / stats.total >= 0.005) {
    noEffectSince = 0;
    return;
  }

  const now = performance.now();
  if (!noEffectSince) {
    noEffectSince = now;
  } else if (now - noEffectSince > NO_EFFECT_WARN_DELAY) {
    warnedNoEffect = true;
    console.warn('[抠像] 当前参数下几乎没有像素被判为幕布背景');
    ElMessage.warning('背景抠像：当前参数几乎抠不到幕布，请调高「相似度」（推荐 0.6~0.8）或确认抠像色');
  }
}

function frameLoop(now) {
  rafId = requestAnimationFrame(frameLoop);

  if (!enabled.value) {return;}
  if (now - lastFrameAt < 1000 / TARGET_FPS - 1) {return;}
  lastFrameAt = now;

  try {
    renderFrame();
  } catch (error) {
    console.warn('[抠像] 处理帧失败:', error);
  }
}

function startLoop() {
  if (rafId) {return;}
  lastFrameAt = 0;
  rafId = requestAnimationFrame(frameLoop);
}

function stopLoop() {
  if (rafId) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
}

watch(enabled, (value) => {
  if (value) {
    warnedNoTarget = false;
    warnedReadFailure = false;
    warnedNoEffect = false;
    noTargetSince = 0;
    noEffectSince = 0;
    startLoop();
  } else {
    stopLoop();
    restoreTargetElement();
    clearLayer();
  }
}, { immediate: true });

onBeforeUnmount(() => {
  stopLoop();
  restoreTargetElement();
  workCanvas = null;
  workCtx = null;
});
</script>

<style scoped>
.chroma-key-layer {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 5;
}
</style>
