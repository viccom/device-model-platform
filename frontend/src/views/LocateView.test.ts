import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    search: vi.fn(),
  },
}))

import { api } from '@/api'
import type { SearchCandidate } from '@/api/types'
import LocateView from './LocateView.vue'

const candidate: SearchCandidate = {
  model_code: 'acme-dtz341',
  vendor_id: 'acme',
  vendor_name: 'ACME Electric',
  model_no: 'DTZ341',
  name: '三相多功能电表',
  status: 'active',
  latest_published_revision: 3,
  matched_on: 'model_no',
  score: 0.96,
}

async function mountView(path = '/locate') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/locate', component: LocateView },
      { path: '/models', component: { template: '<div />' } },
      { path: '/models/:code', component: { template: '<div />' } },
    ],
  })
  await router.push(path)
  await router.isReady()
  const wrapper = mount(LocateView, { global: { plugins: [router] } })
  await flushPromises()
  return { wrapper, router }
}

describe('LocateView', () => {
  beforeEach(() => {
    vi.mocked(api.search).mockReset()
  })

  it('shows a unique match and opens the model detail', async () => {
    vi.mocked(api.search).mockResolvedValue({
      data: { status: 'unique', candidates: [candidate] },
      etag: null,
    })
    const { wrapper, router } = await mountView()

    await wrapper.find('[data-testid="locate-input"]').setValue('dtz341')
    await wrapper.find('form').trigger('submit')
    await flushPromises()

    expect(api.search).toHaveBeenCalledWith({ q: 'dtz341', limit: 50 })
    expect(wrapper.text()).toContain('唯一命中')
    expect(wrapper.find('[data-testid="locate-result"]').text()).toContain('acme-dtz341')

    await wrapper.find('[data-testid="locate-result"] button').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/models/acme-dtz341')
  })

  it('renders every candidate in ambiguous mode', async () => {
    vi.mocked(api.search).mockResolvedValue({
      data: {
        status: 'ambiguous',
        candidates: [
          candidate,
          { ...candidate, model_code: 'acme-dtz341b', model_no: 'DTZ341B', matched_on: 'alias', score: 0.86 },
        ],
      },
      etag: null,
    })
    const { wrapper } = await mountView()

    await wrapper.find('[data-testid="locate-input"]').setValue('dtz')
    await wrapper.find('form').trigger('submit')
    await flushPromises()

    expect(wrapper.text()).toContain('多候选（2 条）')
    expect(wrapper.findAll('[data-testid="locate-result"]')).toHaveLength(2)
    expect(wrapper.text()).toContain('别名')
  })

  it('shows a helpful empty state when nothing matches', async () => {
    vi.mocked(api.search).mockResolvedValue({
      data: { status: 'none', candidates: [] },
      etag: null,
    })
    const { wrapper } = await mountView()

    await wrapper.find('[data-testid="locate-input"]').setValue('xyz')
    await wrapper.find('form').trigger('submit')
    await flushPromises()

    expect(wrapper.text()).toContain('未命中任何型号')
    expect(wrapper.text()).toContain('没有匹配结果')
  })
})
