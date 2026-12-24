import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { PlatformMeta } from '@/api/types'

/**
 * 平台元信息 store：兄弟服务基址的唯一来源。
 *
 * 取不到（未登录、旧版本后端 404、网络失败）时保持 `meta = null`，
 * 调用方据此隐藏跨仓入口——不能因为拿不到基址就渲染坏链接。
 */
export const useMetaStore = defineStore('meta', () => {
  const meta = ref<PlatformMeta | null>(null)
  const loaded = ref(false)
  // 闭包变量：随 store 实例存在，换 pinia 实例或 reset 都不会串到下一次请求。
  let pending: Promise<void> | null = null

  const hubBaseUrl = computed(() => meta.value?.integrations?.hub_base_url ?? null)

  async function load(force = false): Promise<void> {
    if (loaded.value && !force) return
    if (pending && !force) return pending
    pending = (async () => {
      try {
        const { data } = await api.meta()
        meta.value = data
      } catch {
        meta.value = null
      } finally {
        loaded.value = true
        pending = null
      }
    })()
    return pending
  }

  function reset() {
    meta.value = null
    loaded.value = false
    pending = null
  }

  return { meta, loaded, hubBaseUrl, load, reset }
})
