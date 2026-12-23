import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { DeviceModel, Document, ModelVersion } from '@/api/types'

vi.mock('@/api', () => ({
  api: {
    models: { get: vi.fn() },
    versions: { list: vi.fn() },
    documents: { list: vi.fn() },
    profiles: { list: vi.fn() },
    bundleText: vi.fn(),
    vendors: { list: vi.fn() },
    categories: { list: vi.fn() },
    projections: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import ModelDetailView from './ModelDetailView.vue'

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

const document: Document = {
  doc_id: 'doc-1',
  owner_type: 'model',
  owner_id: 'acme-dtz341',
  doc_type: 'manual',
  title: '用户手册',
  version: null,
  lang: null,
  uri: 'https://example.com/manual.pdf',
  checksum: null,
  notes: null,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
}

async function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const auth = useAuthStore(pinia)
  auth.token = 'dmp_test'
  auth.me = { user_id: 'admin', display_name: 'Admin', role: 'admin' }
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/models', component: { template: '<div />' } },
      { path: '/models/:code/versions/:rev', component: { template: '<div />' } },
    ],
  })
  await router.push('/')
  await router.isReady()
  const wrapper = mount(ModelDetailView, {
    props: { code: 'acme-dtz341' },
    global: { plugins: [pinia, router] },
  })
  await flushPromises()
  return { wrapper, router }
}

describe('ModelDetailView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.models.get).mockResolvedValue({ data: model, etag: '"1"' })
    vi.mocked(api.versions.list).mockResolvedValue({ data: { items: [version] }, etag: null })
    vi.mocked(api.documents.list).mockResolvedValue({ data: { items: [document], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.profiles.list).mockResolvedValue({ data: { items: [] }, etag: null })
    vi.mocked(api.vendors.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.categories.list).mockResolvedValue({ data: { items: [] }, etag: null })
    vi.mocked(api.projections.list).mockResolvedValue({
      data: {
        items: [
          {
            name: 'rs-iot-edge',
            version: 3,
            output_schema: 1,
            rules: {},
            status: 'published',
            content_hash: null,
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
            published_at: 1,
          },
        ],
      },
      etag: null,
    })
    vi.mocked(api.bundleText).mockResolvedValue({
      text: JSON.stringify({ schema: 1, projection: 'rs-iot-edge@3', models: [{ model_id: 'acme-dtz341@1' }] }),
      etag: null,
    })
  })

  it('renders version rows and loads the byte-exact bundle for the selected version', async () => {
    const { wrapper } = await mountView()

    expect(wrapper.findAll('[data-testid="version-row"]')).toHaveLength(1)
    await wrapper.find('[data-tab="bundle"]').trigger('click')
    await flushPromises()

    expect(api.bundleText).toHaveBeenCalledWith({
      projection: 'rs-iot-edge@3',
      models: 'acme-dtz341@1',
    })
    expect(wrapper.find('pre.json-viewer').text()).toContain('acme-dtz341@1')
  })

  it('renders document links through the safe link component', async () => {
    const { wrapper } = await mountView()
    await wrapper.find('[data-tab="documents"]').trigger('click')

    expect(wrapper.find('a').attributes('href')).toBe('https://example.com/manual.pdf')
    expect(wrapper.text()).not.toContain('无效链接')
  })
})
