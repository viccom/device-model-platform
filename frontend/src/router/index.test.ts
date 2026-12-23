import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError, storeToken } from '@/api/client'

vi.mock('@/api', () => ({
  api: { me: vi.fn() },
}))

import { api } from '@/api'
import router from './index'

describe('router guard', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    window.localStorage.clear()
    vi.mocked(api.me).mockReset()
  })

  it('redirects to login with a bootstrap reason when identity cannot be loaded', async () => {
    storeToken('dmp_token')
    vi.mocked(api.me).mockRejectedValue(new ApiError(500, 'internal', 'boom'))

    await router.push('/models')
    await router.isReady()

    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.reason).toBe('bootstrap')
    expect(router.currentRoute.value.query.redirect).toBe('/models')
  })

  it('enters the app and updates the document title when identity loads', async () => {
    storeToken('dmp_token')
    vi.mocked(api.me).mockResolvedValue({
      data: { user_id: 'admin', display_name: 'Admin', role: 'admin' },
      etag: null,
    })

    await router.push('/overview')

    expect(router.currentRoute.value.path).toBe('/overview')
    expect(document.title).toContain('总览')
  })

  it('renders a named not-found route instead of silently redirecting', async () => {
    storeToken('dmp_token')
    vi.mocked(api.me).mockResolvedValue({
      data: { user_id: 'admin', display_name: 'Admin', role: 'admin' },
      etag: null,
    })

    await router.push('/does-not-exist')

    expect(router.currentRoute.value.name).toBe('not-found')
  })
})
