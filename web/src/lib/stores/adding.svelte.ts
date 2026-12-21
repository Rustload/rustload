import { api, type AddOptions, type AddRequest, type MediaOptions } from '$lib/api'
import { t } from '$lib/i18n/index.svelte'
import { groupLinks, type GrabbedLink, type LinkGroup } from '$lib/utils/grouping'
import { isPrivateAddress, isTorrentFile, parseLinks } from '$lib/utils/links'
import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import { grabber } from './grabber.svelte'
import { queue } from './queue.svelte'
import { settings } from './settings.svelte'
import { errorMessage } from './toasts.svelte'

/** Packages per `POST /api/packages/batch` request (server maximum). */
const BATCH_LIMIT = 100

export type PackageOptions = {
  category_id: number | null
  create_subfolder: boolean
  extract: boolean
  delete_archives: boolean
  archive_password: string
}

/** Why a link is left out unless the user insists. */
export type SkipReason = 'offline' | 'unsupported' | 'duplicate' | 'nothing'

function defaultOptions(): PackageOptions {
  const s = settings.current
  return {
    category_id: null,
    create_subfolder: s?.storage.create_subfolder ?? true,
    extract: s?.postprocess.extract ?? true,
    delete_archives: s?.postprocess.delete_archives ?? true,
    archive_password: '',
  }
}

function defaultMedia(): MediaOptions {
  return structuredClone(
    $state.snapshot(settings.current?.media?.defaults) ?? {
      quality: 'best',
      audio_format: 'best',
      container: 'auto',
      subtitles: false,
      subtitle_langs: 'en',
      embed_metadata: true,
      embed_thumbnail: true,
      sponsorblock: 'off',
    },
  )
}

/**
 * Links on their way to the queue. Everything that can be decided is decided here: links are
 * checked as they arrive, web pages are read for the links they hold, and what is dead or already
 * downloaded is left out.
 */
class Adding {
  urls = $state<string[]>([])
  files = $state<File[]>([])
  options = $state<PackageOptions>(defaultOptions())
  media = $state<MediaOptions>(defaultMedia())
  paused = $state(false)
  /** Everything in one package instead of one per archive, folder or series. */
  single = $state(false)
  names = new SvelteMap<string, string>()
  submitting = $state(false)
  error = $state<string | null>(null)

  /** Links the user wants although they are dead, already there or empty. */
  #kept = new SvelteSet<string>()
  /** Links handed over by another page to an address of the local network: never contacted here. */
  #held = new SvelteSet<string>()

  open = $derived(this.urls.length + this.files.length > 0)
  links: GrabbedLink[] = $derived(
    this.urls.map((url) => {
      const check = grabber.results.get(url)
      const kind = url.toLowerCase().startsWith('magnet:') ? 'magnet' : 'http'
      return { url, kind, info: check?.state === 'done' ? check.info : null }
    }),
  )
  groups: LinkGroup[] = $derived(groupLinks(this.links, this.single ? 'single' : 'smart'))
  /** Packages that will be created: the groups without the links left out. */
  planned: LinkGroup[] = $derived(
    this.groups
      .map((group) => ({ ...group, links: group.links.filter((link) => !this.skipped(link)) }))
      .filter((group) => group.links.length > 0),
  )
  count = $derived(this.planned.length + this.files.length)
  checking = $derived(this.urls.some((url) => this.isChecking(url)))
  hasMedia = $derived(this.links.some((l) => l.info?.handler.type === 'media'))
  needsMagnets = $derived(this.files.length > 0 || this.links.some((l) => l.kind === 'magnet'))

  constructor() {
    grabber.onpage = (url) => this.#read(url)
  }

  /** Adds the links of `text`; false when it holds none. `trusted`: the user pasted them here. */
  add(text: string, files: File[] = [], trusted = true): boolean {
    const { links, magnets } = parseLinks(text)
    const urls = [...links, ...magnets].filter((url) => !this.urls.includes(url))
    const torrents = files.filter((f) => isTorrentFile(f) && !this.files.some((other) => other.name === f.name))
    if (links.length + magnets.length + files.length === 0) return false
    if (!this.open) this.#start()
    this.urls.push(...urls)
    this.files.push(...torrents)
    // A crafted link must not make the server knock on the local network: such links wait until
    // the user downloads them.
    const held = trusted ? [] : urls.filter(isPrivateAddress)
    for (const url of held) this.#held.add(url)
    grabber.check(urls.filter((url) => !held.includes(url)))
    return true
  }

