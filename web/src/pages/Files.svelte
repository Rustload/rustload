<script lang="ts">
  import File from '@lucide/svelte/icons/file'
  import FileArchive from '@lucide/svelte/icons/file-archive'
  import FileText from '@lucide/svelte/icons/file-text'
  import Film from '@lucide/svelte/icons/film'
  import Folder from '@lucide/svelte/icons/folder'
  import FolderInput from '@lucide/svelte/icons/folder-input'
  import FolderPlus from '@lucide/svelte/icons/folder-plus'
  import Image from '@lucide/svelte/icons/image'
  import Music from '@lucide/svelte/icons/music'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import X from '@lucide/svelte/icons/x'
  import { SvelteSet } from 'svelte/reactivity'
  import { api, type FileEntry } from '$lib/api'
  import Fill from '$lib/components/downloads/Fill.svelte'
  import Breadcrumbs from '$lib/components/files/Breadcrumbs.svelte'
  import MoveDialog from '$lib/components/files/MoveDialog.svelte'
  import Alert from '$lib/components/ui/Alert.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import IconButton from '$lib/components/ui/IconButton.svelte'
  import Loading from '$lib/components/ui/Loading.svelte'
  import Menu from '$lib/components/ui/Menu.svelte'
  import PageHeader from '$lib/components/ui/PageHeader.svelte'
  import RenameField from '$lib/components/ui/RenameField.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { files } from '$lib/stores/files.svelte'
  import { runWithToast } from '$lib/stores/toasts.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { filesPath, splitPath } from '$lib/utils/files'
  import { formatBytes, formatDateTime, formatPercent } from '$lib/utils/format'

  /** What is in the user's folders. The address holds the folder shown. */
  let { path }: { path: string | null } = $props()

  const selected = new SvelteSet<string>()
  let renaming = $state<string | null>(null)
  let creating = $state(false)
  let moving = $state<string[]>([])
  let moveOpen = $state(false)

  $effect(() => {
    selected.clear()
    renaming = null
    creating = false
    files.show(path)
  })
  $effect(() => () => files.close())
  // One folder only: nothing to choose from.
  $effect(() => {
    if (path === null && files.path === null && files.roots.length === 1) router.replace(filesPath(files.roots[0].path))
  })

  const shown = $derived(files.path === path)
  const all = $derived(files.entries.length > 0 && files.entries.every((e) => selected.has(e.path)))
  const chosen = $derived(files.entries.filter((e) => selected.has(e.path)))

  const ICONS: [RegExp, typeof File][] = [
    [/\.(mkv|mp4|avi|mov|m4v|webm|ts|m2ts|wmv|mpg)$/i, Film],
    [/\.(mp3|flac|m4a|aac|ogg|opus|wav|wma|m4b)$/i, Music],
    [/\.(jpe?g|png|webp|gif|avif|heic)$/i, Image],
    [/\.(zip|rar|7z|tar|gz|bz2|xz|zst|r\d\d|\d{3})$/i, FileArchive],
    [/\.(txt|nfo|pdf|epub|md|srt|vtt|ass|sfv|md5)$/i, FileText],
  ]
  const iconOf = (entry: FileEntry) =>
    entry.kind === 'folder' ? Folder : (ICONS.find(([pattern]) => pattern.test(entry.name))?.[1] ?? File)

  const go = (to: string | null) => router.go(filesPath(to))

  async function rename(entry: FileEntry, name: string) {
    renaming = null
    if (await runWithToast(() => api.files.rename(entry.path, name))) files.invalidate()
  }

  async function create(name: string) {
    creating = false
    if (await runWithToast(() => api.files.createFolder(path!, name))) files.invalidate()
  }

  async function remove(entries: FileEntry[]) {
    const { confirmed } = await ui.confirm({
      title: t('files.deleteTitle', { count: entries.length, name: entries[0].name }),
      body: t(entries.some((e) => e.kind === 'folder') ? 'files.deleteFolderBody' : 'files.deleteBody'),
      confirmLabel: t('common.delete'),
      danger: true,
    })
    if (!confirmed) return
    if (await runWithToast(() => api.files.remove(entries.map((e) => e.path)))) selected.clear()
    files.invalidate()
  }

  function startMove(entries: FileEntry[]) {
    moving = entries.map((e) => e.path)
    moveOpen = true
  }

  async function move(to: string): Promise<boolean> {
    const ok = await runWithToast(async () => files.push((await api.files.move(moving, to)).moves))
    if (ok) selected.clear()
    files.invalidate()
    return ok
  }
</script>

