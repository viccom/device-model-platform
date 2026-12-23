import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DeviceModel, ModelVersion } from '@/api/types'

vi.mock('@/api', () => ({
  api: {
    models: { list: vi.fn() },
    versions: { list: vi.fn() },
    vendors: { list: vi.fn() },
    categories: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import ModelsView from './ModelsView.vue'

function model(code: string): DeviceModel {
  return {
    model_code: code,
    vendor_id: 'acme',
    category_id: 'meter',
    model_no: code.toUpperCase(),
    name: code,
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

const version: ModelVersion = {
  model_code: 'acme-dtz341',
  revision: 1,
  label: '2026',
  status: 'published',
  hardware_rev: null,
  firmware_range: null,
  compat: null,
  content: { params: [], tags: [], comm_profiles: [] },
  content_hash: `sha256:${'a'.repeat(64)}`,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
  published_at: 1,
  retired_at: null,
}

async function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/models/:code', component: { template: '<div />' } },
    ],
  })
  await router.push('/')
  await router.isReady()
  const wrapper = mount(ModelsView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return { wrapper, router }
}

describe('ModelsView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.vendors.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.categories.list).mockResolvedValue({ data: { items: [] }, etag: null })
    vi.mocked(api.versions.list).mockResolvedValue({ data: { items: [version] }, etag: null })
  })

  it('falls back to the previous page when the next page is empty', async () => {
    vi.mocked(api.models.list)
      .mockResolvedValueOnce({
        data: { items: [model('acme-dtz341'), model('acme-dtz341b')], limit: 2, offset: 0 },
        etag: null,
      })
      .mockResolvedValueOnce({ data: { items: [], limit: 2, offset: 2 }, etag: null })
      .mockResolvedValueOnce({
        data: { items: [model('acme-dtz341'), model('acme-dtz341b')], limit: 2, offset: 0 },
        etag: null,
      })
    const { wrapper } = await mountView()

    await wrapper.findAll('.pager button').find((button) => button.text() === '下一页')!.trigger('click')
    await flushPromises()

    expect(api.models.list).toHaveBeenCalledTimes(3)
    expect(api.models.list).toHaveBeenLastCalledWith({
      q: undefined,
      vendor_id: undefined,
      category_id: undefined,
      status: undefined,
      limit: 2,
      offset: 0,
    })
    expect(wrapper.findAll('tbody tr')).toHaveLength(2)
  })

  it('surfaces partial version read failures', async () => {
    vi.mocked(api.models.list).mockResolvedValue({
      data: { items: [model('acme-dtz341')], limit: 50, offset: 0 },
      etag: null,
    })
    vi.mocked(api.versions.list).mockRejectedValue(new Error('boom'))
    const { wrapper } = await mountView()

    expect(wrapper.text()).toContain('部分型号版本读取失败')
  })
})
