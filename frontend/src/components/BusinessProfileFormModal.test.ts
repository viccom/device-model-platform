import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    profiles: { create: vi.fn(), get: vi.fn() },
  },
}))

import { api } from '@/api'
import BusinessProfileFormModal from './BusinessProfileFormModal.vue'

describe('BusinessProfileFormModal', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.profiles.create).mockResolvedValue({
      data: {
        model_code: 'acme-dtz341',
        profile_id: 'billing',
        name: '计费子集',
        select: ['tag:ua'],
        extend: [],
        status: 'draft',
        desc: null,
        edit_version: 1,
        created_at: 1,
        updated_at: 1,
        published_at: null,
      },
      etag: '"1"',
    })
  })

  it('creates a business profile with select and extend payloads', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(BusinessProfileFormModal, {
      props: { open: true, modelCode: 'acme-dtz341' },
      global: { plugins: [pinia] },
    })
    await flushPromises()

    await wrapper.find('#profile-id').setValue('billing')
    await wrapper.find('#profile-name').setValue('计费子集')
    await wrapper.find('#profile-select').setValue('tag:ua')
    await wrapper.find('#profile-extend').setValue('[{"name":"tariff","data_type":"string"}]')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建')!.trigger('click')
    await flushPromises()

    expect(api.profiles.create).toHaveBeenCalledWith(
      'acme-dtz341',
      expect.objectContaining({
        profile_id: 'billing',
        select: ['tag:ua'],
        extend: [{ name: 'tariff', data_type: 'string' }],
      }),
    )
  })
})
