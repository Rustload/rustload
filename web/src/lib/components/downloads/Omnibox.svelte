<script lang="ts">
  import FilePlus from '@lucide/svelte/icons/file-plus'
  import X from '@lucide/svelte/icons/x'
  import { t } from '$lib/i18n/index.svelte'
  import { adding } from '$lib/stores/adding.svelte'
  import { view } from '$lib/stores/view.svelte'
  import { containsLinks } from '$lib/utils/links'
  import IconButton from '../ui/IconButton.svelte'

  /**
   * The one field of the page. Links become downloads as soon as they are pasted; any other text
   * filters the list.
   */
  let input: HTMLInputElement | undefined = $state()
  let picker: HTMLInputElement | undefined = $state()

  export function focus() {
    input?.focus()
    input?.select()
  }

  function onpaste(event: ClipboardEvent) {
    const text = event.clipboardData?.getData('text') ?? ''
    if (!containsLinks(text)) return
    event.preventDefault()
    view.search = ''
    adding.add(text)
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault()
      if (adding.add(view.search)) view.search = ''
      else if (!view.search.trim() && adding.open) adding.submit()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      if (view.search) view.search = ''
      else if (adding.open) adding.clear()
      else input?.blur()
    }
  }
</script>

<div class="flex h-16 shrink-0 items-center gap-2 pr-3 pl-4 sm:h-19 sm:pr-5 sm:pl-7">
  <input
    bind:this={input}
    bind:value={view.search}
    {onpaste}
    {onkeydown}
    type="text"
    inputmode="search"
    enterkeyhint="go"
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    aria-label={t('omnibox.label')}
    placeholder={t('omnibox.placeholder')}
    class="h-full min-w-0 flex-1 bg-transparent text-lg tracking-[-0.01em] caret-flow outline-none placeholder:text-fg-faint
      sm:text-xl"
  />
  {#if view.search}
    <IconButton icon={X} label={t('omnibox.clear')} onclick={() => (view.search = '')} />
  {/if}
  <IconButton icon={FilePlus} label={t('omnibox.torrent')} onclick={() => picker?.click()} />
  <input
    bind:this={picker}
    type="file"
    accept=".torrent,application/x-bittorrent"
    multiple
    class="hidden"
    onchange={(e) => {
      adding.add('', [...(e.currentTarget.files ?? [])])
      e.currentTarget.value = ''
    }}
  />
</div>
