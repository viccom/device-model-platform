import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    categories: { list: vi.fn(), create: vi.fn() },
    models: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import CategoriesView from './CategoriesView.vue'

describe('CategoriesView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.categories.list).mockResolvedValue({ data: { items: [] }, etag: null })
    vi.mocked(api.models.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.categories.create).mockResolvedValue({
      data: {
        category_id: 'meter',
        parent_id: null,
        name: '电表',
        desc: null,
        semantic_tags: [],
        extensions: { x_icon: 'meter' },
        created_at: 1,
        updated_at: 1,
      },
      etag: '"1"',
    })
  })

  it('creates a category with x_* extensions', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore(pinia)
    auth.token = 'dmp_test'
    auth.me = { user_id: 'editor', display_name: 'Editor', role: 'editor' }
    const wrapper = mount(CategoriesView, { global: { plugins: [pinia] } })
    await flushPromises()

    await wrapper.findAll('button').find((button) => button.text().includes('新建品类'))!.trigger('click')
    await wrapper.find('#category-id').setValue('meter')
    await wrapper.find('#category-name').setValue('电表')
    await wrapper.find('#category-extensions').setValue('{"x_icon":"meter"}')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建')!.trigger('click')
    await flushPromises()

    expect(api.categories.create).toHaveBeenCalledWith(
      expect.objectContaining({ extensions: { x_icon: 'meter' } }),
    )
  })
})
