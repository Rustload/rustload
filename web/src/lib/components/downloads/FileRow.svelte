<script lang="ts">
  import Pencil from '@lucide/svelte/icons/pencil'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import ShieldCheck from '@lucide/svelte/icons/shield-check'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import { removeFile } from '$lib/actions'
  import { api, type Download } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { history } from '$lib/stores/history.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { clock } from '$lib/stores/ui.svelte'
  import { displayName, formatBytes, formatDuration, formatPercent, formatSpeed } from '$lib/utils/format'
  import RenameField from '../ui/RenameField.svelte'
  import Menu, { type MenuItem } from '../ui/Menu.svelte'
  import Fill from './Fill.svelte'

  /** `alone`: the only file of its package, already described above it. */
  let { file, finished, alone }: { file: Download; finished: boolean; alone: boolean } = $props()

  const name = $derived(displayName(file))
  const complete = $derived(file.status === 'completed')
  const ratio = $derived(complete || !file.size ? 0 : file.downloaded / file.size)
  const wait = $derived(file.retry_at !== null ? file.retry_at - clock.now / 1000 : 0)

  const detail = $derived.by(() => {
    if (file.error) return say(file.error)
    if (file.checksum?.status === 'mismatch') return t('inspector.corrupt')
    if (file.status === 'queued' && wait > 0) return t('list.retryIn', { duration: formatDuration(wait) })
    if (file.status === 'downloading')
      return [formatSpeed(file.speed), file.eta !== null ? formatDuration(file.eta) : null].filter(Boolean).join(', ')
    return complete ? null : t(`status.${file.status}`)
  })
  const bad = $derived(file.status === 'failed' || file.checksum?.status === 'mismatch')

  let renaming = $state(false)

  async function rename(next: string) {
    renaming = false
    await (finished ? history : queue).run(() => api.downloads.rename(file.id, next))
  }

  const items: MenuItem[] = $derived([
    { label: t('files.rename'), icon: Pencil, onselect: () => (renaming = true) },
    ...(file.status === 'paused'
      ? [{ label: t('common.resume'), icon: Play, onselect: () => queue.run(() => api.downloads.resume(file.id)) }]
      : []),
    ...(['queued', 'resolving', 'downloading'].includes(file.status)
      ? [{ label: t('common.pause'), icon: Pause, onselect: () => queue.run(() => api.downloads.pause(file.id)) }]
      : []),
    ...(file.status === 'failed' || file.status === 'skipped'
      ? [{ label: t('common.retry'), icon: RotateCcw, onselect: () => queue.run(() => api.downloads.retry(file.id)) }]
      : []),
    ...(finished ? [] : [{ label: t('common.delete'), icon: Trash2, danger: true, onselect: () => removeFile(file) }]),
  ])
</script>

{#snippet content(copy: boolean)}
  <div class="flex min-h-12 items-center gap-3 py-1.5 pr-12 pl-5 sm:pl-6">
    <div class="min-w-0 flex-1">
      <p class="truncate font-medium" title={copy ? undefined : name}>{name}</p>
      {#if detail}
        <p class="text-small {bad ? 'break-words text-bad' : 'truncate'} {!bad && ratio === 0 ? 'text-fg-muted' : ''}">
          {detail}
        </p>
      {/if}
    </div>
    <span class="shrink-0 {ratio === 0 ? 'text-fg-muted' : 'font-medium'}">
      {#if file.checksum?.status === 'ok'}
        <ShieldCheck size={14} class="mr-1 inline text-ok" aria-label={t('list.verified')} />
      {/if}
      {ratio > 0 && !alone ? formatPercent(ratio) : formatBytes(file.size)}
    </span>
  </div>
{/snippet}

<li class="relative mb-0.5 [contain-intrinsic-size:auto_3rem] [content-visibility:auto]">
  {#if renaming}
    <div class="flex min-h-12 items-center bg-sunken py-1.5 pr-3 pl-3 sm:pl-4">
      <RenameField {name} onsave={rename} oncancel={() => (renaming = false)} />
    </div>
  {:else}
    <Fill kind="arriving" {ratio} label={name} {content} />
    <div class="absolute inset-y-0 right-3 grid place-items-center {ratio > 0.93 ? 'text-on-flow' : ''}">
      <Menu {items} />
    </div>
  {/if}
</li>
