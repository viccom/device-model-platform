import { beforeEach, describe, expect, it } from 'vitest'
import { applyStoredTheme, THEME_STORAGE_KEY } from './theme'

describe('applyStoredTheme', () => {
  beforeEach(() => {
    window.localStorage.clear()
    delete document.documentElement.dataset.theme
  })

  it('applies the stored dark theme before the app mounts', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'dark')
    applyStoredTheme()
    expect(document.documentElement.dataset.theme).toBe('dark')
  })

  it('falls back to light for unknown values', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'sepia')
    applyStoredTheme()
    expect(document.documentElement.dataset.theme).toBe('light')
  })
})
