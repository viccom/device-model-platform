import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    vendors: { list: vi.fn() },
    categories: { list: vi.fn() },
    models: { create: vi.fn(), get: vi.fn() },
  },
}))

import { api } from '@/api'
import ModelFormModal from './ModelFormModal.vue'

describe('ModelFormModal', () => {
  beforeEach(() => {
    vi.resetAllMocks()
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
    vi.mocked(api.models.create).mockResolvedValue({
      data: {
        model_code: 'acme-dtz341',
        vendor_id: 'acme',
        category_id: 'meter',
        model_no: 'DTZ341',
        name: null,
        desc: null,
        identifiers: [],
        aliases: [],
        oem_equivalents: [],
        doc_refs: [],
        status: 'active',
        extensions: { x_scale: 0.1 },
        created_at: 1,
        updated_at: 1,
      },
      etag: '"1"',
    })
  })

  it('submits x_* extensions as a JSON object', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(ModelFormModal, {
      props: { open: true },
      global: { plugins: [pinia] },
    })
    await flushPromises()

    await wrapper.find('#model-code').setValue('acme-dtz341')
    await wrapper.find('#model-no').setValue('DTZ341')
    await wrapper.find('#model-vendor').setValue('acme')
    await wrapper.find('#model-category').setValue('meter')
    await wrapper.find('#model-extensions').setValue('{"x_scale":0.1}')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建')!.trigger('click')
    await flushPromises()

    expect(api.models.create).toHaveBeenCalledWith(
      expect.objectContaining({
        vendor_id: 'acme',
        category_id: 'meter',
        extensions: { x_scale: 0.1 },
      }),
    )
  })
})
