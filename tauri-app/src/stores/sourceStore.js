import { defineStore } from 'pinia'
import { normalizeDiscoveredCamera, normalizeStoreSource, isSameCamera } from '@/types/camera.js'
import { saveCameraConfig, deleteCameraConfig } from '@/services/cameraDatabaseApi.js'

export const useSourceStore = defineStore('source', {
  state: () => ({
    sources: [],
    fetchError: null,
    selectedSource: null,
    // 存储每个信号源是否已添加到预览的状态
    sourcePreviewStatus: {},
    // 存储信号源的配置信息
    sourceConfigs: {},
    // 存储信号源的流连接状态
    sourceStreamStatus: {},
    // AI 抠像切换事件（供 ChromakeyDialog -> LocalCameraContent 通信）
    aiKeyingToggleEvent: null,
    // 绿幕抠像切换事件（供 ChromakeyDialog -> LocalCameraContent 通信）
    chromakeyToggleEvent: null,
    // 虚拟背景切换事件（供 VirtualBackgroundDialog -> VideoPreview 通信）
    virtualBackgroundEvent: null,
    // 右键菜单触发的抠像切换事件（sourceId + timestamp）
    segmentationToggleEvent: null,
    // 抠像启用状态映射 { sourceId: boolean }
    segmentationEnabledMap: {}
  }),

  getters: {
    // 按类型获取信号源
    cameraSources: (state) => state.sources.filter(s =>
      ['localDevice', 'localCamera', 'networkCamera', 'captureCard', 'documentScanner'].includes(s.type)
    ),
    videoSources: (state) => state.sources.filter(s =>
      ['localVideo', 'networkStream'].includes(s.type)
    ),
    screenSources: (state) => state.sources.filter(s =>
      ['remoteDesktop', 'mobileScreen'].includes(s.type)
    ),
    documentSources: (state) => state.sources.filter(s =>
      ['ppt', 'word', 'pdf', 'excel', 'image', 'mindmap'].includes(s.type)
    ),

    // 获取所有已添加到预览的信号源
    previewSources: (state) => {
      // 🎯 修复：直接使用信号源对象的 addedToPreview 字段，确保与 SourceListManager 等组件一致
      return state.sources.filter(s => s.addedToPreview === true);
    },

    // 获取所有未添加到预览的信号源
    availableSources: (state) => {
      // 🎯 修复：直接使用信号源对象的 addedToPreview 字段，确保一致性
      return state.sources.filter(s => s.addedToPreview !== true);
    },

    // 获取特定类型的信号源
    sourcesByType: (state) => (type) => {
      return state.sources.filter(s => s.type === type);
    },

    // 获取信号源总数
    sourceCount: (state) => state.sources.length,

    // 获取在线信号源数量
    onlineSourceCount: (state) => {
      return state.sources.filter(s => s.status === 'online').length;
    }
  },

  actions: {
    // 初始化信号源
    async fetchSources() {
      this.fetchError = null;
      try {
        console.log('[SourceStore] 从本地加载信号源列表...');
        // 从 localStorage 加载信号源，无数据时返回空数组
        const localSources = localStorage.getItem('sources');
        this.sources = localSources ? JSON.parse(localSources) : [];
        console.log(`[SourceStore] 已加载 ${this.sources.length} 个本地信号源`);

        // 🎯 修复：多维度去重，避免同一设备出现多个重复条目
        const seenKeys = new Set();
        const seenDeviceIds = new Set();
        const seenCameraNames = new Set();
        const uniqueSources = [];
        for (const source of this.sources) {
          // 去重键: address > streamUrl > deviceId > name(摄像头类)
          let key = source.address || source.streamUrl || source.rtspUrl;
          // 🎯 修复：本地摄像头类设备统一用 deviceId 或 name 去重，忽略 type 差异
          const isLocalCam = ['camera', 'usb', 'localCamera', 'localDevice'].includes(source.type);
          if (isLocalCam) {
            const devId = source.deviceId || source.properties?.deviceId;
            if (devId) {
              if (seenDeviceIds.has(devId)) {
                console.log(`[SourceStore] 去重跳过重复本地摄像头 (deviceId): ${source.name}`);
                continue;
              }
              seenDeviceIds.add(devId);
            } else if (source.name) {
              if (seenCameraNames.has(source.name)) {
                console.log(`[SourceStore] 去重跳过重复本地摄像头 (name): ${source.name}`);
                continue;
              }
              seenCameraNames.add(source.name);
            }
          }
          if (!key) {
            key = source.name && source.type ? `${source.name}_${source.type}` : source.id;
          }
          if (!seenKeys.has(key)) {
            seenKeys.add(key);
            uniqueSources.push(source);
          } else {
            console.log(`[SourceStore] 去重跳过重复信号源: ${source.name} (${key})`);
          }
        }
        this.sources = uniqueSources;
        console.log(`[SourceStore] 去重后剩余 ${this.sources.length} 个信号源`);

        // 🎯 迁移：修正历史的同类型重名信号源，自动追加 (2)(3) 区分
        this.dedupeSourceNames();
      } catch (error) {
        console.warn('[SourceStore] 本地加载失败:', error);
        this.sources = [];
        this.fetchError = error.message || '无法获取信号源列表';
      }

      // 初始化信号源预览状态
      this.sources.forEach(source => {
        this.sourcePreviewStatus[source.id] = false;
        this.sourceStreamStatus[source.id] = 'disconnected';
      });

      console.log('[SourceStore] 已初始化信号源列表');
    },

    // 修正同类型重名信号源：保留第一个原名，后续依次追加 (2)(3)...
    dedupeSourceNames() {
      const usedNames = new Map();
      let renamedCount = 0;

      this.sources = this.sources.map(source => {
        const type = source.type;
        if (!usedNames.has(type)) { usedNames.set(type, new Set()); }
        const used = usedNames.get(type);
        const baseName = (source.name || '').trim() || '未命名信号源';

        if (!used.has(baseName)) {
          used.add(baseName);
          return source;
        }

        let uniqueName = baseName;
        for (let i = 2; i < 1000; i++) {
          const candidate = `${baseName} (${i})`;
          if (!used.has(candidate)) {
            uniqueName = candidate;
            break;
          }
        }
        used.add(uniqueName);
        renamedCount++;

        return { ...source, name: uniqueName };
      });

      if (renamedCount > 0) {
        console.log(`[SourceStore] 已重命名 ${renamedCount} 个重名信号源`);
        this.sources
          .filter(s => s.type === 'networkCamera')
          .forEach(s => this.persistCamera(s.id));
        try {
          const persistable = this.sources.map(({ stream, ...rest }) => rest);
          localStorage.setItem('sources', JSON.stringify(persistable));
        } catch (e) {
          console.warn('[SourceStore] 保存重命名结果失败:', e);
        }
      }
    },

    // 添加信号源
    addSource(source, options = {}) {
      // 🎯 阶段5重构：对网络摄像机使用标准化格式
      let processedSource = source;
      if (source.type === 'networkCamera') {
        processedSource = normalizeStoreSource(source);
      }

      // 🎯 去重检查：根据 ID 检查是否已存在
      const existingById = this.sources.find(s => s.id === processedSource.id);
      if (existingById) {
        console.warn(`[SourceStore] 信号源已存在，跳过重复添加: ${processedSource.name} (${processedSource.id})`);
        return existingById;
      }

      // 🎯 去重检查：根据 deviceId / address 检查是否已存在（针对摄像头类设备）
      const hasDeviceId = processedSource.deviceId || processedSource.device?.deviceId;
      const cameraAddress = processedSource.address || processedSource.rtspUrl || processedSource.onvifUrl || processedSource.streamUrl;

      // 🎯 修复：本地摄像头类设备的 type 可能因版本升级而不一致（camera/usb/localCamera/localDevice）
      // 统一用 deviceId 去重，不严格比较 type
      const isLocalCameraType = ['camera', 'usb', 'localCamera', 'localDevice'].includes(processedSource.type);
      const existingDevice = !options.forceAdd ? this.sources.find(s => {
        // 本地摄像头类设备：按 deviceId 去重，忽略 type 差异
        if (isLocalCameraType && ['camera', 'usb', 'localCamera', 'localDevice'].includes(s.type)) {
          if (hasDeviceId && (s.deviceId === hasDeviceId || s.properties?.deviceId === hasDeviceId)) { return true; }
          //  fallback：同名同设备也视为重复
          if (s.name === processedSource.name) { return true; }
          return false;
        }
        // 其他类型保持原有严格匹配
        if (s.type !== processedSource.type) { return false; }
        if (hasDeviceId && (s.deviceId === hasDeviceId || s.properties?.deviceId === hasDeviceId)) { return true; }
        if (processedSource.type === 'networkCamera') {
          return isSameCamera(s, processedSource) || (cameraAddress && (s.address === cameraAddress || s.rtspUrl === cameraAddress || s.onvifUrl === cameraAddress));
        }
        return false;
      }) : null;
      if (existingDevice) {
        console.warn(`[SourceStore] 设备已存在，合并更新为同一信号源: ${processedSource.name} (deviceId: ${hasDeviceId || cameraAddress})`);
        this.updateSource(existingDevice.id, processedSource);
        return existingDevice;
      }

      // 🎯 通用去重检查：同名同类型视为同一源（防止重复添加显示）
      if (!options.forceAdd) {
        const existingSameNameType = this.sources.find(s => {
          // 本地摄像头类设备：同名即视为重复，忽略 type 差异
          if (isLocalCameraType && ['camera', 'usb', 'localCamera', 'localDevice'].includes(s.type)) {
            return s.name === processedSource.name;
          }
          return s.type === processedSource.type && s.name === processedSource.name;
        });
        if (existingSameNameType) {
          console.warn(`[SourceStore] 同名同类型信号源已存在，跳过重复添加: ${processedSource.name} (${processedSource.type})`);
          return existingSameNameType;
        }
      }

      // 确保信号源有唯一ID
      const newSource = {
        ...processedSource,
        id: processedSource.id || `source_${(processedSource.address || processedSource.name || 'camera').replace(/[^a-zA-Z0-9]/g, '_')}_${Date.now()}`,
        status: processedSource.status || 'offline',
        addedToPreview: processedSource.addedToPreview ?? false,
        createdAt: new Date().toISOString()
      };

      // 添加到信号源列表
      this.sources.push(newSource)

      // 初始化信号源状态
      this.sourcePreviewStatus[newSource.id] = newSource.addedToPreview ?? false;
      this.sourceStreamStatus[newSource.id] = 'disconnected';

      // 如果有配置信息，保存到配置对象
      if (source.config) {
        this.sourceConfigs[newSource.id] = source.config;
      }

      // 🎯 持久化网络摄像机到 SQLite
      if (newSource.type === 'networkCamera') {
        this.persistCamera(newSource.id)
      }

      console.log(`[SourceStore] 已添加信号源: ${newSource.name} (${newSource.type})`);
      return newSource;
    },

    // 🎯 持久化网络摄像机配置到后端 SQLite
    async persistCamera(id) {
      const source = this.sources.find(s => s.id === id)
      if (!source || source.type !== 'networkCamera') { return }
      try {
        const camera = {
          id: source.id,
          name: source.name || '',
          protocol: source.protocol || 'rtsp',
          stream_url: source.streamUrl || source.rtspUrl || '',
          onvif_url: source.onvifUrl || null,
          need_auth: !!source.needAuth,
          username: source.username || null,
          password: source.password || null,
          resolution: source.resolution || null,
          status: source.connectionStatus === 'connected' ? 'online' : 'offline',
          created_at: source.createdAt || new Date().toISOString(),
          updated_at: new Date().toISOString()
        }
        await saveCameraConfig(camera)
      } catch (e) {
        console.warn('[SourceStore] 摄像机持久化失败:', e)
      }
    },

    // 🎯 阶段5新增：统一添加发现的摄像机
    // 处理从后端发现结果到前端存储的完整转换
    addDiscoveredCamera(discoveredDevice, options = {}) {
      // 使用统一格式标准化
      const normalized = normalizeDiscoveredCamera(discoveredDevice, {
        defaultUsername: options.defaultUsername || 'admin',
        defaultPassword: options.defaultPassword || ''
      });

      // 去重检查（基于地址）
      const existing = this.sources.find(s =>
        s.type === 'networkCamera' && (
          s.address === normalized.address ||
          s.id === normalized.id ||
          isSameCamera(s, normalized)
        )
      );

      if (existing) {
        console.log(`[SourceStore] 摄像机已存在: ${normalized.name} (${normalized.address})`);
        // 更新已有设备的信息
        this.updateSource(existing.id, normalized);
        return existing;
      }

      // 添加新摄像机
      return this.addSource(normalized);
    },

    // 🎯 阶段5新增：批量添加发现的摄像机
    addDiscoveredCameras(discoveredDevices, options = {}) {
      const addedSources = [];
      const skippedSources = [];

      for (const device of discoveredDevices) {
        const result = this.addDiscoveredCamera(device, options);
        if (result) {
          addedSources.push(result);
        }
      }

      console.log(`[SourceStore] 批量添加完成: ${addedSources.length} 新增, ${skippedSources.length} 跳过`);
      return addedSources;
    },

    // 删除信号源
    removeSource(id) {
      const source = this.sources.find(s => s.id === id);
      if (!source) {
        console.warn(`[SourceStore] 尝试删除不存在的信号源: ${id}`);
        return false;
      }

      // 从预览状态中移除
      delete this.sourcePreviewStatus[id];

      // 从配置中移除
      delete this.sourceConfigs[id];

      // 从流状态中移除
      delete this.sourceStreamStatus[id];

      // 从列表中移除
      this.sources = this.sources.filter(s => s.id !== id);

      // 🎯 持久化删除网络摄像机
      if (source.type === 'networkCamera') {
        deleteCameraConfig(id).catch(e => console.warn('[SourceStore] 删除摄像机持久化失败:', e))
      }

      // 如果删除的是当前选中的信号源，清除选择
      if (this.selectedSource?.id === id) {
        this.selectedSource = null;
      }

      console.log(`[SourceStore] 已删除信号源: ${source.name}`);
      return true;
    },

    // 更新信号源信息
    updateSource(id, updates) {
      console.log(`[SourceStore] updateSource 被调用:`, { id, updates });

      const index = this.sources.findIndex(s => s.id === id);
      if (index === -1) {
        console.warn(`[SourceStore] 尝试更新不存在的信号源: ${id}`);
        console.log('[SourceStore] 当前 sources:', this.sources.map(s => ({ id: s.id, name: s.name })));
        return false;
      }

      // 🎯 修复：使用 splice 确保响应式更新
      // 创建新的对象
      const updatedSource = { ...this.sources[index], ...updates };
      // 使用 splice 替换数组元素，确保响应式更新
      this.sources.splice(index, 1, updatedSource);

      // 如果更新了配置，保存到配置对象
      if (updates.config) {
        this.sourceConfigs[id] = updates.config;
      }

      // 🎯 持久化网络摄像机更新（如连接成功后 streamUrl 变化）
      if (updatedSource.type === 'networkCamera') {
        this.persistCamera(id)
      }

      // 🎯 同步更新 sourcePreviewStatus（如果更新了 addedToPreview）
      if (updates.addedToPreview !== undefined) {
        this.sourcePreviewStatus[id] = updates.addedToPreview;
        console.log(`[SourceStore] ✅ 同步更新 sourcePreviewStatus: ${id} -> ${updates.addedToPreview}`);
        console.log(`[SourceStore] previewSources 数量:`, this.previewSources.length);
      }

      console.log(`[SourceStore] 已更新信号源: ${this.sources[index].name}`);
      return true;
    },

    // 选择信号源
    selectSource(source) {
      this.selectedSource = source;
      console.log(`[SourceStore] 已选择信号源: ${source.name}`);
    },

    // 清除选择
    clearSelection() {
      this.selectedSource = null;
      console.log('[SourceStore] 已清除信号源选择');
    },

    // 设置信号源预览状态
    setSourcePreviewStatus(id, status) {
      // 🎯 修复：确保 sourcePreviewStatus 已初始化（即使信号源已存在但状态未初始化）
      if (this.sourcePreviewStatus[id] === undefined) {
        this.sourcePreviewStatus[id] = false;
      }

      this.sourcePreviewStatus[id] = status;

      // 🎯 同步更新信号源的 addedToPreview 属性，保持一致性
      const sourceIndex = this.sources.findIndex(s => s.id === id);
      if (sourceIndex !== -1) {
        this.sources[sourceIndex] = { ...this.sources[sourceIndex], addedToPreview: status };
      }

      console.log(`[SourceStore] 已更新信号源预览状态: ${id} -> ${status ? '已添加' : '未添加'}`);
      return true;
    },

    // 添加信号源到预览（如果不存在则先添加信号源）
    addSourceToPreview(source) {
      // 检查信号源是否已存在
      const existingSource = this.sources.find(s => s.id === source.id);
      if (!existingSource) {
        // 如果不存在，先添加信号源
        this.addSource(source);
      }
      // 设置为已添加到预览
      this.setSourcePreviewStatus(source.id, true);
      console.log(`[SourceStore] 已将信号源添加到预览: ${source.name}`);
    },

    // 从预览中移除信号源
    removeSourceFromPreview(id) {
      this.setSourcePreviewStatus(id, false);
      console.log(`[SourceStore] 已从预览中移除信号源: ${id}`);
    },

    // 设置信号源流状态
    setSourceStreamStatus(id, status) {
      this.sourceStreamStatus[id] = status;
      console.log(`[SourceStore] 已更新信号源流状态: ${id} -> ${status}`);
      return true;
    },

    // 获取信号源配置
    getSourceConfig(id) {
      return this.sourceConfigs[id] || null;
    },

    // 设置信号源配置
    setSourceConfig(id, config) {
      this.sourceConfigs[id] = config;
      console.log(`[SourceStore] 已设置信号源配置: ${id}`);
      return true;
    },

    // 连接信号源
    async connectSource(id) {
      const source = this.sources.find(s => s.id === id);
      if (!source) {
        console.warn(`[SourceStore] 尝试连接不存在的信号源: ${id}`);
        return false;
      }

      try {
        this.setSourceStreamStatus(id, 'connecting');

        // 移除后端 API 调用，仅做本地状态更新
        this.setSourceStreamStatus(id, 'connected');
        this.updateSource(id, { status: 'online', connected: true });

        console.log(`[SourceStore] 已连接信号源: ${source.name}`);
        return true;
      } catch (error) {
        console.error(`[SourceStore] 连接信号源失败: ${source.name}`, error);
        this.setSourceStreamStatus(id, 'disconnected');
        return false;
      }
    },

    // 断开信号源
    disconnectSource(id) {
      const source = this.sources.find(s => s.id === id);
      if (!source) {
        console.warn(`[SourceStore] 尝试断开不存在的信号源: ${id}`);
        return false;
      }

      this.setSourceStreamStatus(id, 'disconnected');
      this.updateSource(id, { status: 'offline' });

      console.log(`[SourceStore] 已断开信号源: ${source.name}`);
      return true;
    },

    // AI 抠像切换（供 ChromakeyDialog -> LocalCameraContent 通信）
    triggerAiKeyingToggle(config) {
      this.aiKeyingToggleEvent = { ...config, timestamp: Date.now() }
    },

    // 绿幕抠像切换（供 ChromakeyDialog -> LocalCameraContent 通信）
    triggerChromakeyToggle(config) {
      this.chromakeyToggleEvent = { ...config, timestamp: Date.now() }
    },

    // 虚拟背景切换（供 VirtualBackgroundDialog -> VideoPreview 通信）
    triggerVirtualBackgroundChange(config) {
      this.virtualBackgroundEvent = { ...config, timestamp: Date.now() }
    },

    // 右键菜单触发抠像切换
    triggerSegmentationToggle(sourceId) {
      this.segmentationToggleEvent = { sourceId, timestamp: Date.now() }
    },

    // 更新抠像启用状态
    setSegmentationEnabled(sourceId, enabled) {
      this.segmentationEnabledMap = { ...this.segmentationEnabledMap, [sourceId]: enabled }
    },

    // 重置store
    reset() {
      this.sources = [];
      this.selectedSource = null;
      this.sourcePreviewStatus = {};
      this.sourceConfigs = {};
      this.sourceStreamStatus = {};
      this.aiKeyingToggleEvent = null
      this.chromakeyToggleEvent = null
      this.virtualBackgroundEvent = null
      console.log('[SourceStore] 已重置所有状态');
    }
  }
})
