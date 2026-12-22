<script lang="ts">
  import ArrowUpToLine from '@lucide/svelte/icons/arrow-up-to-line'
  import Copy from '@lucide/svelte/icons/copy'
  import FileArchive from '@lucide/svelte/icons/file-archive'
  import Folder from '@lucide/svelte/icons/folder'
  import FolderOpen from '@lucide/svelte/icons/folder-open'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import X from '@lucide/svelte/icons/x'
  import { onDestroy } from 'svelte'
  import { copy, redownload, removePackages } from '$lib/actions'
  import { api, type MediaOptions, type Package, type PackagePatch } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { router } from '$lib/router.svelte'
  import { accounts, categories } from '$lib/stores/catalog.svelte'
  import { history } from '$lib/stores/history.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { selection } from '$lib/stores/selection.svelte'
  import { clock } from '$lib/stores/ui.svelte'
  import { filesPath } from '$lib/utils/files'
  import { finishAt, formatBytes, formatDateTime, formatDuration, formatSpeed } from '$lib/utils/format'
  import { hasFailure, isMovingPackage, isPausedPackage, packageDuration, packageProgress } from '$lib/utils/packages'
  import { isFinishedDownload } from '$lib/utils/status'
  import MediaOptionsFields from '../media/MediaOptionsFields.svelte'
  import Button from '../ui/Button.svelte'
  import Checkbox from '../ui/Checkbox.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Menu, { type MenuItem } from '../ui/Menu.svelte'
  import Select from '../ui/Select.svelte'
  import { buttonClass } from '../ui/styles'
  import TextInput from '../ui/TextInput.svelte'
  import FileRow from './FileRow.svelte'

  /** Changes apply as they are made: there is nothing to open and nothing to save. */
  let { pkg }: { pkg: Package } = $props()

  const finished = $derived(pkg.finished_at !== null)
  const moving = $derived(!finished && isMovingPackage(pkg))
  const paused = $derived(isPausedPackage(pkg))
  const failed = $derived(!finished && hasFailure(pkg))
  const progress = $derived(packageProgress(pkg))
  const allDone = $derived(pkg.files.length > 0 && pkg.files.every((f) => isFinishedDownload(f.status)))
  const first = $derived(queue.packages[0]?.id === pkg.id)
  /** A file already went to the folder: it can't change any more. */
  const locked = $derived(pkg.dest_dir !== null)
  const destination = $derived(pkg.dest_dir ?? categories.byId(pkg.category_id)?.resolved_path ?? null)
  const via = $derived.by(() => {
    const ids = new Set(pkg.files.map((f) => f.via).filter((v): v is string => !!v && v !== 'direct'))
    const hosts = new Set(pkg.files.map((f) => f.host).filter((h): h is string => !!h))
    return [...[...ids].map((id) => accounts.providerName(id)), ...hosts].slice(0, 3).join(', ')
  })
  const connections = $derived(pkg.files.reduce((sum, f) => sum + f.connections, 0))
  const end = $derived(finishAt(progress.eta, clock.now))
  const duration = $derived(packageDuration(pkg))

  const run = (action: () => Promise<unknown>) => (finished ? history : queue).run(action)
  const save = (changes: PackagePatch) => run(() => api.packages.update(pkg.id, changes))

  /** Folders a finished download can go to. */
  const folders: MenuItem[] = $derived(
    categories.list
      .filter((c) => c.id !== pkg.category_id && !c.missing)
      .map((c) => ({
        label: c.name,
        icon: Folder,
        onselect: () => run(() => api.packages.changeFolder(pkg.id, c.id)),
      })),
  )

  async function rename(event: Event) {
    const input = event.currentTarget as HTMLTextAreaElement
    const name = input.value.replace(/\s+/g, ' ').trim()
    // A name already taken is refused.
    if (!name || name === pkg.name || !(await save({ name }))) input.value = pkg.name
  }

  // The media options are a small form of their own: saved once they stop changing, or when the
  // panel closes. Compared with what was sent: the server may write them another way.
  // svelte-ignore state_referenced_locally
  let media = $state<MediaOptions | null>(pkg.media ? structuredClone($state.snapshot(pkg.media)) : null)
  // svelte-ignore state_referenced_locally
  let sent = JSON.stringify(media)

  function saveMedia() {
    if (!media || JSON.stringify(media) === sent) return
    sent = JSON.stringify(media)
    save({ media: $state.snapshot(media) })
  }
  $effect(() => {
    void JSON.stringify(media)
    const timer = setTimeout(saveMedia, 500)
    return () => clearTimeout(timer)
  })
  onDestroy(saveMedia)
