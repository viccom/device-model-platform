import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: { meta: vi.fn() },
}))

import { api } from '@/api'
import { useMetaStore } from './meta'

const metaPayload = {
  platform_version: '0.1.0',
  public_url: 'https://platform.example',
  integrations: { hub_base_url: 'https://hub.example' },
}

describe('meta store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.mocked(api.meta).mockReset()
  })

  it('loads hub base url once and caches it', async () => {
    vi.mocked(api.meta).mockResolvedValue({ data: metaPayload, etag: null })
    const store = useMetaStore()
    await store.load()
    await store.load()
    expect(api.meta).toHaveBeenCalledTimes(1)
    expect(store.hubBaseUrl).toBe('https://hub.example')
    expect(store.loaded).toBe(true)
  })

  it('deduplicates concurrent loads', async () => {
    let release: ((value: { data: typeof metaPayload; etag: null }) => void) | undefined
    vi.mocked(api.meta).mockImplementation(
      () =>
        new Promise((resolve) => {
          release = resolve
        }),
    )
    const store = useMetaStore()
    const first = store.load()
    const second = store.load()
    await Promise.resolve()
    expect(api.meta).toHaveBeenCalledTimes(1)
    release?.({ data: metaPayload, etag: null })
    await Promise.all([first, second])
    expect(store.hubBaseUrl).toBe('https://hub.example')
  })

  it('force reloads after reset (token switch)', async () => {
    vi.mocked(api.meta).mockResolvedValue({ data: metaPayload, etag: null })
    const store = useMetaStore()
    await store.load()
    store.reset()
    expect(store.hubBaseUrl).toBeNull()
    await store.load()
    expect(api.meta).toHaveBeenCalledTimes(2)
    expect(store.hubBaseUrl).toBe('https://hub.example')
  })

  it('degrades to null when the endpoint is unavailable', async () => {
    vi.mocked(api.meta).mockRejectedValue(new Error('404'))
    const store = useMetaStore()
    await store.load()
    expect(store.meta).toBeNull()
    expect(store.hubBaseUrl).toBeNull()
    expect(store.loaded).toBe(true)
  })

  it('reports null hub when the field is absent', async () => {
    vi.mocked(api.meta).mockResolvedValue({
      data: { platform_version: '0.1.0', public_url: null, integrations: { hub_base_url: null } },
      etag: null,
    })
    const store = useMetaStore()
    await store.load()
    expect(store.hubBaseUrl).toBeNull()
  })
})
