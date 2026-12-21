import { t } from '$lib/i18n/index.svelte'

/**
 * Set by the desktop app on its window: `local` when Rustload runs inside the app, `gateway` when
 * the window shows a Rustload server. Undefined in a browser.
 */
export const appWindow = (window as Window & { rustloadApp?: 'local' | 'gateway' }).rustloadApp

// `navigator.platform` is deprecated: Chromium browsers expose `userAgentData`, the others the user agent.
const nav = navigator as Navigator & { userAgentData?: { platform: string } }
const platform = nav.userAgentData?.platform || nav.userAgent

export const isWindows = /windows/i.test(platform)
/** Apple devices show ⌘ where the others show Ctrl. */
export const isApple = /mac|iphone|ipad|ipod/i.test(platform)

/** Where the desktop app's icon is: the notification area, or the menu bar on macOS. */
export function iconPlace(): string {
  return t(isApple ? 'app.placeMac' : 'app.place')
}
