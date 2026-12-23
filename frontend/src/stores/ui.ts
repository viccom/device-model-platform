import { ref } from 'vue'
import { defineStore } from 'pinia'
import { THEME_STORAGE_KEY } from '@/utils/theme'

export type Theme = 'light' | 'dark'

export interface ConfirmOptions {
  title: string
  message: string
  confirmText?: string
  cancelText?: string
  danger?: boolean
}

interface ConfirmState {
  open: boolean
  title: string
  message: string
  confirmText: string
  cancelText: string
  danger: boolean
  resolve: ((value: boolean) => void) | null
}

export const useUiStore = defineStore('ui', () => {
  const stored = typeof localStorage !== 'undefined' ? localStorage.getItem(THEME_STORAGE_KEY) : null
  const theme = ref<Theme>(stored === 'dark' ? 'dark' : 'light')
  const paletteOpen = ref(false)
  const confirmState = ref<ConfirmState>({
    open: false,
    title: '',
    message: '',
    confirmText: '确认',
    cancelText: '取消',
    danger: false,
    resolve: null,
  })

  function applyTheme() {
    document.documentElement.dataset.theme = theme.value
  }

  function setTheme(next: Theme) {
    theme.value = next
    try {
      localStorage.setItem(THEME_STORAGE_KEY, next)
    } catch {
      /* ignore */
    }
    applyTheme()
  }

  function toggleTheme() {
    setTheme(theme.value === 'light' ? 'dark' : 'light')
  }

  function openPalette() {
    paletteOpen.value = true
  }

  function closePalette() {
    paletteOpen.value = false
  }

  function confirm(options: ConfirmOptions): Promise<boolean> {
    confirmState.value.resolve?.(false)
    return new Promise((resolve) => {
      confirmState.value = {
        open: true,
        title: options.title,
        message: options.message,
        confirmText: options.confirmText ?? '确认',
        cancelText: options.cancelText ?? '取消',
        danger: options.danger ?? false,
        resolve,
      }
    })
  }

  function resolveConfirm(value: boolean) {
    const resolver = confirmState.value.resolve
    confirmState.value.open = false
    confirmState.value.resolve = null
    resolver?.(value)
  }

  return {
    theme,
    paletteOpen,
    confirmState,
    applyTheme,
    setTheme,
    toggleTheme,
    openPalette,
    closePalette,
    confirm,
    resolveConfirm,
  }
})
