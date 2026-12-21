<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause'
  import { api, type Package } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { formatBytes, formatDuration, formatPercent, formatSpeed } from '$lib/utils/format'
  import { packageFlow, packageProgress } from '$lib/utils/packages'
  import IconButton from '../ui/IconButton.svelte'
  import Fill from './Fill.svelte'
  import RowButton from './RowButton.svelte'

  /** A package on the move. */
  let { pkg }: { pkg: Package } = $props()

  const flow = $derived(packageFlow(pkg))
  const progress = $derived(packageProgress(pkg))
  const failed = $derived(pkg.files.filter((f) => f.status === 'failed').length)
  const pausable = $derived(flow.kind !== 'working')

  const parts = $derived.by(() => {
    if (flow.kind === 'remote') {
      const debrid = pkg.debrid
      return [
        t('list.remote'),
        debrid?.size ? formatBytes(debrid.size) : null,
        debrid?.seeders != null ? t('list.seeders', { count: debrid.seeders }) : null,
      ]
    }
    if (flow.kind === 'working') return [t(pkg.status === 'extracting' ? 'list.extracting' : 'list.verifying')]
    if (system.paused) return [t('list.paused')]
    if (progress.speed <= 0) return [t('list.starting')]
    return [
      formatSpeed(progress.speed),
      progress.eta !== null ? t('list.left', { duration: formatDuration(progress.eta) }) : null,
    ]
  })
</script>

{#snippet content(copy: boolean)}
  <div class="flex h-19 items-center gap-4 px-4 sm:px-7">
    <div class="min-w-0 flex-1">
      <p class="truncate text-[1.0625rem] leading-tight font-semibold tracking-[-0.01em]">{pkg.name}</p>
      <p class="mt-1 flex gap-x-4 truncate text-small">
        {#each parts.filter((p) => p !== null) as part, i (i)}<span>{part}</span>{/each}
        {#if failed}<span class="font-semibold">{t('list.someFailed', { count: failed })}</span>{/if}
      </p>
    </div>
    {#if pausable}
      <!-- Room for the pause button, which sits above both layers. -->
      <span class="hidden w-9 shrink-0 sm:block" aria-hidden="true"></span>
    {/if}
    <span class="shrink-0 text-[2rem] leading-none font-semibold readout sm:text-[2.125rem]" aria-hidden={copy}>
      {flow.ratio === null && progress.downloaded > 0 ? formatBytes(progress.downloaded) : formatPercent(flow.ratio)}
    </span>
  </div>
{/snippet}

<li class="group relative" data-package={pkg.id}>
  <Fill {...flow} label={pkg.name} {content} />
  <RowButton id={pkg.id} name={pkg.name} />
  {#if pausable}
    <!-- Shown to a pointer or the keyboard; under a finger, the row opens instead. -->
    <span
      class="pointer-events-none absolute top-1/2 right-28 hidden -translate-y-1/2 opacity-0 group-hover:pointer-events-auto
        group-hover:opacity-100 focus-within:opacity-100 sm:block"
    >
      <IconButton
        icon={Pause}
        label={t('list.pause', { name: pkg.name })}
        class="bg-bg/85 text-fg hover:bg-bg"
        onclick={() => queue.run(() => api.packages.pause(pkg.id))}
      />
    </span>
  {/if}
</li>
