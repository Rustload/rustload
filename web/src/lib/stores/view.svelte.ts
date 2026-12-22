import type { Package } from '$lib/api'
import { router } from '$lib/router.svelte'
import { hasFailure, isMovingPackage } from '$lib/utils/packages'
import { history } from './history.svelte'
import { queue } from './queue.svelte'

export type Filter = 'all' | 'active' | 'waiting' | 'done' | 'failed'
export const FILTERS: Filter[] = ['all', 'active', 'waiting', 'done', 'failed']

/** Pages of earlier versions, kept for bookmarks and the desktop app. */
const MOVED: Record<string, string> = {
  queue: '/',
  history: '/done',
  logs: '/settings/system',
}
const MOVED_SETTINGS: Record<string, string> = {
  schedule: 'downloads',
  postprocess: 'downloads',
  notifications: 'connections',
  integrations: 'connections',
  security: 'general',
  about: 'system',
}

export function filterPath(filter: Filter): string {
  return filter === 'all' ? '/' : `/${filter}`
}

function matches(pkg: Package, needle: string): boolean {
  return (
    pkg.name.toLowerCase().includes(needle) ||
    pkg.files.some((f) => (f.filename ?? f.url).toLowerCase().includes(needle))
  )
}

/**
 * What the download list shows: the filter and folder come from the address, the search from the
 * field at the top. One list, cut into what moves, what needs the user, what waits and what is done.
 */
class View {
  page = $derived(router.segments[0] ?? '')
  /** The settings and statistics replace the list (and the filters of the rail). */
  settings = $derived(this.page === 'settings' || this.page === 'stats')
  files = $derived(this.page === 'files')
  /** The download list is on screen. */
  list = $derived(!this.settings && !this.files)
  folder = $derived(this.page === 'folder' ? Number(router.segments[1]) || null : null)
  filter: Filter = $derived(FILTERS.includes(this.page as Filter) ? (this.page as Filter) : 'all')
  search = $state('')

  #needle = $derived(this.search.trim().toLowerCase())
  #listed = $derived(
    queue.packages.filter(
      (p) => (this.folder === null || p.category_id === this.folder) && (!this.#needle || matches(p, this.#needle)),
    ),
  )

  moving = $derived(this.#only('active') ? this.#listed.filter(isMovingPackage) : [])
  failed = $derived(
    this.#only('failed')
      ? this.#listed.filter((p) => hasFailure(p) && (!isMovingPackage(p) || this.filter === 'failed'))
      : [],
  )
  waiting = $derived(this.#only('waiting') ? this.#listed.filter((p) => !isMovingPackage(p) && !hasFailure(p)) : [])
  showDone = $derived(this.#only('done'))

  counts = $derived({
    active: queue.packages.filter(isMovingPackage).length,
    waiting: queue.packages.filter((p) => !isMovingPackage(p) && !hasFailure(p)).length,
    failed: queue.packages.filter(hasFailure).length,
    done: history.count,
    all: queue.packages.length + history.count,
  } satisfies Record<Filter, number>)

  constructor() {
    $effect.root(() => {
      $effect(() => {
        const section = this.page === 'settings' ? MOVED_SETTINGS[router.segments[1]] : undefined
        const target = section ? `/settings/${section}` : MOVED[this.page]
        const known = this.page === '' || !this.list || this.page === 'folder' || FILTERS.includes(this.page as Filter)
        if (target || !known) router.replace(target ?? '/')
      })
      $effect(() => history.show(this.search, this.folder))
    })
  }

  #only(filter: Filter): boolean {
    return this.filter === 'all' || this.filter === filter
  }
}

export const view = new View()
