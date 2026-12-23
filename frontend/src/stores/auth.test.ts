import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '@/api/client'

vi.mock('@/api', () => ({
  api: {
    me: vi.fn(),
  },
}))

import { api } from '@/api'
import { getStoredToken } from '@/api/client'
import { useAuthStore } from './auth'

describe('auth store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    window.localStorage.clear()
    vi.clearAllMocks()
  })

  it('stores the token and loads identity after a successful login', async () => {
    vi.mocked(api.me).mockResolvedValue({
      data: { user_id: 'zhang.wei', display_name: '张伟', role: 'editor' },
      etag: null,
    })
    const auth = useAuthStore()

    await auth.login('  dmp_editor_token  ')

    expect(auth.isAuthenticated).toBe(true)
    expect(auth.role).toBe('editor')
    expect(auth.displayName).toBe('张伟')
    expect(getStoredToken()).toBe('dmp_editor_token')
    expect(auth.can('editor')).toBe(true)
    expect(auth.can('admin')).toBe(false)
  })

  it('clears session when the token is rejected', async () => {
    vi.mocked(api.me).mockRejectedValue(new ApiError(401, 'unauthorized', 'bad token'))
    const auth = useAuthStore()

    await expect(auth.login('dmp_bad')).rejects.toBeInstanceOf(ApiError)

    expect(auth.isAuthenticated).toBe(false)
    expect(auth.me).toBeNull()
    expect(getStoredToken()).toBeNull()
    expect(auth.error).toBe('Token 无效或已被禁用')
  })
})
