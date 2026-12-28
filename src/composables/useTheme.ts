import { inject, provide, ref, watch, type InjectionKey } from 'vue'
export type Theme = 'system' | 'light' | 'dark'
const themeKey: InjectionKey<ReturnType<typeof createTheme>> = Symbol('theme')
export function createTheme() {
  const theme = ref<Theme>('system')
  try {
    const saved = localStorage.getItem('kikyovoice.theme')
    if (saved === 'light' || saved === 'dark' || saved === 'system') theme.value = saved
  } catch { /* System appearance works without browser storage. */ }
  watch(theme, value => {
    document.documentElement.dataset.theme = value
    try { localStorage.setItem('kikyovoice.theme', value) } catch { /* Appearance still applies for this session. */ }
  }, { immediate: true })
  const state = { theme }
  provide(themeKey, state)
  return state
}
export function useTheme() {
  const state = inject(themeKey)
  if (!state) throw new Error('主题尚未初始化。')
  return state
}
