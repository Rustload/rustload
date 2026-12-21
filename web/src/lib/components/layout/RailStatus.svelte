<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import Settings2 from '@lucide/svelte/icons/settings-2'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { formatBytes, splitSpeed } from '$lib/utils/format'
  import LimitMenu from './LimitMenu.svelte'
  import SpeedLine from './SpeedLine.svelte'

  const speed = $derived(splitSpeed(system.speed))
  const button =
    'flex h-9 min-w-0 items-center justify-center gap-2 rounded-control bg-white/15 px-2.5 font-semibold hover:bg-white/25'
</script>

<div class="shrink-0 px-5">
  <a href={router.href('/stats')} class="block" title={t('rail.stats')}>
    <SpeedLine />
    {#if status.title === null}
      <p class="flex items-end gap-1.5">
        <span class="text-[3.75rem] leading-[0.85] font-semibold readout">{speed.value}</span>
        <span class="font-semibold">{speed.unit}</span>
      </p>
    {:else}
      <p class="text-[1.875rem] leading-[1.05] font-semibold readout text-balance">{status.title}</p>
    {/if}
  </a>
  <p class="mt-2.5 text-small text-on-flow-muted">
    {#if status.detail}{status.detail}<br />{/if}
    {#if status.diskFree !== null}{t('state.diskFree', { size: formatBytes(status.diskFree) })}{/if}
  </p>

  <div class="mt-4 grid grid-cols-[1fr_auto] gap-1.5">
    <button type="button" class="{button} col-span-2" onclick={() => system.togglePause()}>
      {#if system.paused}
        <Play size={15} strokeWidth={2.5} aria-hidden="true" />{t('rail.resume')}
      {:else}
        <Pause size={15} strokeWidth={2.5} aria-hidden="true" />{t('rail.pause')}
      {/if}
    </button>
    <LimitMenu class="{button} w-full" />
    <a
      href={router.href('/settings/general')}
      class={button}
      aria-label={t('settings.title')}
      title={t('settings.title')}
    >
      <Settings2 size={17} aria-hidden="true" />
    </a>
  </div>
</div>
