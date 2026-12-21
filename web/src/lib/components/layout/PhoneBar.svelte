<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import Settings2 from '@lucide/svelte/icons/settings-2'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { view } from '$lib/stores/view.svelte'
  import { formatNumber, splitSpeed } from '$lib/utils/format'
  import LimitMenu from './LimitMenu.svelte'
  import Logo from './Logo.svelte'
  import { filterItems, folderItems, settingsItems, type NavItem } from './nav'

  /** The rail, laid on its side for phones and small windows. */
  const speed = $derived(splitSpeed(system.speed))
  const button = 'grid h-10 min-w-10 place-items-center rounded-control bg-white/15 px-2 text-small font-semibold'

  /** Keeps the current tab in sight. */
  function reveal(node: HTMLElement, active: boolean) {
    const show = (on: boolean) => on && node.scrollIntoView({ block: 'nearest', inline: 'center' })
    show(active)
    return { update: show }
  }
</script>

{#snippet tab({ path, label, active, count }: NavItem)}
  <li class="shrink-0" use:reveal={active}>
    <a
      href={router.href(path)}
      aria-current={active ? 'page' : undefined}
      class="flex h-10 items-center gap-2 rounded-t-control px-3.5 whitespace-nowrap
        {active ? 'bg-bg font-semibold text-fg' : 'font-medium text-on-flow'}"
    >
      {label}
      {#if count}
        <span class="font-normal {active ? 'text-fg-muted' : 'text-on-flow-muted'}">{formatNumber(count)}</span>
      {/if}
    </a>
  </li>
{/snippet}

<header
  class="sticky top-0 z-30 bg-flow pt-[env(safe-area-inset-top)] text-on-flow transition-colors duration-500 lg:hidden"
>
  <div class="flex items-center gap-3 px-4 pt-3 pb-3">
    <a href={router.href('/')} aria-label={view.settings ? t('rail.back') : t('rail.home')} class="shrink-0">
      {#if view.settings}<ArrowLeft size={24} aria-hidden="true" />{:else}<Logo size={28} mono />{/if}
    </a>
    <div class="min-w-0 flex-1 leading-tight">
      <p class="truncate text-lg font-semibold">
        {#if status.title === null}{speed.value} {speed.unit}{:else}{status.title}{/if}
      </p>
      {#if status.detail}<p class="truncate text-small text-on-flow-muted">{status.detail}</p>{/if}
    </div>
    <LimitMenu class="{button} hidden sm:grid" />
    <button
      type="button"
      class={button}
      aria-label={system.paused ? t('rail.resumeAll') : t('rail.pauseAll')}
      onclick={() => system.togglePause()}
    >
      {#if system.paused}<Play size={18} aria-hidden="true" />{:else}<Pause size={18} aria-hidden="true" />{/if}
    </button>
    <a href={router.href('/settings/general')} class={button} aria-label={t('settings.title')}>
      <Settings2 size={18} aria-hidden="true" />
    </a>
  </div>
  <nav aria-label={t('rail.label')} class="[scrollbar-width:none] overflow-x-auto">
    <ul class="flex w-max px-2">
      {#each view.settings ? settingsItems() : [...filterItems(), ...folderItems()] as entry (entry.path)}
        {@render tab(entry)}
      {/each}
    </ul>
  </nav>
</header>

<style>
  header :global(:focus-visible) {
    outline-color: var(--on-flow);
    outline-offset: -2px;
  }
</style>
