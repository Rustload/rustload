import type { Settings } from '$lib/api'
import { darkVariant, lightVariant, variant, type DarkVariant, type LightVariant, type Variant } from '$lib/themes'
import { readStored, writeStored } from '$lib/utils/storage'

export type ThemePreference = 'dark' | 'light' | 'system'

/** Read by `public/theme-init.js` too, before the first paint. */
const MODE = 'rustload.theme'
const LIGHT = 'rustload.theme.light'
const DARK = 'rustload.theme.dark'
const media = window.matchMedia('(prefers-color-scheme: dark)')

function storedMode(): ThemePreference {
  const value = readStored(MODE)
  return value === 'dark' || value === 'light' ? value : 'system'
}

/** The look in use: a light and a dark variant, and which of the two shows (the system's choice by default). */
class Theme {
  mode = $state<ThemePreference>(storedMode())
  light = $state<LightVariant>(lightVariant(readStored(LIGHT)))
  dark = $state<DarkVariant>(darkVariant(readStored(DARK)))
  systemDark = $state(media.matches)
  current: Variant = $derived(
    variant(this.mode === 'dark' || (this.mode === 'system' && this.systemDark) ? this.dark : this.light),
  )

  constructor() {
    media.addEventListener('change', (event) => {
      this.systemDark = event.matches
      this.#apply()
    })
    this.#apply()
  }

  /** Takes over the look saved on the server. */
  accept(general: Settings['general']): void {
    this.mode = general.theme
    this.light = lightVariant(general.light_variant)
    this.dark = darkVariant(general.dark_variant)
    writeStored(MODE, this.mode)
    writeStored(LIGHT, this.light)
    writeStored(DARK, this.dark)
    this.#apply()
  }

  #apply(): void {
    const root = document.documentElement
    root.classList.toggle('dark', this.current.dark)
    root.dataset.variant = this.current.id
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', this.current.flow)
  }
}

export const theme = new Theme()
