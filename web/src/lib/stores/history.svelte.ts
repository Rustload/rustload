import { api, type Package } from '$lib/api'
import { runWithToast, toasts } from './toasts.svelte'

const PAGE = 40
/** The most the server gives at once. */
const MAX = 500

/** Finished packages, newest first; more are fetched as the list is scrolled. */
class History {
  items = $state<Package[]>([])
  /** Packages matching the search and folder shown. */
  total = $state(0)
  /** Every finished package, whatever is shown. */
  count = $state(0)
  loading = $state(false)
  /** The last request failed: it is tried again when the user asks for more, or after a change. */
  failed = $state(false)
  /** What is on screen is about to be fetched again. */
  stale = $state(false)
  loaded = $state(false)
  more = $derived(this.items.length < this.total)

  #query = ''
  #folder: number | null = null
  #timer: ReturnType<typeof setTimeout> | undefined
  #requestId = 0

  /** Shows the packages matching a search and a folder. */
  show(query: string, folder: number | null): void {
    query = query.trim()
    if (query === this.#query && folder === this.#folder) return
    const typing = query !== this.#query
    this.#query = query
    this.#folder = folder
    if (this.loaded) this.#later(typing ? 200 : 0, PAGE)
  }

  /** Something changed on the server: fetches again what is on screen. */
  invalidate(delay = 200): void {
    this.#later(delay, Math.max(PAGE, this.items.length))
  }

  async load(limit = PAGE): Promise<void> {
    const requestId = ++this.#requestId
    this.loading = true
    this.failed = false
    try {
      const items: Package[] = []
      let total = 0
      do {
        const page = await api.history.list(this.#query, Math.min(limit, MAX), items.length, this.#folder)
        if (requestId !== this.#requestId) return
        items.push(...page.items)
        total = page.items.length ? page.total : items.length
      } while (items.length < Math.min(limit, total))
      this.items = items
      this.#counted(total)
      this.loaded = true
      this.stale = false
    } catch (err) {
      if (requestId === this.#requestId) this.#fail(err)
    } finally {
      if (requestId === this.#requestId) this.loading = false
    }
  }

  async loadMore(): Promise<void> {
    if (this.loading || !this.more) return
    const requestId = ++this.#requestId
    this.loading = true
    this.failed = false
    try {
      const page = await api.history.list(this.#query, PAGE, this.items.length, this.#folder)
      if (requestId !== this.#requestId) return
      const known = new Set(this.items.map((p) => p.id))
      this.items.push(...page.items.filter((p) => !known.has(p.id)))
      this.#counted(page.total)
    } catch (err) {
      if (requestId === this.#requestId) this.#fail(err)
    } finally {
      if (requestId === this.#requestId) this.loading = false
    }
  }

  package(id: number): Package | undefined {
    return this.items.find((p) => p.id === id)
  }

  async run(action: () => Promise<unknown>): Promise<boolean> {
    const ok = await runWithToast(action)
    if (ok) this.invalidate(0)
    return ok
  }

  #later(delay: number, limit: number): void {
    this.stale = true
    clearTimeout(this.#timer)
    this.#timer = setTimeout(() => this.load(limit), delay)
  }

  #fail(err: unknown): void {
    this.failed = true
    toasts.error(err)
  }

  #counted(total: number): void {
    this.total = total
    if (!this.#query && this.#folder === null) this.count = total
  }
}

export const history = new History()
