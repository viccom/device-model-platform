import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DeviceModel } from '@/api/types'

vi.mock('@/api', () => ({
  api: {
    vendors: { list: vi.fn() },
    categories: { list: vi.fn() },
    projections: { list: vi.fn() },
    models: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useCatalogStore } from './catalog'

function model(index: number): DeviceModel {
  return {
    model_code: `model-${index}`,
    vendor_id: 'acme',
    category_id: 'meter',
    model_no: `M${index}`,
    name: null,
    desc: null,
    identifiers: [],
    aliases: [],
    oem_equivalents: [],
    doc_refs: [],
    status: 'active',
    extensions: {},
    created_at: 1,
    updated_at: 1,
  }
}

describe('catalog store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.mocked(api.models.list).mockReset()
  })

  it('loads every model page until a short page is returned', async () => {
    vi.mocked(api.models.list)
      .mockResolvedValueOnce({
        data: { items: Array.from({ length: 200 }, (_, index) => model(index)), limit: 200, offset: 0 },
        etag: null,
      })
      .mockResolvedValueOnce({
        data: { items: Array.from({ length: 50 }, (_, index) => model(200 + index)), limit: 200, offset: 200 },
        etag: null,
      })
    const catalog = useCatalogStore()

    const models = await catalog.loadModels()

    expect(models).toHaveLength(250)
    expect(catalog.modelsTruncated).toBe(false)
    expect(api.models.list).toHaveBeenNthCalledWith(1, { limit: 200, offset: 0 })
    expect(api.models.list).toHaveBeenNthCalledWith(2, { limit: 200, offset: 200 })
  })

  it('stops at the page cap and flags truncated results', async () => {
    vi.mocked(api.models.list).mockImplementation(async () => ({
      data: { items: Array.from({ length: 200 }, (_, index) => model(index)), limit: 200, offset: 0 },
      etag: null,
    }))
    const catalog = useCatalogStore()

    const models = await catalog.loadModels()

    expect(models).toHaveLength(1000)
    expect(catalog.modelsTruncated).toBe(true)
    expect(api.models.list).toHaveBeenCalledTimes(5)
  })
})
