<script lang="ts">
  import Folder from '@lucide/svelte/icons/folder'
  import { api, type FileEntry, type FileRoot } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import { isInside, splitPath } from '$lib/utils/files'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Breadcrumbs from './Breadcrumbs.svelte'

  /** Chooses the folder where `paths` go. */
  let {
    paths,
    open = $bindable(),
    onmove,
  }: { paths: string[]; open: boolean; onmove: (to: string) => Promise<boolean> } = $props()

  let roots = $state.raw<FileRoot[]>([])
  let path = $state<string | null>(null)
  let folders = $state.raw<FileEntry[]>([])
  let error = $state<string | null>(null)
  let moving = $state(false)

  async function show(next: string | null) {
    error = null
    try {
      const answer = await api.files.browse(next)
      roots = answer.roots
      path = answer.path
      // A folder cannot go into itself.
      folders = answer.entries.filter((e) => e.kind === 'folder' && !paths.includes(e.path))
    } catch (err) {
      error = errorMessage(err)
    }
  }
  $effect(() => {
    if (open) show(null)
  })

  const choices = $derived(
    path === null
      ? roots.filter((r) => !r.missing).map((r) => ({ name: r.name ?? splitPath(r.path)[1], path: r.path }))
      : folders,
  )
  /** Where they already are. */
  const same = $derived(path !== null && paths.every((p) => splitPath(p)[0] === path))
  const allowed = $derived(path !== null && !same && !paths.some((p) => isInside(path!, p)))

  async function move() {
    moving = true
    if (await onmove(path!)) open = false
    moving = false
  }
</script>

<Dialog bind:open title={t('files.moveTitle', { count: paths.length, name: splitPath(paths[0] ?? '')[1] })}>
  <Breadcrumbs {roots} {path} onselect={show} />
  {#if error}<Alert class="mt-3">{error}</Alert>{/if}
  <ul class="mt-3 min-h-40">
    {#each choices as folder (folder.path)}
      <li>
        <button
          type="button"
          class="flex h-10 w-full items-center gap-3 rounded-control px-2 text-left hover:bg-sunken"
          onclick={() => show(folder.path)}
        >
          <Folder size={17} class="shrink-0 text-fg-muted" aria-hidden="true" />
          <span class="truncate">{folder.name}</span>
        </button>
      </li>
    {:else}
      <li class="px-2 py-2 text-fg-muted">{t('files.noFolder')}</li>
    {/each}
  </ul>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" disabled={!allowed} loading={moving} onclick={move}>{t('files.moveHere')}</Button>
  {/snippet}
</Dialog>
