<script lang="ts">
  import Play from '@lucide/svelte/icons/play'
  import ShieldCheck from '@lucide/svelte/icons/shield-check'
  import { api, type Package } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { categories } from '$lib/stores/catalog.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { selection } from '$lib/stores/selection.svelte'
  import { clock } from '$lib/stores/ui.svelte'
  import { formatBytes, formatDateTime, formatDuration, formatPercent, formatRelative } from '$lib/utils/format'
  import { isPausedPackage, packageProgress } from '$lib/utils/packages'
  import IconButton from '../ui/IconButton.svelte'
  import RowButton from './RowButton.svelte'

  /** A package standing still: waiting, finished or in need of the user. */
  type Props = {
    pkg: Package
    kind: 'waiting' | 'done' | 'failed'
    /** Set when the row can be dragged to another place in the queue. */
    draggable?: boolean
  }
  let { pkg, kind, draggable = false }: Props = $props()

  const selected = $derived(selection.has(pkg.id))
  const progress = $derived(packageProgress(pkg))
  const paused = $derived(kind === 'waiting' && isPausedPackage(pkg))
  const folder = $derived(categories.byId(pkg.category_id)?.name ?? '')
  const failed = $derived(kind === 'failed' || (kind === 'done' && (pkg.status === 'failed' || !!pkg.error)))
  const verified = $derived(pkg.files.length > 0 && pkg.files.every((f) => f.checksum?.status === 'ok'))
  const reason = $derived.by(() => {
    const count = pkg.files.filter((f) => f.status === 'failed').length
    if (pkg.status !== 'failed' && count) return t('list.someFailed', { count })
    return say(pkg.error ?? pkg.files.find((f) => f.error)?.error ?? '') || t('list.failed')
  })
  const retryAt = $derived(Math.min(...pkg.files.map((f) => f.retry_at ?? Infinity)))

  const detail = $derived.by(() => {
    if (failed) return reason
    if (kind === 'done') return formatRelative(pkg.finished_at, clock.now)
    if (Number.isFinite(retryAt) && retryAt > clock.now / 1000)
      return t('list.retryIn', { duration: formatDuration(retryAt - clock.now / 1000) })
    if (paused) return t('list.paused')
    return t('list.files', { count: pkg.files.length })
  })
</script>

<li
  class="group relative [contain-intrinsic-size:auto_2.75rem] [content-visibility:auto] {selected
    ? 'bg-sunken'
    : 'hover:bg-panel'}"
  data-package={pkg.id}
  {draggable}
>
  <RowButton id={pkg.id} name={pkg.name} />
  <div
    class="pointer-events-none grid min-h-11 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 px-4 py-1.5 sm:px-7
      @7xl:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_5rem]
      {failed ? '@3xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_7rem]' : '@3xl:grid-cols-[minmax(0,1fr)_9rem_9rem_5rem]'}"
  >
    <p class="truncate font-medium {failed ? 'text-bad' : ''}">{pkg.name}</p>
    {#if !failed}<p class="hidden truncate text-fg-muted @3xl:block">{folder}</p>{/if}
    <p
      class="order-last col-span-2 truncate text-small @3xl:order-none @3xl:col-span-1 @3xl:text-sm
        {failed ? 'text-bad first-letter:uppercase @7xl:col-span-2' : 'text-fg-muted'}"
      title={kind === 'done' && !failed ? formatDateTime(pkg.finished_at) : failed ? detail : undefined}
    >
      {detail}
      {#if kind === 'waiting' && progress.ratio}<span class="ml-2">{formatPercent(progress.ratio)}</span>{/if}
      {#if kind === 'done' && verified && !failed}
        <ShieldCheck size={14} class="ml-1.5 inline text-ok" aria-label={t('list.verified')} />
      {/if}
    </p>
    <div class="pointer-events-auto relative justify-self-end text-fg-muted">
      {#if kind === 'failed'}
        <button
          type="button"
          class="font-semibold text-fg underline-offset-4 hover:underline"
          onclick={() => queue.run(() => api.packages.retry(pkg.id))}
        >
          {t('common.retry')}
        </button>
      {:else if paused}
        <IconButton
          icon={Play}
          label={t('list.resume', { name: pkg.name })}
          size="sm"
          onclick={() => queue.run(() => api.packages.resume(pkg.id))}
        />
      {:else}
        <span class="pointer-events-none">{formatBytes(progress.total || null)}</span>
      {/if}
    </div>
  </div>
</li>
