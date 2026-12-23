import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Document } from '@/api/types'

vi.mock('@/api', () => ({
  api: {
    documents: { list: vi.fn() },
  },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import DocumentsView from './DocumentsView.vue'

const document: Document = {
  doc_id: 'doc-1',
  owner_type: 'model',
  owner_id: 'acme-dtz341',
  doc_type: 'manual',
  title: 'DTZ341 用户手册',
  version: '1.0',
  lang: 'zh-CN',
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
  const wrapper = mount(DocumentsView, { global: { plugins: [pinia] } })
  await flushPromises()
  return wrapper
}

describe('DocumentsView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.documents.list).mockResolvedValue({
      data: { items: [document, { ...document, doc_id: 'doc-2' }], limit: 2, offset: 0 },
      etag: null,
    })
  })

  it('renders external links through the safe link component', async () => {
    const wrapper = await mountView()
    expect(wrapper.findAll('tbody tr')).toHaveLength(2)
    expect(wrapper.find('a').attributes('href')).toBe('https://example.com/manual.pdf')
    expect(wrapper.text()).not.toContain('无效链接')
  })

  it('falls back to the previous page when the next page is empty', async () => {
    vi.mocked(api.documents.list)
      .mockResolvedValueOnce({
        data: { items: [document, { ...document, doc_id: 'doc-2' }], limit: 2, offset: 0 },
        etag: null,
      })
      .mockResolvedValueOnce({ data: { items: [], limit: 2, offset: 2 }, etag: null })
      .mockResolvedValueOnce({
        data: { items: [document, { ...document, doc_id: 'doc-2' }], limit: 2, offset: 0 },
        etag: null,
      })
    const wrapper = await mountView()

    await wrapper.findAll('.pager button').find((button) => button.text() === '下一页')!.trigger('click')
    await flushPromises()

    expect(api.documents.list).toHaveBeenCalledTimes(3)
    expect(api.documents.list).toHaveBeenLastCalledWith({
      owner_type: undefined,
      owner_id: undefined,
      doc_type: undefined,
      limit: 2,
      offset: 0,
    })
  })
})
