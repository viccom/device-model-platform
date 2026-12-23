import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: {
    versions: {
      get: vi.fn(),
      patch: vi.fn(),
      publish: vi.fn(),
      retire: vi.fn(),
      delete: vi.fn(),
    },
    models: {
      get: vi.fn(),
    },
  },
}))

import { api } from '@/api'
import { ApiError } from '@/api/client'
import type { ApiResponse } from '@/api/client'
import type { DeviceModel, ModelVersion, Role } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'
import VersionDetailView from './VersionDetailView.vue'

const model: DeviceModel = {
  model_code: 'acme-dtz341',
  vendor_id: 'acme',
  category_id: 'meter',
  model_no: 'DTZ341',
  name: '三相多功能电表',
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

const draftVersion: ModelVersion = {
  model_code: 'acme-dtz341',
  revision: 1,
  label: '2027 年款',
  status: 'draft',
  hardware_rev: 'C',
  firmware_range: '>=2.1',
  compat: null,
  content: { params: [], tags: [], comm_profiles: [] },
  content_hash: null,
  edit_version: 1,
  created_at: 1,
  updated_at: 1,
  published_at: null,
  retired_at: null,
}

const publishedVersion: ModelVersion = {
  ...draftVersion,
  status: 'published',
  content_hash: `sha256:${'a'.repeat(64)}`,
  edit_version: 2,
  published_at: 2,
}

const modelResponse: ApiResponse<DeviceModel> = { data: model, etag: '"1"' }
const draftResponse: ApiResponse<ModelVersion> = { data: draftVersion, etag: '"1"' }
const publishedResponse: ApiResponse<ModelVersion> = { data: publishedVersion, etag: '"2"' }

function buttonByText(wrapper: ReturnType<typeof mount>, text: string) {
  const button = wrapper.findAll('button').find((item) => item.text().includes(text))
  if (!button) throw new Error(`button not found: ${text}`)
  return button
}

async function mountView(role: Role) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const auth = useAuthStore(pinia)
  auth.token = 'dmp_test'
  auth.me = { user_id: 'tester', display_name: 'Tester', role }
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/models/:code/versions/:rev', component: { template: '<div />' } },
      { path: '/models/:code', component: { template: '<div />' } },
    ],
  })
  await router.push('/models/acme-dtz341/versions/1')
  await router.isReady()
  const wrapper = mount(VersionDetailView, {
    props: { code: 'acme-dtz341', rev: '1' },
    global: { plugins: [pinia, router] },
  })
  await flushPromises()
  return { wrapper, pinia, router }
}

describe('VersionDetailView', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(api.models.get).mockResolvedValue(modelResponse)
    vi.mocked(api.versions.get).mockResolvedValue(draftResponse)
  })

  it('disables write and publish controls for viewers with a reason', async () => {
    const { wrapper } = await mountView('viewer')

    const edit = buttonByText(wrapper, '编辑草稿')
    const publish = buttonByText(wrapper, '发布版本')
    expect(edit.attributes('disabled')).toBeDefined()
    expect(edit.attributes('title')).toBe('需要 editor 或 admin 角色')
    expect(publish.attributes('disabled')).toBeDefined()
    expect(publish.attributes('title')).toBe('需要 admin 角色')
    expect(wrapper.text()).toContain('当前角色为 viewer')
  })

  it('confirms and publishes a draft as admin, then reloads the frozen version', async () => {
    vi.mocked(api.versions.get)
      .mockResolvedValueOnce(draftResponse)
      .mockResolvedValueOnce(publishedResponse)
    vi.mocked(api.versions.publish).mockResolvedValue({
      data: {
        model_code: 'acme-dtz341',
        revision: 1,
        status: 'published',
        content_hash: publishedVersion.content_hash!,
      },
      etag: null,
    })
    const { wrapper, pinia } = await mountView('admin')
    const ui = useUiStore(pinia)
    const confirmSpy = vi.spyOn(ui, 'confirm').mockResolvedValue(true)

    await buttonByText(wrapper, '发布版本').trigger('click')
    await flushPromises()

    expect(confirmSpy).toHaveBeenCalledWith(expect.objectContaining({ title: '发布版本' }))
    expect(api.versions.publish).toHaveBeenCalledWith('acme-dtz341', 1)
    expect(wrapper.text()).toContain('版本已发布，content_hash')
    expect(wrapper.find('.badge-published').exists()).toBe(true)
  })

  it('rejects malformed content JSON before calling PATCH', async () => {
    const { wrapper } = await mountView('editor')

    await buttonByText(wrapper, '编辑草稿').trigger('click')
    await flushPromises()
    await wrapper.find('#edit-content').setValue('{bad json')
    await buttonByText(wrapper, '保存草稿').trigger('click')
    await flushPromises()

    expect(api.versions.patch).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('content JSON 解析失败')
  })

  it('explains stale ETag failures and offers a retry path', async () => {
    vi.mocked(api.versions.patch).mockRejectedValue(
      new ApiError(412, 'precondition_failed', 'if-match mismatch'),
    )
    const { wrapper } = await mountView('editor')

    await buttonByText(wrapper, '编辑草稿').trigger('click')
    await flushPromises()
    await buttonByText(wrapper, '保存草稿').trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('内容已被其他人修改，请刷新后重试')
  })

  it('lists backend validation detail paths instead of hiding them', async () => {
    vi.mocked(api.versions.patch).mockRejectedValue(
      new ApiError(400, 'validation_failed', 'request validation failed', [
        { path: 'tags/0/addr_template', message: 'unsupported address template' },
      ]),
    )
    const { wrapper } = await mountView('editor')

    await buttonByText(wrapper, '编辑草稿').trigger('click')
    await flushPromises()
    await buttonByText(wrapper, '保存草稿').trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('tags/0/addr_template')
    expect(wrapper.text()).toContain('unsupported address template')
  })
})