  remove(urls: Iterable<string>): void {
    const gone = new Set(urls)
    this.urls = this.urls.filter((url) => !gone.has(url))
    grabber.forget(gone)
  }

  removeFile(file: File): void {
    this.files = this.files.filter((f) => f.name !== file.name)
  }

  clear(): void {
    this.urls = []
    this.files = []
    this.error = null
    grabber.reset()
  }

  isChecking(url: string): boolean {
    return grabber.results.get(url)?.state === 'checking' || grabber.scanning.has(url)
  }

  isHeld(url: string): boolean {
    return this.#held.has(url)
  }

  /** Why a link does not deserve to be downloaded, whether or not the user kept it anyway. */
  reason(link: GrabbedLink): SkipReason | null {
    const info = link.info
    if (!info || this.isChecking(link.url)) return null
    if (info.handler.type === 'page') return info.found?.length === 0 ? 'nothing' : null
    if (info.status === 'offline') return 'offline'
    if (info.status === 'unsupported') return 'unsupported'
    return info.duplicate ? 'duplicate' : null
  }

  skipped(link: GrabbedLink): boolean {
    return this.reason(link) !== null && !this.#kept.has(link.url)
  }

  keep(url: string): void {
    this.#kept.add(url)
  }

  nameOf(group: LinkGroup): string {
    return this.names.get(group.key) ?? group.name
  }

  async submit(): Promise<void> {
    if (this.count === 0 || this.submitting) return
    this.submitting = true
    this.error = null
    const common: AddOptions = {
      category_id: this.options.category_id,
      create_subfolder: this.options.create_subfolder,
      extract: this.options.extract,
      delete_archives: this.options.delete_archives,
      archive_password: this.options.archive_password.trim() || undefined,
      paused: this.paused,
      media: this.hasMedia ? $state.snapshot(this.media) : undefined,
    }
    // Sent in chunks the server accepts; whatever was added leaves the list at once, so trying
    // again after an error never adds it twice.
    const planned = [...this.planned]
    const urls = [...this.urls]
    const files = $state.snapshot(this.files) as File[]
    let added = 0
    try {
      for (let i = 0; i < planned.length; i += BATCH_LIMIT) {
        const chunk = planned.slice(i, i + BATCH_LIMIT)
        const requests: AddRequest[] = chunk.map((group) => ({
          ...common,
          name: this.#requestName(group),
          links: group.links.map((l) => l.url).join('\n'),
        }))
        added += (await api.packages.addBatch(requests)).packages.length
        this.remove(chunk.flatMap((group) => group.links.map((l) => l.url)))
      }
      if (files.length) {
        added += (await api.packages.addTorrents(files, common)).packages.length
        this.files = this.files.filter((file) => !files.some((sent) => sent.name === file.name))
      }
      // What was left out goes too; links pasted meanwhile stay.
      this.remove(urls)
    } catch (err) {
      this.error = added ? `${t('add.added', { count: added })}. ${errorMessage(err)}` : errorMessage(err)
    } finally {
      this.submitting = false
      if (added) queue.invalidate()
    }
  }

  #start(): void {
    this.options = defaultOptions()
    this.media = defaultMedia()
    this.paused = settings.current ? !settings.current.downloads.auto_start : false
    this.single = false
    this.error = null
    this.names.clear()
    this.#kept.clear()
    this.#held.clear()
  }

  /** The name sent to the server: an edited one, or ours once every file name is known. */
  #requestName(group: LinkGroup): string | undefined {
    const edited = this.names.get(group.key)?.trim()
    if (edited) return edited
    const settled = group.links.every((l) => l.info !== null)
    return settled && group.kind !== 'magnet' && group.name ? group.name : undefined
  }

  /** Reads a web page and puts the links it holds in its place. */
  async #read(url: string): Promise<void> {
    try {
      const result = await grabber.scan(url)
      if (result.stale || !result.found?.length || !this.urls.includes(url)) return
      const found = result.found.filter((link) => !this.urls.includes(link))
      const at = this.urls.indexOf(url)
      this.urls.splice(at, 1, ...found)
      grabber.forget([url])
      grabber.check(found)
    } catch {
      // The page stays in the list, without links: the user can still download it as it is.
    }
  }
}

export const adding = new Adding()
