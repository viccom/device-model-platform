export const THEME_STORAGE_KEY = 'dmp_theme'

export function applyStoredTheme(): void {
  let theme = 'light'
  try {
    theme = window.localStorage.getItem(THEME_STORAGE_KEY) === 'dark' ? 'dark' : 'light'
  } catch {
    /* storage unavailable */
  }
  document.documentElement.dataset.theme = theme
}
