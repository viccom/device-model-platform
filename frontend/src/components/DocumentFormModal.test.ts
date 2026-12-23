import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    documents: { create: vi.fn(), get: vi.fn() },
  },
}))

import { api } from '@/api'
import DocumentFormModal from './DocumentFormModal.vue'

describe('DocumentFormModal', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.documents.create).mockResolvedValue({
      data: {
        doc_id: 'doc-1',
        owner_type: 'model',
        owner_id: 'acme-dtz341',
        doc_type: 'manual',
        title: '现场手册',
        version: null,
        lang: 'zh-CN',
        uri: 'https://example.com/manual.pdf',
        checksum: null,
        notes: null,
        edit_version: 1,
        created_at: 1,
        updated_at: 1,
      },
      etag: '"1"',
    })
  })

  it('registers a document with a prefilled owner', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(DocumentFormModal, {
      props: {
        open: true,
        defaultOwner: { owner_type: 'model', owner_id: 'acme-dtz341' },
      },
      global: { plugins: [pinia] },
    })

    await wrapper.find('#doc-title').setValue('现场手册')
    await wrapper.find('#doc-uri').setValue('https://example.com/manual.pdf')
    await wrapper.findAll('button').find((button) => button.text().trim() === '登记')!.trigger('click')
    await flushPromises()

    expect(api.documents.create).toHaveBeenCalledWith(
      expect.objectContaining({
        owner_type: 'model',
        owner_id: 'acme-dtz341',
        title: '现场手册',
        uri: 'https://example.com/manual.pdf',
      }),
    )
  })
})
