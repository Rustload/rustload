<script lang="ts">
  import { clearHistory, removePackages } from '$lib/actions'
  import { api, type Package } from '$lib/api'
  import AddPanel from '$lib/components/downloads/AddPanel.svelte'
  import Blockers from '$lib/components/downloads/Blockers.svelte'
  import FirstSteps from '$lib/components/downloads/FirstSteps.svelte'
  import FlowRow from '$lib/components/downloads/FlowRow.svelte'
  import Inspector from '$lib/components/downloads/Inspector.svelte'
  import ListHeading from '$lib/components/downloads/ListHeading.svelte'
  import ListRow from '$lib/components/downloads/ListRow.svelte'
  import Omnibox from '$lib/components/downloads/Omnibox.svelte'
  import Spinner from '$lib/components/ui/Spinner.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { adding } from '$lib/stores/adding.svelte'
  import { history } from '$lib/stores/history.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { selection } from '$lib/stores/selection.svelte'
  import { filterPath, view } from '$lib/stores/view.svelte'
  import { formatBytes, formatNumber } from '$lib/utils/format'
  import { isPausedPackage, packageProgress } from '$lib/utils/packages'
  import { isTyping } from '$lib/utils/keyboard'

  /** Finished packages shown under the rest before asking for all of them. */
  const PREVIEW = 8

  let omnibox: Omnibox | undefined = $state()
  export function focusField() {
    omnibox?.focus()
  }

  const wholeList = $derived(view.filter === 'done' || view.folder !== null || view.search.trim() !== '')
  const done = $derived(!view.showDone ? [] : wholeList ? history.items : history.items.slice(0, PREVIEW))
  const waitingSize = $derived(view.waiting.reduce((sum, p) => sum + packageProgress(p).total, 0))
  const nothingYet = $derived(queue.loaded && history.loaded && view.counts.all === 0)
  const nothingHere = $derived(
    queue.loaded &&
      history.loaded &&
      !nothingYet &&
      view.moving.length + view.failed.length + view.waiting.length + done.length === 0,
  )

  $effect(() => {
    selection.order = [...view.moving, ...view.failed, ...view.waiting, ...done].map((p) => p.id)
  })
  $effect(() => {
    if (queue.loaded && history.loaded && !history.stale) selection.prune()
  })
  // Another filter, another list: what was picked in the previous one is out of sight.
  $effect(() => {
    void router.path
    return () => selection.clear()
  })

  // The next finished packages are fetched while the end of the list is in view.
  let endInView = $state(false)
  $effect(() => {
    if (endInView && history.more && !history.loading && !history.failed) history.loadMore()
  })
  function atEnd(node: HTMLElement) {
    const observer = new IntersectionObserver(
      ([entry]) => {
        endInView = entry.isIntersecting
        if (endInView) history.failed = false
      },
      { rootMargin: '400px' },
    )
    observer.observe(node)
    return {
      destroy() {
        observer.disconnect()
        endInView = false
      },
    }
  }

  // ---- order of the queue: drag a waiting package onto another place ----
  const reorderable = $derived(view.filter !== 'failed' && view.folder === null && !view.search.trim())
  let dragged = $state<number | null>(null)
  let target = $state<{ id: number; after: boolean } | null>(null)

  function rowOf(event: DragEvent): HTMLElement | null {
    return (event.target as HTMLElement).closest<HTMLElement>('[data-package]')
  }

  function ondragstart(event: DragEvent) {
    const row = rowOf(event)
    if (!row || !event.dataTransfer) return
    dragged = Number(row.dataset.package)
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('application/x-rustload', String(dragged))
  }

  function ondragover(event: DragEvent) {
    const row = rowOf(event)
    if (dragged === null || !row) return
    event.preventDefault()
    event.stopPropagation()
    const box = row.getBoundingClientRect()
    target = { id: Number(row.dataset.package), after: event.clientY > box.top + box.height / 2 }
  }

  function ondrop(event: DragEvent) {
    if (dragged === null) return
    event.preventDefault()
    event.stopPropagation()
    if (target && target.id !== dragged) {
      const ids = queue.packages.map((p) => p.id).filter((id) => id !== dragged)
      ids.splice(ids.indexOf(target.id) + (target.after ? 1 : 0), 0, dragged)
      queue.reorder(ids)
    }
    ondragend()
  }

  function ondragend() {
    dragged = null
    target = null
  }

  // ---- keyboard ----
  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || isTyping(event.target)) return
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
      event.preventDefault()
      selection.all()
      return
    }
    if (event.ctrlKey || event.metaKey || event.altKey) return
    switch (event.key) {
      case 'ArrowDown':
      case 'ArrowUp': {
        event.preventDefault()
        const id = selection.step(event.key === 'ArrowDown' ? 1 : -1)
        const row = document.querySelector<HTMLElement>(`[data-package="${id}"]`)
        row?.querySelector<HTMLElement>('[role="button"]')?.focus({ preventScroll: true })
        row?.scrollIntoView({ block: 'nearest' })
        break
      }
      case ' ':
        if (!selection.packages.length || (event.target as HTMLElement).closest('button, a, summary')) return
        event.preventDefault()
        toggle(selection.packages.filter((p) => p.finished_at === null))
        break
      case 'Delete':
      case 'Backspace':
        if (selection.packages.length) removePackages(selection.packages)
        break
      case 'Escape':
        if (selection.ids.size) selection.clear()
        else if (adding.open) adding.clear()
        break
    }
  }

  function toggle(packages: Package[]) {
    if (!packages.length) return
    const resume = packages.every(isPausedPackage)
    queue.run(() => Promise.all(packages.map((p) => (resume ? api.packages.resume(p.id) : api.packages.pause(p.id)))))
  }
