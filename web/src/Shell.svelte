<script lang="ts">
  import PhoneBar from '$lib/components/layout/PhoneBar.svelte'
  import Rail from '$lib/components/layout/Rail.svelte'
  import ShortcutsDialog from '$lib/components/layout/ShortcutsDialog.svelte'
  import ConfirmHost from '$lib/components/ui/ConfirmHost.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { adding } from '$lib/stores/adding.svelte'
  import { accounts, categories } from '$lib/stores/catalog.svelte'
  import { history } from '$lib/stores/history.svelte'
  import { live } from '$lib/stores/live.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { toasts } from '$lib/stores/toasts.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { view } from '$lib/stores/view.svelte'
  import { isTyping } from '$lib/utils/keyboard'
  import { containsLinks, isTorrentFile } from '$lib/utils/links'
  import { onMount, tick, type Component } from 'svelte'
  import Downloads from './pages/Downloads.svelte'

  // Pages visited less often load on first use, keeping the first paint light.
  type Lazy = Promise<{ default: Component<any> }>
  const lazy = (load: () => Lazy) => {
    let module: Lazy | undefined
    return () => (module ??= load())
  }
  const loadStats = lazy(() => import('./pages/Stats.svelte'))
  const loadFiles = lazy(() => import('./pages/Files.svelte'))
  const loadSettings = lazy(() => import('./pages/Settings.svelte'))

  let downloads: Downloads | undefined = $state()

  /** Links handed over in the page URL: the PWA share target (`title`/`text`/`url`), the bookmarklet and the desktop app (`add`). */
  function takeSharedLinks() {
    const params = new URLSearchParams(window.location.search)
    const shared = ['add', 'url', 'text', 'title'].map((key) => params.get(key) ?? '').filter(Boolean)
    if (!shared.length) return
    window.history.replaceState(null, '', window.location.pathname + window.location.hash)
    adding.add(shared.join('\n'), [], false)
  }

  onMount(() => {
    Promise.all([settings.load(), system.load(), categories.load(), accounts.load(), queue.load(), history.load()])
      .then(takeSharedLinks)
      .catch((err) => toasts.error(err))
    live.start()
    return () => live.stop()
  })

  // While nothing can move, the colour of the whole interface turns to steel.
  $effect(() => {
    document.documentElement.classList.toggle('at-rest', status.atRest)
    return () => document.documentElement.classList.remove('at-rest')
  })

  async function focusField() {
    if (!view.list) router.go('/')
    await tick()
    downloads?.focusField()
  }

  function onkeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'k') {
      if (document.querySelector('dialog[open]')) return
      event.preventDefault()
      focusField()
      return
    }
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || isTyping(event.target)) return
    if (event.key === '/' || event.key.toLowerCase() === 'n') {
      event.preventDefault()
      focusField()
    } else if (event.key === '?') {
      event.preventDefault()
      ui.shortcutsOpen = true
    }
  }

  function take(text: string, files: File[] = []) {
    if (adding.add(text, files) && !view.list) router.go('/')
  }

  // Links pasted anywhere outside a field are downloads.
  function onpaste(event: ClipboardEvent) {
    if (event.defaultPrevented || isTyping(event.target)) return
    const text = event.clipboardData?.getData('text') ?? ''
    if (!containsLinks(text)) return
    event.preventDefault()
    take(text)
  }

  // So are links and .torrent files dropped anywhere. Other files are refused instead of letting the
  // browser navigate away to them.
  const dropTypes = ['Files', 'text/uri-list', 'text/plain']
  let dropping = $state(false)

  function ondragover(event: DragEvent) {
    if (!event.dataTransfer?.types.some((type) => dropTypes.includes(type))) return
    event.preventDefault()
    dropping = true
  }

  function ondrop(event: DragEvent) {
    dropping = false
    const data = event.dataTransfer
    if (!data || event.defaultPrevented) return
    event.preventDefault()
    const files = [...data.files]
    const torrents = files.filter(isTorrentFile)
    const text = data.getData('text/uri-list') || data.getData('text/plain')
    if (torrents.length || containsLinks(text)) take(text, torrents)
    else if (files.length) toasts.push('warning', t('add.onlyTorrents'))
  }
</script>

<svelte:window {onkeydown} {onpaste} />
<svelte:document
  {ondragover}
  {ondrop}
  ondragleave={(e) => {
    if (!e.relatedTarget) dropping = false
  }}
  ondragend={() => (dropping = false)}
/>

<div class="min-h-dvh lg:grid lg:h-dvh lg:grid-cols-[14.75rem_minmax(0,1fr)] lg:overflow-hidden">
  <Rail />
  <PhoneBar />
  <main class="min-w-0">
    {#if view.list}
      <Downloads bind:this={downloads} />
    {:else}
      <div class="px-4 pt-7 pb-20 sm:px-7 lg:h-dvh lg:overflow-y-auto lg:px-10 lg:pt-9">
        {#if view.files}
          {#await loadFiles() then { default: Files }}
            <Files path={router.segments[1] ? decodeURIComponent(router.segments[1]) : null} />
          {/await}
        {:else if view.page === 'stats'}
          {#await loadStats() then { default: Stats }}<Stats />{/await}
        {:else}
          {#await loadSettings() then { default: Settings }}<Settings section={router.segments[1]} />{/await}
        {/if}
      </div>
    {/if}
  </main>
</div>

{#if dropping}
  <div class="pointer-events-none fixed inset-0 z-50 grid place-items-center bg-flow/92 text-on-flow">
    <p class="px-6 text-center text-[2.25rem] leading-tight font-semibold tracking-[-0.02em]">{t('add.drop')}</p>
  </div>
{/if}

<ShortcutsDialog />
<ConfirmHost />
