import { ref, reactive } from "vue";

/**
 * 场景布局状态管理 - 全局单例，支持多场景实例
 *
 * 核心架构：从"按布局类型索引存储" 改造为 "按场景ID存储"
 * 每个场景独立保存信号源，同类型布局可有多个独立实例。
 */

// ==================== 常量定义 ====================
const TEMPLATE_NAMES = {
  1: '单画面',
  2: '双画面',
  3: '三画面',
  4: '四画面',
  5: '六画面',
  7: '九画面',
  10: '16画面',
  11: '25画面',
  12: '36画面',
  13: '49画面',
  14: '特殊布局',
  15: '特殊布局',
  16: '特殊布局',
  17: '特殊布局',
  18: '自由布局'
};

const layoutCellMap = {
  1: 1, 2: 2, 3: 3, 4: 4, 5: 6, 7: 9, 10: 16, 11: 25, 12: 36, 13: 49, 14: 2, 15: 2, 16: 2, 17: 2, 18: 1
};

const layoutTemplates = [1, 2, 3, 4, 5, 7, 10, 11, 12, 13, 14, 15, 16, 17, 18];

// ==================== 全局状态（模块级单例）====================
const _scenes = reactive([
  { id: 'scene-1', name: '场景布局 2', templateId: 2 },
  { id: 'scene-2', name: '场景布局 3', templateId: 3 },
  { id: 'scene-3', name: '场景布局 4', templateId: 2 },
  { id: 'scene-4', name: '场景布局 4', templateId: 1 },
  { id: 'scene-5', name: '场景布局 5', templateId: 18 }
]);

const _currentSceneId = ref('scene-1');

const _layoutStates = reactive({
  'scene-1': { slots: {}, maximizedIndex: null, freeSources: [] },
  'scene-2': { slots: {}, maximizedIndex: null, freeSources: [] },
  'scene-3': { slots: {}, maximizedIndex: null, freeSources: [] },
  'scene-4': { slots: {}, maximizedIndex: null, freeSources: [] },
  'scene-5': { slots: {}, maximizedIndex: null, freeSources: [] }
});

let _sceneCounter = 0;

// ==================== 工具函数 ====================
const generateSceneId = () => {
  _sceneCounter++;
  return `scene-${Date.now()}-${_sceneCounter}`;
};

const getDefaultSceneName = (templateId, index) => {
  const usedNames = new Set(_scenes.map(s => s.name));
  let seq = Math.max(1, Number(index) || 1);
  let candidate = `场景布局 ${seq}`;
  while (usedNames.has(candidate)) {
    seq++;
    candidate = `场景布局 ${seq}`;
  }
  return candidate;
};

const createEmptySceneState = () => ({ slots: {}, maximizedIndex: null, freeSources: [] });

