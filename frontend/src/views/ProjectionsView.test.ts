import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    projections: { list: vi.fn(), create: vi.fn(), publish: vi.fn() },
    models: { list: vi.fn() },
    bundleText: vi.fn(),
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'
import ProjectionsView from './ProjectionsView.vue'

const draft = {
  name: 'hmi-display',
  version: 1,
  output_schema: 1,
  rules: {},
  status: 'draft' as const,
  content_hash: null,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
  published_at: null,
}

const published = {
  ...draft,
  name: 'rs-iot-edge',
  version: 3,
  status: 'published' as const,
  content_hash: `sha256:${'b'.repeat(64)}`,
  published_at: 1,
}

describe('ProjectionsView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.projections.list).mockResolvedValue({ data: { items: [draft, published] }, etag: null })
    vi.mocked(api.models.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.bundleText).mockResolvedValue({
      text: JSON.stringify({ schema: 1, projection: 'rs-iot-edge@3', models: [] }),
      etag: null,
    })
    vi.mocked(api.projections.publish).mockResolvedValue({
      data: { name: 'hmi-display', version: 1, status: 'published', content_hash: 'sha256:cc' },
      etag: null,
    })
    vi.mocked(api.projections.create).mockResolvedValue({
      data: { ...draft, name: 'billing', version: 2, output_schema: 1, rules: { include: {} } },
      etag: '"1"',
    })
  })

  it('previews published projections and publishes a draft after confirmation', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore(pinia)
    auth.token = 'dmp_test'
    auth.me = { user_id: 'admin', display_name: 'Admin', role: 'admin' }
    const ui = useUiStore(pinia)
    vi.spyOn(ui, 'confirm').mockResolvedValue(true)
    const wrapper = mount(ProjectionsView, { global: { plugins: [pinia] } })
    await flushPromises()

    expect(api.bundleText).toHaveBeenCalledWith({ projection: 'rs-iot-edge@3', models: undefined })
    expect(wrapper.find('pre.json-viewer').text()).toContain('rs-iot-edge@3')

    const draftCard = wrapper.findAll('.projection-card').find((card) => card.text().includes('hmi-display@1'))!
    await draftCard.findAll('button').find((button) => button.text() === '发布')!.trigger('click')
    await flushPromises()

    expect(api.projections.publish).toHaveBeenCalledWith('hmi-display', 1)
  })

  it('creates a projection from the rules JSON form', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore(pinia)
    auth.token = 'dmp_test'
    auth.me = { user_id: 'editor', display_name: 'Editor', role: 'editor' }
    const wrapper = mount(ProjectionsView, { global: { plugins: [pinia] } })
    await flushPromises()

    await wrapper.findAll('button').find((button) => button.text().includes('新建投影'))!.trigger('click')
    await flushPromises()
    await wrapper.find('#projection-name').setValue('billing')
    await wrapper.find('#projection-version').setValue('2')
    await wrapper.find('#projection-rules').setValue('{"include":{"tags":"all"}}')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建')!.trigger('click')
    await flushPromises()

    expect(api.projections.create).toHaveBeenCalledWith({
      name: 'billing',
      version: 2,
      output_schema: 1,
      rules: { include: { tags: 'all' } },
    })
  })
})
