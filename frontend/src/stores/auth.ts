import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import { ApiError, getStoredToken, storeToken } from '@/api/client'
import type { Me, Role } from '@/api/types'
import { roleAllows } from '@/utils/format'

export const useAuthStore = defineStore('auth', () => {
  const token = ref<string | null>(getStoredToken())
  const me = ref<Me | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  const isAuthenticated = computed(() => Boolean(token.value))
  const role = computed<Role>(() => me.value?.role ?? 'viewer')
  const displayName = computed(() => me.value?.display_name ?? me.value?.user_id ?? '')

  function can(required: Role): boolean {
    return roleAllows(role.value, required)
  }

  function clearSession() {
    token.value = null
    me.value = null
    storeToken(null)
  }

  async function fetchMe(): Promise<Me> {
    const { data } = await api.me()
    me.value = data
    return data
  }

  async function login(rawToken: string): Promise<void> {
    const value = rawToken.trim()
    if (!value) {
      error.value = '请输入 API Token'
      throw new Error('token required')
    }
    loading.value = true
    error.value = null
    token.value = value
    storeToken(value)
    try {
      await fetchMe()
    } catch (err) {
      clearSession()
      error.value =
        err instanceof ApiError && err.status === 401
          ? 'Token 无效或已被禁用'
          : err instanceof Error
            ? err.message
            : String(err)
      throw err
    } finally {
      loading.value = false
    }
  }

  async function bootstrap(): Promise<void> {
    if (!token.value || me.value) return
    loading.value = true
    try {
      await fetchMe()
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) clearSession()
      error.value = err instanceof Error ? err.message : String(err)
    } finally {
      loading.value = false
    }
  }

  function logout() {
    clearSession()
    error.value = null
  }

  return {
    token,
    me,
    loading,
    error,
    isAuthenticated,
    role,
    displayName,
    can,
    login,
    bootstrap,
    logout,
    fetchMe,
  }
})
