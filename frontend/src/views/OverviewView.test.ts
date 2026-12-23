import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DeviceModel, ModelVersion, Role } from '@/api/types'

vi.mock('@/api', () => ({
  api: {
    health: vi.fn().mockResolvedValue({ data: { status: 'ok' }, etag: null }),
    ready: vi.fn().mockResolvedValue({ data: { status: 'ready' }, etag: null }),
    vendors: { list: vi.fn() },
    categories: { list: vi.fn() },
    projections: { list: vi.fn() },
    models: { list: vi.fn() },
    versions: { list: vi.fn() },
    audit: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import OverviewView from './OverviewView.vue'

const model: DeviceModel = {
  model_code: 'acme-dtz341',
  vendor_id: 'acme',
  category_id: 'meter',
  model_no: 'DTZ341',
  name: '三相电表',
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

const published: ModelVersion = {
  model_code: 'acme-dtz341',
  revision: 1,
  label: '2026',
  status: 'published',
  hardware_rev: null,
  firmware_range: null,
  compat: null,
  content: { params: [], tags: [], comm_profiles: [] },
  content_hash: `sha256:${'a'.repeat(64)}`,
  edit_version: 2,
  created_at: 1,
  updated_at: 1,
  published_at: 1,
  retired_at: null,
}

async function mountView(role: Role = 'admin') {
  const pinia = createPinia()
  setActivePinia(pinia)
  const auth = useAuthStore(pinia)
  auth.token = 'dmp_test'
  auth.me = { user_id: role, display_name: role, role }
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/locate', component: { template: '<div />' } },
    ],
  })
  await router.push('/')
  await router.isReady()
  const wrapper = mount(OverviewView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return { wrapper, auth }
}

describe('OverviewView', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(api.vendors.list).mockResolvedValue({
      data: {
        items: [
          {
            vendor_id: 'acme',
            name: 'ACME',
            aliases: [],
            desc: null,
            extensions: {},
            created_at: 1,
            updated_at: 1,
          },
        ],
        limit: 200,
        offset: 0,
      },
      etag: null,
    })
    vi.mocked(api.categories.list).mockResolvedValue({
      data: {
        items: [
          {
            category_id: 'meter',
            parent_id: null,
            name: '电表',
            desc: null,
            semantic_tags: [],
            extensions: {},
            created_at: 1,
            updated_at: 1,
            children: [],
          },
        ],
      },
      etag: null,
    })
    vi.mocked(api.projections.list).mockResolvedValue({ data: { items: [] }, etag: null })
    vi.mocked(api.models.list).mockResolvedValue({
      data: { items: [model], limit: 200, offset: 0 },
      etag: null,
    })
    vi.mocked(api.versions.list).mockResolvedValue({
      data: { items: [published, { ...published, revision: 2, status: 'draft', content_hash: null, published_at: null }] },
      etag: null,
    })
    vi.mocked(api.audit.list).mockResolvedValue({
      data: { items: [], limit: 5, offset: 0 },
      etag: null,
    })
  })

  it('aggregates models, versions and health for admins', async () => {
    const { wrapper } = await mountView('admin')

    expect(wrapper.text()).toContain('快速定位')
    expect(wrapper.text()).toContain('API ok')
    expect(wrapper.text()).toContain('数据库 ready')
    expect(api.audit.list).toHaveBeenCalledWith({ limit: 5 })
    const stats = wrapper.findAll('.stat-value').map((item) => item.text())
    expect(stats).toEqual(['1', '1', '1', '0'])
  })

  it('does not query audit for non-admin roles', async () => {
    await mountView('viewer')
    expect(api.audit.list).not.toHaveBeenCalled()
  })

  it('surfaces partial version read failures instead of silently undercounting', async () => {
    vi.mocked(api.versions.list).mockRejectedValue(new Error('boom'))
    const { wrapper } = await mountView('admin')

    expect(wrapper.text()).toContain('1 个型号的版本读取失败')
    expect(wrapper.text()).toContain('统计可能不完整')
  })

  it('caps the version fan-out at 200 models when the catalog is larger', async () => {
    vi.mocked(api.models.list)
      .mockResolvedValueOnce({
        data: {
          items: Array.from({ length: 200 }, (_, index) => ({ ...model, model_code: `model-${index}` })),
          limit: 200,
          offset: 0,
        },
        etag: null,
      })
      .mockResolvedValueOnce({
        data: {
          items: [{ ...model, model_code: 'model-200' }],
          limit: 200,
          offset: 200,
        },
        etag: null,
      })
    await mountView('admin')

    expect(api.versions.list).toHaveBeenCalledTimes(200)
  })
})
