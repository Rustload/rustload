import type { Package } from '$lib/api'
import { SvelteSet } from 'svelte/reactivity'
import { history } from './history.svelte'
import { queue } from './queue.svelte'

/** Packages picked in the list; the panel on the right shows them and acts on them. */
class Selection {
  ids = new SvelteSet<number>()
  /** Packages on screen, in order: what Shift and the arrow keys move through. */
  order: number[] = []
  #anchor: number | null = null
  /** As last seen: a finished package is in neither list until the history is fetched. */
  #seen = new Map<number, Package>()

  packages: Package[] = $derived([...this.ids].map((id) => this.#find(id)).filter((p): p is Package => !!p))

  has(id: number): boolean {
    return this.ids.has(id)
  }

  only(id: number): void {
    this.ids.clear()
    this.ids.add(id)
    this.#anchor = id
  }

  /** A click on a row: alone it selects it (or lets it go), Ctrl adds it, Shift extends to it. */
  pick(id: number, event: MouseEvent): void {
    if (event.shiftKey && this.#anchor !== null) {
      const from = this.order.indexOf(this.#anchor)
      const to = this.order.indexOf(id)
      if (from !== -1 && to !== -1) {
        this.ids.clear()
        for (const other of this.order.slice(Math.min(from, to), Math.max(from, to) + 1)) this.ids.add(other)
        return
      }
    }
    if (event.ctrlKey || event.metaKey) {
      if (this.ids.has(id)) this.ids.delete(id)
      else this.ids.add(id)
      this.#anchor = id
    } else if (this.ids.size === 1 && this.ids.has(id)) {
      this.clear()
    } else {
      this.only(id)
    }
  }

  /** Arrow keys: the next or previous package. Returns it so the row can be scrolled to. */
  step(delta: 1 | -1): number | null {
    if (!this.order.length) return null
    const at = this.#anchor === null ? -1 : this.order.indexOf(this.#anchor)
    const next = at === -1 ? (delta === 1 ? 0 : this.order.length - 1) : at + delta
    const id = this.order[Math.min(this.order.length - 1, Math.max(0, next))]
    this.only(id)
    return id
  }

  all(): void {
    for (const id of this.order) this.ids.add(id)
  }

  clear(): void {
    this.ids.clear()
    this.#anchor = null
  }

  /** Forgets packages that left the queue and the history. */
  prune(): void {
    this.#seen.clear()
    for (const id of this.ids) if (!this.#find(id)) this.ids.delete(id)
  }

  #find(id: number): Package | undefined {
    const found = queue.package(id) ?? history.package(id)
    if (found) this.#seen.set(id, found)
    return found ?? this.#seen.get(id)
  }
}

export const selection = new Selection()
