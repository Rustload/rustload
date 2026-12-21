import { ApiError, api, type Settings } from '$lib/api'
import { i18n } from '$lib/i18n/index.svelte'
import { kibToBytes } from '$lib/utils/format'
import { SvelteMap } from 'svelte/reactivity'
import { theme } from './theme.svelte'
import { errorMessage, toasts } from './toasts.svelte'

type Section = keyof Settings

/** Before trying again a save that did not reach the server. */
const RETRY_MS = 5000

const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/**
 * Server settings, and the draft the settings pages edit. A change is saved on its own as soon as
 * the user is done with the field; there is no save button. Each section is saved apart, so that one
 * the server refuses does not hold the others back.
 */
class SettingsStore {
  current = $state<Settings | null>(null)
  draft = $state<Settings | null>(null)
  saving = $state(false)
  savedAt = $state<number | null>(null)
  /** What the server did not accept: sent again once it changes. */
  #refused = new SvelteMap<Section, { sent: string; message: string }>()
  /** Requests go one after the other: each sends all the settings, the newest ones must win. */
  #queue: Promise<unknown> = Promise.resolve()

  #edited: Section[] = $derived.by(() => {
    const { current, draft } = this
    return current && draft ? (Object.keys(draft) as Section[]).filter((key) => !same(draft[key], current[key])) : []
  })
  #errors = $derived(this.#edited.filter((key) => this.#refused.get(key)?.sent === JSON.stringify(this.draft![key])))

  dirty = $derived(this.#edited.length > 0)
  /** Edited sections the server has not seen, or whose fields are not all filled in yet. */
  pending: Section[] = $derived(this.#edited.filter((key) => !this.#errors.includes(key) && !this.#incomplete(key)))
  error = $derived(this.#errors.length ? this.#refused.get(this.#errors[0])!.message : null)
  /** The saved global speed limit in bytes/s, 0 when off. */
  speedLimit = $derived.by(() => {
    const d = this.current?.downloads
    return d?.speed_limit_enabled && d.speed_limit_kib > 0 ? kibToBytes(d.speed_limit_kib) : 0
  })

  /** Reads the settings, dropping unsaved edits. */
  async load(): Promise<void> {
    const settings = await api.settings.get()
    this.draft = null
    this.#accept(settings)
  }

  /** Reads the settings, which may have changed elsewhere, keeping unsaved edits. */
  async refresh(): Promise<void> {
    this.#accept(await api.settings.get())
  }

  /** Saves the sections edited so far. */
  save(): Promise<void> {
    return this.#enqueue(async () => {
      this.saving = true
      for (const section of this.pending) await this.#saveSection(section)
      this.saving = false
    })
  }

  async #saveSection(section: Section): Promise<void> {
    const sent = JSON.stringify(this.draft![section])
    try {
      const saved = await api.settings.save({ ...copy(this.current!), [section]: JSON.parse(sent) })
      // The server may have tidied the values up. Edits made meanwhile stay, for the next save.
      if (JSON.stringify(this.draft![section]) === sent) this.#set(this.draft!, section, saved)
      this.#accept(saved)
      this.#refused.delete(section)
      this.savedAt = Date.now()
    } catch (err) {
      this.#refused.set(section, { sent, message: errorMessage(err) })
      if (err instanceof ApiError && err.code === 'NETWORK') {
        setTimeout(() => this.#refused.get(section)?.sent === sent && this.#refused.delete(section), RETRY_MS)
      }
    }
  }

  /** Applies a change at once, outside the draft, keeping its unsaved edits. */
  patch(change: (settings: Settings) => void): Promise<void> {
    return this.#enqueue(async () => {
      if (!this.current) return
      const next = copy(this.current)
      change(next)
      try {
        this.#accept(await api.settings.save(next))
        change(this.draft!)
      } catch (err) {
        toasts.error(err)
      }
    })
  }

  // The theme and the speed limit apply at once instead of going through the draft.

  setTheme(changes: Partial<Settings['general']>): Promise<void> {
    if (this.current) theme.accept({ ...$state.snapshot(this.current.general), ...changes })
    return this.patch((s) => Object.assign(s.general, changes))
  }

  /** Global speed limit in KiB/s, null for none; the last value is kept for next time. */
  setSpeedLimit(kib: number | null): Promise<void> {
    return this.patch((s) => {
      s.downloads.speed_limit_enabled = kib !== null
      if (kib !== null) s.downloads.speed_limit_kib = kib
    })
  }

  setApiKey(apiKey: string): void {
    for (const settings of [this.current, this.draft]) if (settings) settings.integrations.api_key = apiKey
  }

  #enqueue(task: () => Promise<void>): Promise<void> {
    const run = this.#queue.then(task)
    this.#queue = run.catch(() => {})
    return run
  }

  /** The bot was just turned on: its token is next. */
  #incomplete(section: Section): boolean {
    const bot = this.draft!.telegram_bot
    return section === 'telegram_bot' && bot.enabled && !bot.token.trim()
  }

  #set<K extends Section>(target: Settings, section: K, from: Settings): void {
    target[section] = copy(from[section])
  }

  /** Takes the settings of the server; the sections being edited stay as they are in the draft. */
  #accept(settings: Settings): void {
    const edited = this.#edited
    this.current = settings
    if (!this.draft) this.draft = copy(settings)
    else {
      for (const key of Object.keys(settings) as Section[]) {
        if (!edited.includes(key)) this.#set(this.draft, key, settings)
      }
    }
    i18n.set(settings.general.language)
    theme.accept(settings.general)
  }
}

export const settings = new SettingsStore()
