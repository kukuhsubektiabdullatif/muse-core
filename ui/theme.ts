import type { ThemeMode } from './types'

const darkQuery = window.matchMedia('(prefers-color-scheme: dark)')

/** Resolve 'system' to dark/light and write it to <html data-theme>. */
export function applyTheme(mode: ThemeMode): void {
  const resolved = mode === 'system' ? (darkQuery.matches ? 'dark' : 'light') : mode
  document.documentElement.dataset.theme = resolved
}

/**
 * Apply a theme and, while it is 'system', re-apply whenever the OS preference
 * changes. Returns a cleanup that removes the listener.
 */
export function watchTheme(mode: ThemeMode): () => void {
  applyTheme(mode)
  if (mode !== 'system') return () => undefined
  const onChange = (): void => applyTheme('system')
  darkQuery.addEventListener('change', onChange)
  return () => darkQuery.removeEventListener('change', onChange)
}