<div class="mx-auto max-w-[72rem]">
  <PageHeader title={t('files.title')}>
    <div class="flex flex-wrap items-center gap-1.5">
      {#if chosen.length}
        <span class="mr-1.5 text-fg-muted">{t('files.selected', { count: chosen.length })}</span>
        <Button icon={FolderInput} onclick={() => startMove(chosen)}>{t('files.move')}</Button>
        <Button icon={Trash2} onclick={() => remove(chosen)}>{t('common.delete')}</Button>
      {:else if path !== null && !files.error}
        <Button icon={FolderPlus} onclick={() => (creating = true)}>{t('files.newFolder')}</Button>
      {/if}
    </div>
  </PageHeader>

  {#each files.moves as move (move.id)}
    {const ratio = $derived(move.total ? move.done / move.total : 0)}
    <div class="relative mb-2 overflow-hidden rounded-control">
      <Fill kind="working" {ratio} label={move.name}>
        {#snippet content()}
          <p class="flex min-h-12 items-center gap-3 py-2 pr-14 pl-4">
            <span class="min-w-0 flex-1 truncate">
              <span class="font-medium">{move.name}</span>
              <span class="opacity-75">→ {move.to}</span>
            </span>
            <span class="shrink-0">{formatPercent(ratio)}</span>
          </p>
        {/snippet}
      </Fill>
      <div class="absolute inset-y-0 right-2 grid place-items-center">
        <IconButton
          icon={X}
          label={t('files.stopMove')}
          size="sm"
          onclick={() => runWithToast(() => api.files.cancelMove(move.id))}
        />
      </div>
    </div>
  {/each}

  {#if path !== null}
    <div class="mb-3 flex items-center gap-3 border-b border-line pb-3 pl-2.5">
      <input
        type="checkbox"
        checked={all}
        indeterminate={!all && selected.size > 0}
        disabled={!files.entries.length}
        aria-label={t('files.selectAll')}
        class="size-4 shrink-0 accent-[var(--fg)]"
        onchange={(e) => {
          if (e.currentTarget.checked) for (const entry of files.entries) selected.add(entry.path)
          else selected.clear()
        }}
      />
      <Breadcrumbs roots={files.roots} {path} onselect={go} />
    </div>
  {/if}

  {#if files.error}
    <Alert>{files.error}</Alert>
  {:else if !shown}
    <Loading />
  {:else if path === null}
    <ul>
      {#each files.roots as root (root.path)}
        <li>
          <a
            href={router.href(filesPath(root.path))}
            aria-disabled={root.missing || undefined}
            class="flex items-center gap-3.5 rounded-control px-3 py-3 hover:bg-sunken {root.missing
              ? 'pointer-events-none opacity-60'
              : ''}"
          >
            <Folder size={20} class="shrink-0 text-fg-muted" aria-hidden="true" />
            <span class="min-w-0">
              <span class="block truncate font-medium">{root.name ?? splitPath(root.path)[1]}</span>
              <span class="block truncate text-small text-fg-muted">
                {root.missing ? t('files.missing') : root.path}
              </span>
            </span>
          </a>
        </li>
      {/each}
    </ul>
  {:else}
    <ul aria-label={t('files.title')}>
      {#if creating}
        <li class="flex min-h-11 items-center gap-3 rounded-control bg-sunken pr-3 pl-10">
          <Folder size={18} class="shrink-0 text-fg-muted" aria-hidden="true" />
          <RenameField
            name={t('files.newFolder')}
            folder
            label={t('files.newFolder')}
            onsave={create}
            oncancel={() => (creating = false)}
          />
        </li>
      {/if}
      {#each files.entries as entry (entry.path)}
        {const Icon = $derived(iconOf(entry))}
        {const checked = $derived(selected.has(entry.path))}
        <li
          class="flex min-h-11 items-center gap-3 rounded-control pr-1.5 pl-2.5 [contain-intrinsic-size:auto_2.75rem] [content-visibility:auto]
            {checked ? 'bg-sunken' : 'hover:bg-sunken'}"
        >
          <input
            type="checkbox"
            {checked}
            aria-label={t('files.select', { name: entry.name })}
            class="size-4 shrink-0 accent-[var(--fg)]"
            onchange={() => (checked ? selected.delete(entry.path) : selected.add(entry.path))}
          />
          <Icon size={18} class="shrink-0 text-fg-muted" aria-hidden="true" />
          {#if renaming === entry.path}
            <RenameField
              name={entry.name}
              folder={entry.kind === 'folder'}
              onsave={(name) => rename(entry, name)}
              oncancel={() => (renaming = null)}
            />
          {:else}
            <span class="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-4 py-2">
              {#if entry.kind === 'folder'}
                <a
                  href={router.href(filesPath(entry.path))}
                  class="min-w-0 flex-1 basis-60 font-medium break-words hover:underline"
                >
                  {entry.name}
                </a>
              {:else}
                <span class="min-w-0 flex-1 basis-60 break-words">{entry.name}</span>
              {/if}
              <span class="flex gap-4 text-small text-fg-muted">
                {#if entry.size !== null}<span class="sm:w-20 sm:text-right">{formatBytes(entry.size)}</span>{/if}
                {#if entry.modified !== null}
                  <span class="sm:w-40 sm:text-right">{formatDateTime(entry.modified)}</span>
                {/if}
              </span>
            </span>
            <Menu
              items={[
                { label: t('files.rename'), icon: Pencil, onselect: () => (renaming = entry.path) },
                { label: t('files.move'), icon: FolderInput, onselect: () => startMove([entry]) },
                'separator',
                { label: t('common.delete'), icon: Trash2, danger: true, onselect: () => remove([entry]) },
              ]}
            />
          {/if}
        </li>
      {:else}
        {#if !creating}<li class="px-2.5 py-6 text-fg-muted">{t('files.empty')}</li>{/if}
      {/each}
    </ul>
  {/if}
</div>

<MoveDialog paths={moving} bind:open={moveOpen} onmove={move} />
