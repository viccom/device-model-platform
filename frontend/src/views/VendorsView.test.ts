import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    vendors: { list: vi.fn(), create: vi.fn() },
    models: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import VendorsView from './VendorsView.vue'

describe('VendorsView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.vendors.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.models.list).mockResolvedValue({ data: { items: [], limit: 200, offset: 0 }, etag: null })
    vi.mocked(api.vendors.create).mockResolvedValue({
      data: {
        vendor_id: 'acme',
        name: 'ACME',
        aliases: [],
        desc: null,
        extensions: { x_region: 'cn' },
        created_at: 1,
        updated_at: 1,
      },
      etag: '"1"',
    })
  })

  it('creates a vendor with x_* extensions', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const auth = useAuthStore(pinia)
    auth.token = 'dmp_test'
    auth.me = { user_id: 'editor', display_name: 'Editor', role: 'editor' }
    const wrapper = mount(VendorsView, { global: { plugins: [pinia] } })
    await flushPromises()

    await wrapper.findAll('button').find((button) => button.text().includes('新建厂商'))!.trigger('click')
    await wrapper.find('#vendor-id').setValue('acme')
    await wrapper.find('#vendor-name').setValue('ACME')
    await wrapper.find('#vendor-extensions').setValue('{"x_region":"cn"}')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建')!.trigger('click')
    await flushPromises()

    expect(api.vendors.create).toHaveBeenCalledWith(
      expect.objectContaining({ extensions: { x_region: 'cn' } }),
    )
  })
})
