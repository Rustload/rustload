<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import { onMount, tick } from 'svelte'
  import { api, type LogLevel } from '$lib/api'
  import Button from '$lib/components/ui/Button.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import SearchInput from '$lib/components/ui/SearchInput.svelte'
  import Segmented from '$lib/components/ui/Segmented.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { logs } from '$lib/stores/logs.svelte'
  import { formatLogTime } from '$lib/utils/format'
  import { logTone, toneText } from '$lib/utils/status'

  const RANK: Record<LogLevel, number> = { ERROR: 0, WARN: 1, INFO: 2, DEBUG: 3 }

  let level = $state<LogLevel>('INFO')
  let query = $state('')
  let follow = $state(true)
  let viewport: HTMLDivElement | undefined = $state()

  onMount(() => {
    if (!logs.loaded) logs.load()
  })

  const visible = $derived.by(() => {
    const needle = query.trim().toLowerCase()
    const max = RANK[level]
    return logs.entries.filter(
      (e) =>
        RANK[e.level] <= max &&
        (!needle || e.message.toLowerCase().includes(needle) || e.target.toLowerCase().includes(needle)),
    )
  })

  // Stick to the bottom while following; scrolling up pauses following.
  $effect(() => {
    void visible
    if (!follow) return
    tick().then(() => viewport?.scrollTo({ top: viewport.scrollHeight }))
  })

  function onscroll() {
    if (!viewport) return
    const atBottom = viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight < 24
    if (follow !== atBottom) follow = atBottom
  }

  const levels = $derived(
    (['ERROR', 'WARN', 'INFO', 'DEBUG'] as const).map((value) => ({ value, label: t(`logs.levels.${value}`) })),
  )
</script>

<Panel title={t('logs.title')} flush>
  {#snippet actions()}
    <Button size="sm" icon={Download} href={api.logs.fileUrl()} download>{t('logs.download')}</Button>
  {/snippet}
  <div class="flex flex-wrap items-center gap-x-5 gap-y-3 px-5 py-4">
    <Segmented bind:value={level} options={levels} label={t('logs.levelLabel')} class="max-w-full overflow-x-auto" />
    <SearchInput bind:value={query} placeholder={t('logs.searchPlaceholder')} class="min-w-48 flex-1 sm:max-w-80" />
  </div>

  <div
    bind:this={viewport}
    {onscroll}
    class="h-96 overflow-auto border-t border-line font-mono text-xs leading-relaxed"
    role="log"
    aria-live="off"
  >
    {#if visible.length === 0}
      <p class="p-6 text-center font-sans text-sm text-fg-faint">{t('logs.empty')}</p>
    {:else}
      <ol class="py-2">
        {#each visible as entry (entry.id)}
          <li
            class="log-row grid grid-cols-[4.75rem_3.25rem_minmax(0,1fr)] gap-x-3 px-3 py-px hover:bg-sunken md:grid-cols-[4.75rem_3.25rem_10rem_minmax(0,1fr)]"
          >
            <time class="text-fg-faint">{formatLogTime(entry.ts_ms)}</time>
            <span class="font-semibold {toneText[logTone[entry.level]]}">{entry.level}</span>
            <span class="hidden truncate text-fg-faint md:block" title={entry.target}>{entry.target}</span>
            <span class="break-words whitespace-pre-wrap text-fg">{entry.message}</span>
          </li>
        {/each}
      </ol>
    {/if}
  </div>
</Panel>

<style>
  .log-row {
    content-visibility: auto;
    contain-intrinsic-size: auto 1.25rem;
  }
</style>