</script>

{#snippet fact(label: string, value: string)}
  <dt class="text-fg-muted">{label}</dt>
  <dd class="min-w-0 break-words">{value}</dd>
{/snippet}

<div class="px-5 pt-5 sm:px-6">
  <div class="flex items-start gap-2">
    <textarea
      value={pkg.name}
      rows={1}
      spellcheck={false}
      aria-label={t('adding.name')}
      title={t('inspector.rename')}
      onchange={rename}
      onkeydown={(e) => {
        if (e.key === 'Enter') {
          e.preventDefault()
          e.currentTarget.blur()
        }
      }}
      class="-mx-2 -my-1 [field-sizing:content] min-w-0 flex-1 resize-none rounded-control bg-transparent px-2 py-1 text-[1.4375rem]
        leading-tight font-semibold tracking-[-0.018em] outline-none hover:bg-sunken focus:bg-sunken"></textarea>
    <IconButton icon={X} label={t('inspector.close')} class="-mt-1 -mr-2" onclick={() => selection.clear()} />
  </div>

  {#if pkg.error}<p class="mt-2 break-words text-bad first-letter:uppercase">{say(pkg.error)}</p>{/if}

  <div class="mt-4 flex flex-wrap gap-1.5">
    {#if finished}
      <Button icon={RotateCcw} onclick={() => redownload(pkg)}>{t('inspector.again')}</Button>
      {#if folders.length}
        <Menu
          items={folders}
          text={t('files.move')}
          label={t('inspector.move')}
          align="start"
          class={buttonClass('secondary', 'md')}
        />
      {/if}
      {#if pkg.extract && pkg.status === 'failed'}
        <Button icon={FileArchive} onclick={() => history.run(() => api.packages.extract(pkg.id))}>
          {t('inspector.extract')}
        </Button>
      {/if}
    {:else}
      {#if failed}
        <Button icon={RotateCcw} onclick={() => queue.run(() => api.packages.retry(pkg.id))}>
          {t('common.retry')}
        </Button>
      {/if}
      {#if paused}
        <Button icon={Play} onclick={() => queue.run(() => api.packages.resume(pkg.id))}>{t('common.resume')}</Button>
      {:else if !failed || moving}
        <Button icon={Pause} onclick={() => queue.run(() => api.packages.pause(pkg.id))}>{t('common.pause')}</Button>
      {/if}
      {#if !first && !moving}
        <Button icon={ArrowUpToLine} onclick={() => queue.run(() => api.packages.moveToTop(pkg.id))}>
          {t('inspector.first')}
        </Button>
      {/if}
      {#if pkg.extract && allDone && !moving}
        <Button icon={FileArchive} onclick={() => queue.run(() => api.packages.extract(pkg.id))}>
          {t('inspector.extract')}
        </Button>
      {/if}
    {/if}
    <IconButton icon={Trash2} label={t('common.delete')} variant="secondary" onclick={() => removePackages([pkg])} />
  </div>

  <dl class="mt-6 grid grid-cols-[5.5rem_minmax(0,1fr)] items-baseline gap-y-2">
    <dt class="text-fg-muted">{t('inspector.folder')}</dt>
    <dd class="min-w-0">
      {#if locked || finished}
        <span class="flex items-start gap-1">
          <!-- Cut between folders and words rather than anywhere. -->
          <span class="min-w-0 flex-1 break-words">
            {#each (destination ?? '—').split(/(?<=[/\\._-])/) as part, i (i)}{part}<wbr />{/each}
          </span>
          {#if finished && pkg.dest_dir}
            <IconButton
              icon={FolderOpen}
              label={t('inspector.open')}
              size="sm"
              class="-my-1 shrink-0"
              onclick={() => router.go(filesPath(pkg.dest_dir))}
            />
          {/if}
          {#if destination}
            <IconButton
              icon={Copy}
              label={t('common.copy')}
              size="sm"
              class="-my-1 shrink-0"
              onclick={() => copy(destination)}
            />
          {/if}
        </span>
      {:else}
        <Select
          value={pkg.category_id}
          options={categories.options}
          ariaLabel={t('inspector.folder')}
          onchange={(category_id) => save({ category_id })}
        />
      {/if}
    </dd>
    {#if finished}
      {@render fact(t('inspector.size'), formatBytes(progress.total))}
      {@render fact(t('inspector.finished'), formatDateTime(pkg.finished_at))}
      {#if duration}
        {@render fact(
          t('inspector.duration'),
          `${formatDuration(duration)}, ${formatSpeed(progress.total / duration)}`,
        )}
      {/if}
    {:else}
      {@render fact(
        t(progress.downloaded > 0 ? 'inspector.received' : 'inspector.size'),
        progress.downloaded > 0 && progress.total > 0
          ? t('inspector.of', { done: formatBytes(progress.downloaded), total: formatBytes(progress.total) })
          : formatBytes(progress.total || pkg.debrid?.size || null),
      )}
      {#if progress.speed > 0}
        {@render fact(
          t('inspector.speed'),
          connections > 1
            ? t('inspector.connections', { speed: formatSpeed(progress.speed), count: connections })
            : formatSpeed(progress.speed),
        )}
      {:else if pkg.debrid?.speed}
        {@render fact(t('inspector.speed'), t('inspector.remoteSpeed', { speed: formatSpeed(pkg.debrid.speed) }))}
      {/if}
      {#if end}
        {@render fact(t('inspector.end'), end.day ? `${end.day}, ${end.time}` : end.time)}
      {/if}
    {/if}
    {#if via}{@render fact(t('inspector.via'), via)}{/if}
  </dl>

  {#if !finished}
    <details class="group mt-5">
      <summary class="cursor-pointer text-fg-muted hover:text-fg">{t('adding.more')}</summary>
      <div class="space-y-3 pt-3">
        {#if !locked}
          <Checkbox
            checked={pkg.create_subfolder}
            label={t('adding.subfolder')}
            onchange={(create_subfolder) => save({ create_subfolder })}
          />
        {/if}
        <Checkbox checked={pkg.extract} label={t('adding.extract')} onchange={(extract) => save({ extract })} />
        {#if pkg.extract}
          <Checkbox
            checked={pkg.delete_archives}
            label={t('adding.deleteArchives')}
            onchange={(delete_archives) => save({ delete_archives })}
          />
          <label class="block">
            <span class="mb-1.5 block">{t('adding.password')}</span>
            <TextInput
              value={pkg.archive_password ?? ''}
              autocomplete="off"
              spellcheck={false}
              onchange={(e) => save({ archive_password: e.currentTarget.value.trim() || null })}
            />
          </label>
        {/if}
        {#if media}<div class="pt-2"><MediaOptionsFields bind:options={media} /></div>{/if}
      </div>
    </details>
  {/if}
</div>

{#if pkg.files.length}
  <ul class="mt-6 pb-8" aria-label={t('inspector.files')}>
    {#each pkg.files as file (file.id)}
      <FileRow {file} {finished} alone={pkg.files.length === 1} />
    {/each}
  </ul>
{/if}
