import { describe, it, expect, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useSourceStore } from '../sourceStore.js'

describe('sourceStore - 信号源去重', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('应正确添加新信号源', () => {
    const store = useSourceStore()
    const source = store.addSource({
      id: 'test_1',
      name: '测试摄像头',
      type: 'localCamera',
      status: 'online'
    })
    expect(source).toBeDefined()
    expect(source.id).toBe('test_1')
    expect(store.sources.length).toBe(1)
  })

  it('相同ID应跳过重复添加', () => {
    const store = useSourceStore()
    store.addSource({ id: 'dup_1', name: '源A', type: 'localCamera' })
    store.addSource({ id: 'dup_1', name: '源A副本', type: 'localCamera' })
    expect(store.sources.length).toBe(1)
    expect(store.sources[0].name).toBe('源A')
  })

  it('同名同类型应跳过重复添加', () => {
    const store = useSourceStore()
    store.addSource({ id: 'mindmap_1', name: '思维导图', type: 'mindmap' })
    store.addSource({ id: 'mindmap_2', name: '思维导图', type: 'mindmap' })
    expect(store.sources.length).toBe(1)
  })

  it('不同类型同名应允许添加', () => {
    const store = useSourceStore()
    store.addSource({ id: 'cam_1', name: '设备1', type: 'localCamera' })
    store.addSource({ id: 'doc_1', name: '设备1', type: 'ppt' })
    expect(store.sources.length).toBe(2)
  })

  it('forceAdd 应跳过去重检查', () => {
    const store = useSourceStore()
    store.addSource({ id: 'f_1', name: '强制源', type: 'localCamera' })
    store.addSource({ id: 'f_2', name: '强制源', type: 'localCamera' }, { forceAdd: true })
    expect(store.sources.length).toBe(2)
  })

  it('removeSource 应正确移除', () => {
    const store = useSourceStore()
    store.addSource({ id: 'rm_1', name: '待删除', type: 'localCamera' })
    expect(store.sources.length).toBe(1)
    store.removeSource('rm_1')
    expect(store.sources.length).toBe(0)
  })
})
