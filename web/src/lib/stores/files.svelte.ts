import { api, type FileEntry, type FileMove, type FileRoot } from '$lib/api'
import { isInside } from '$lib/utils/files'
import { errorMessage } from './toasts.svelte'

/** The folder shown by the files page, and the copies to another disk, wherever they were started. */
class Files {
  roots = $state<FileRoot[]>([])
  path = $state<string | null>(null)
  entries = $state.raw<FileEntry[]>([])
  moves = $state.raw<FileMove[]>([])
  loading = $state(false)
  error = $state<string | null>(null)

  /** The innermost of the user's folders around the one shown. */
  root = $derived(
    this.path === null
      ? undefined
      : this.roots
          .filter((r) => isInside(this.path!, r.path))
          .sort((a, b) => b.path.length - a.path.length)
          .at(0),
  )

  #open = false
  #request = 0
  #timer: ReturnType<typeof setTimeout> | undefined

  async show(path: string | null): Promise<void> {
    this.#open = true
    const request = ++this.#request
    this.loading = true
    try {
      const answer = await api.files.browse(path)
      if (request !== this.#request) return
      Object.assign(this, { ...answer, error: null })
    } catch (err) {
      if (request !== this.#request) return
      Object.assign(this, { path, entries: [], error: errorMessage(err) })
    } finally {
      if (request === this.#request) this.loading = false
    }
  }

  close(): void {
    this.#open = false
    this.#request++
  }

  /** Something changed on the disk. */
  invalidate(): void {
    if (!this.#open) return
    clearTimeout(this.#timer)
    this.#timer = setTimeout(() => this.#open && this.show(this.path), 150)
  }

  /** A `files` event: every second during a copy, and after each change. */
  push(moves: FileMove[]): void {
    const ids = (list: FileMove[]) => list.map((m) => m.id).join()
    const progress = moves.length > 0 && ids(moves) === ids(this.moves)
    this.moves = moves
    if (!progress) this.invalidate()
  }
}

export const files = new Files()