</script>

<svelte:window {onkeydown} />

<h1 class="sr-only">{t('list.title')}</h1>
<div class="lg:flex lg:h-dvh">
  <div class="@container min-w-0 flex-1 pb-12 lg:overflow-y-auto">
    <Omnibox bind:this={omnibox} />
    {#if adding.open}<AddPanel />{/if}

    {#if nothingYet}
      {#if !adding.open}<FirstSteps />{/if}
    {:else}
      {#if view.moving.length}
        <ul class="space-y-0.5" aria-label={t('rail.active')}>
          {#each view.moving as pkg (pkg.id)}<FlowRow {pkg} />{/each}
        </ul>
      {/if}

      {#if view.filter === 'all' || view.filter === 'failed'}<Blockers />{/if}

      {#if view.failed.length}
        <section>
          <ListHeading title={t('rail.failed')} />
          <ul>
            {#each view.failed as pkg (pkg.id)}<ListRow {pkg} kind="failed" />{/each}
          </ul>
        </section>
      {/if}

      {#if view.waiting.length}
        <section>
          <ListHeading title={t('list.next')} aside={waitingSize > 0 ? formatBytes(waitingSize) : undefined} />
          <ul {ondragstart} {ondragover} {ondrop} {ondragend} class="relative">
            {#each view.waiting as pkg (pkg.id)}
              {#if target?.id === pkg.id && !target.after}<li class="h-0.5 bg-fg" aria-hidden="true"></li>{/if}
              <ListRow {pkg} kind="waiting" draggable={reorderable} />
              {#if target?.id === pkg.id && target.after}<li class="h-0.5 bg-fg" aria-hidden="true"></li>{/if}
            {/each}
          </ul>
        </section>
      {/if}

      {#if done.length}
        <section>
          <ListHeading title={t('rail.done')} aside={formatNumber(history.total)}>
            {#if view.filter === 'done' && !view.search}
              <button
                type="button"
                class="text-fg-muted underline-offset-4 hover:text-fg hover:underline"
                onclick={clearHistory}
              >
                {t('remove.all')}
              </button>
            {/if}
          </ListHeading>
          <ul>
            {#each done as pkg (pkg.id)}<ListRow {pkg} kind="done" />{/each}
          </ul>
          {#if wholeList && history.more}
            <div use:atEnd class="grid h-14 place-items-center text-fg-faint"><Spinner size={16} /></div>
          {:else if history.total > done.length}
            <a
              href={router.href(filterPath('done'))}
              class="inline-block px-4 py-3 font-semibold underline-offset-4 hover:underline sm:px-7"
            >
              {t('list.allDone', { count: history.total })}
            </a>
          {/if}
        </section>
      {/if}

      {#if nothingHere}
        <p class="px-4 py-10 text-lg text-fg-muted sm:px-7">
          {view.search.trim() ? t('list.noMatch', { query: view.search.trim() }) : t('list.nothingHere')}
        </p>
      {/if}
    {/if}
  </div>

  {#if selection.packages.length}
    <!-- A column of its own on wide screens; over the list otherwise. -->
    <button
      type="button"
      class="fixed inset-0 z-30 cursor-default bg-overlay xl:hidden"
      aria-label={t('inspector.close')}
      tabindex="-1"
      onclick={() => selection.clear()}
    ></button>
    <aside
      aria-label={t('inspector.label')}
      class="inspector fixed inset-x-0 bottom-0 z-40 max-h-[82dvh] overflow-y-auto rounded-t-panel bg-panel
        pb-[env(safe-area-inset-bottom)] sm:inset-y-0 sm:right-0 sm:left-auto sm:max-h-none sm:w-96 sm:rounded-none
        xl:static xl:z-auto xl:w-[23.5rem] xl:shrink-0"
    >
      <Inspector />
    </aside>
  {/if}
</div>

<style>
  .inspector {
    animation: arrive 160ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }
  @media (min-width: 40rem) {
    @keyframes arrive {
      from {
        opacity: 0;
        transform: translateX(12px);
      }
    }
  }
</style>