// ==================== 导出 Composable ====================
export function useLayoutStates(options) {

  const getCurrentScene = () => _scenes.find(s => s.id === _currentSceneId.value);
  const getCurrentTemplateId = () => getCurrentScene()?.templateId || 1;
  const getSceneById = (sceneId) => _scenes.find(s => s.id === sceneId);
  const getTemplateIdBySceneId = (sceneId) => getSceneById(sceneId)?.templateId || 1;

  const addScene = (templateId, name) => {
    const id = generateSceneId();
    const sceneName = name || getDefaultSceneName(templateId, _scenes.length + 1);
    _scenes.push({ id, name: sceneName, templateId });
    _layoutStates[id] = createEmptySceneState();
    console.log(`[SceneManager] 添加场景: ${id} (${sceneName}) 模板=${templateId}`);
    return id;
  };

  const removeScene = (sceneId) => {
    const index = _scenes.findIndex(s => s.id === sceneId);
    if (index === -1) {return false;}
    if (_scenes.length <= 1) {
      console.warn('[SceneManager] 无法删除最后一个场景');
      return false;
    }
    if (_currentSceneId.value === sceneId) {
      const newScene = _scenes[index === 0 ? 1 : 0];
      _currentSceneId.value = newScene.id;
    }
    _scenes.splice(index, 1);
    delete _layoutStates[sceneId];
    console.log(`[SceneManager] 删除场景: ${sceneId}`);
    return true;
  };

  const renameScene = (sceneId, newName) => {
    const scene = _scenes.find(s => s.id === sceneId);
    if (scene) {
      scene.name = newName;
      console.log(`[SceneManager] 重命名场景: ${sceneId} -> ${newName}`);
    }
  };

  const duplicateScene = (sceneId) => {
    const scene = _scenes.find(s => s.id === sceneId);
    if (!scene) {
      console.error(`[SceneManager] 复制失败，场景不存在: ${sceneId}`);
      return null;
    }
    const newId = generateSceneId();
    const newName = `${scene.name} 副本`;
    _scenes.push({ id: newId, name: newName, templateId: scene.templateId });
    const state = _layoutStates[sceneId];
    _layoutStates[newId] = {
      slots: { ...(state?.slots || {}) },
      maximizedIndex: state?.maximizedIndex || null,
      freeSources: state?.freeSources ? state.freeSources.map(s => ({ ...s })) : []
    };
    console.log(`[SceneManager] 复制场景: ${sceneId} -> ${newId} (${newName})`);
    return newId;
  };

  const switchScene = (sceneId) => {
    const scene = _scenes.find(s => s.id === sceneId);
    if (!scene) {
      console.error(`[SceneManager] 场景不存在: ${sceneId}`);
      return;
    }
    console.log(`[SceneManager] 切换场景 -> ${sceneId} (模板=${scene.templateId})`);
    _currentSceneId.value = sceneId;
    if (!_layoutStates[sceneId]) {_layoutStates[sceneId] = createEmptySceneState();}
  };

  const assignSource = (slotIndex, sourceId) => {
    const sceneId = _currentSceneId.value;
    if (!_layoutStates[sceneId]) {_layoutStates[sceneId] = createEmptySceneState();}
    _layoutStates[sceneId].slots[slotIndex] = sourceId;
  };

  const getSource = (slotIndex) => _layoutStates[_currentSceneId.value]?.slots?.[slotIndex] || null;
  const getCurrentSlots = () => _layoutStates[_currentSceneId.value]?.slots || {};

  const clearCurrentSceneSlots = () => {
    const sid = _currentSceneId.value;
    if (_layoutStates[sid]) {
      _layoutStates[sid].slots = {};
      _layoutStates[sid].maximizedIndex = null;
    }
  };

  const clearSceneSlots = (sceneId) => {
    if (_layoutStates[sceneId]) {
      _layoutStates[sceneId].slots = {};
      _layoutStates[sceneId].maximizedIndex = null;
    }
  };

  const getSceneState = (sceneId) => _layoutStates[sceneId] || createEmptySceneState();

  const resetAllScenes = () => {
    Object.keys(_layoutStates).forEach(id => {
      _layoutStates[id] = createEmptySceneState();
    });
    _currentSceneId.value = _scenes[0]?.id || 'scene-1';
  };

  const STORAGE_KEY = 'teacher-scene-layout-states';
  const SCENES_KEY = 'teacher-scenes-config';

  const saveToStorage = () => {
    try {
      const scenesConfig = _scenes.map(s => ({ id: s.id, name: s.name, templateId: s.templateId }));
      localStorage.setItem(SCENES_KEY, JSON.stringify(scenesConfig));
      const serialized = {};
      Object.keys(_layoutStates).forEach(id => {
        serialized[id] = { slots: { ..._layoutStates[id].slots }, maximizedIndex: _layoutStates[id].maximizedIndex, freeSources: [...(_layoutStates[id].freeSources || [])] };
      });
      localStorage.setItem(STORAGE_KEY, JSON.stringify(serialized));
    } catch (e) {
      console.error('[LayoutStates] 保存失败:', e);
    }
  };

  const loadFromStorage = () => {
    try {
      const scenesJson = localStorage.getItem(SCENES_KEY);
      if (scenesJson) {
        const loaded = JSON.parse(scenesJson);
        _scenes.length = 0;
        loaded.forEach(s => _scenes.push(s));
      }
      const json = localStorage.getItem(STORAGE_KEY);
      if (json) {
        const states = JSON.parse(json);
        Object.keys(states).forEach(id => {
          if (!_layoutStates[id]) {_layoutStates[id] = createEmptySceneState();}
          _layoutStates[id].slots = { ...(states[id].slots || {}) };
          _layoutStates[id].maximizedIndex = states[id].maximizedIndex || null;
          _layoutStates[id].freeSources = [...(states[id].freeSources || [])];
        });
        return true;
      }
    } catch (e) {
      console.error('[LayoutStates] 加载失败:', e);
    }
    return false;
  };

  const restoreLayoutStates = (data) => {
    if (!data) {return;}
    if (data.scenes && Array.isArray(data.scenes)) {
      _scenes.length = 0;
      data.scenes.forEach(s => _scenes.push(s));
      if (data.states) {
        Object.keys(data.states).forEach(id => {
          if (!_layoutStates[id]) {_layoutStates[id] = createEmptySceneState();}
          _layoutStates[id].slots = { ...(data.states[id].slots || {}) };
          _layoutStates[id].maximizedIndex = data.states[id].maximizedIndex || null;
          _layoutStates[id].freeSources = [...(data.states[id].freeSources || [])];
        });
      }
      return;
    }
    // 旧格式兼容
    const firstId = _scenes[0]?.id || 'scene-1';
    if (_layoutStates[firstId]) {
      const merged = {};
      Object.keys(data).forEach(k => {
        const n = Number(k);
        if (!isNaN(n) && data[k]?.slots) {Object.assign(merged, data[k].slots);}
      });
      if (Object.keys(merged).length > 0) {_layoutStates[firstId].slots = merged;}
    }
  };

  if (typeof window !== 'undefined') {
    window.__layoutStates = _layoutStates;
    window.__scenes = _scenes;
  }

  return {
    scenes: _scenes,
    currentSceneId: _currentSceneId,
    layoutStates: _layoutStates,
    addScene,
    removeScene,
    renameScene,
    duplicateScene,
    switchScene,
    getCurrentScene,
    getCurrentTemplateId,
    getSceneById,
    getTemplateIdBySceneId,
    assignSource,
    getSource,
    getCurrentSlots,
    clearCurrentSceneSlots,
    clearSceneSlots,
    getSceneState,
    resetAllScenes,
    saveToStorage,
    loadFromStorage,
    restoreLayoutStates,
    layoutCellMap,
    layoutTemplates,
    TEMPLATE_NAMES
  };
}
