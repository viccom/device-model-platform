import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    versions: { create: vi.fn() },
  },
}))

import { api } from '@/api'
import type { ModelVersion } from '@/api/types'
import VersionCreateModal from './VersionCreateModal.vue'

const source: ModelVersion = {
  model_code: 'acme-dtz341',
  revision: 1,
  label: '2026',
  status: 'published',
  hardware_rev: 'A',
  firmware_range: null,
  compat: null,
  content: { params: [], tags: [], comm_profiles: [] },
  content_hash: null,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
  published_at: 1,
  retired_at: null,
}

describe('VersionCreateModal', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.versions.create).mockResolvedValue({
      data: { ...source, revision: 2, status: 'draft', published_at: null },
      etag: '"1"',
    })
  })

  it('creates a draft from an existing revision', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(VersionCreateModal, {
      props: { open: true, modelCode: 'acme-dtz341', versions: [source] },
      global: { plugins: [pinia] },
    })

    await wrapper.find('#version-label').setValue('2027 年款')
    await wrapper.find('#version-copy').setValue('1')
    await wrapper.findAll('button').find((button) => button.text().trim() === '创建草稿')!.trigger('click')
    await flushPromises()

    expect(api.versions.create).toHaveBeenCalledWith('acme-dtz341', {
      label: '2027 年款',
      from_revision: 1,
    })
  })
})
