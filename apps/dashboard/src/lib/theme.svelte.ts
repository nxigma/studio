export type ThemeMode = 'system' | 'light' | 'dark'

const STORAGE_KEY = 'rustnx-studio-theme'

class ThemeStore {
  mode = $state<ThemeMode>('system')

  init() {
    const saved = localStorage.getItem(STORAGE_KEY) as ThemeMode | null
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      this.mode = saved
    }
    this.#apply()

    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const onChange = () => {
      if (this.mode === 'system') this.#apply()
    }
    mq.addEventListener('change', onChange)
    return () => mq.removeEventListener('change', onChange)
  }

  set(mode: ThemeMode) {
    this.mode = mode
    localStorage.setItem(STORAGE_KEY, mode)
    this.#apply()
  }

  #apply() {
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches
    const isDark = this.mode === 'dark' || (this.mode === 'system' && prefersDark)
    document.documentElement.classList.toggle('dark', isDark)
  }
}

export const theme = new ThemeStore()
