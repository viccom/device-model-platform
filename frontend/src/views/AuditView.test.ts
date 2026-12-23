import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/api', () => ({
  api: { audit: { list: vi.fn() } },
}))

import { api } from '@/api'
import { useAuthStore } from '@/stores/auth'
import AuditView from './AuditView.vue'

async function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const auth = useAuthStore(pinia)
  auth.token = 'dmp_test'
  auth.me = { user_id: 'admin', display_name: 'Admin', role: 'admin' }
  const wrapper = mount(AuditView, { global: { plugins: [pinia] } })
  await flushPromises()
  return wrapper
}

describe('AuditView', () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.audit.list).mockResolvedValue({
      data: {
        items: [
          {
            id: 1,
            ts: 1_700_000_000,
            actor: 'bootstrap',
            action: 'version.publish',
            entity_type: 'model_version',
            entity_id: 'acme-dtz341@1',
            detail: { content_hash: 'sha256:abc' },
          },
        ],
        limit: 2,
        offset: 0,
      },
      etag: null,
    })
  })

  it('renders audit rows and filters by action', async () => {
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('version.publish')
    expect(wrapper.text()).toContain('acme-dtz341@1')

    const chip = wrapper.findAll('.chip').find((item) => item.text() === 'version.publish')!
    await chip.trigger('click')
    await new Promise((resolve) => window.setTimeout(resolve, 300))

    expect(api.audit.list).toHaveBeenLastCalledWith({
      entity_type: undefined,
      entity_id: undefined,
      action: 'version.publish',
      limit: 2,
      offset: 0,
    })
  })
})
