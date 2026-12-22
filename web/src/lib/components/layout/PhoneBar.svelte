<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import Settings2 from '@lucide/svelte/icons/settings-2'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { filterPath, view } from '$lib/stores/view.svelte'
  import { formatNumber, splitSpeed } from '$lib/utils/format'
  import LimitMenu from './LimitMenu.svelte'
  import Logo from './Logo.svelte'
  import { filesItem, filterItems, folderItems, settingsItems, type NavItem } from './nav'

  /** The rail, laid on its side for phones and small windows. */
  const TABS = [filterPath('all'), filterPath('active'), filterPath('done')]

  const speed = $derived(splitSpeed(system.speed))
  const button = 'grid h-10 min-w-10 place-items-center rounded-control bg-white/15 px-2 text-small font-semibold'

  // The usual lists are tabs; the others, and every section of the settings, are in a menu.
  const filters = $derived(filterItems())
  const tabs = $derived(filters.filter(({ path }) => TABS.includes(path)))
  const others = $derived([...filters.filter(({ path }) => !TABS.includes(path)), ...folderItems(), filesItem()])

  const tabClass = (active: boolean) =>
    `flex h-10 items-center gap-1.5 rounded-t-control px-3 whitespace-nowrap ${
      active ? 'bg-bg font-semibold text-fg' : 'font-medium text-on-flow'
    }`
</script>

{#snippet label({ label, active, count }: NavItem)}
  <span class="truncate">{label}</span>
  {#if count}
    <span class="font-normal {active ? 'text-fg-muted' : 'text-on-flow-muted'}">{formatNumber(count)}</span>
  {/if}
{/snippet}

<!-- The list of the system, under what looks like a tab. -->
{#snippet menu(items: NavItem[], text: string)}
  {const current = $derived(items.find((entry) => entry.active))}
  <li class="relative min-w-0 {tabClass(!!current)} focus-within:outline-2 focus-within:-outline-offset-2">
    {#if current}{@render label(current)}{:else}{text}{/if}
    <ChevronDown size={16} class="shrink-0" aria-hidden="true" />
    <select
      class="absolute inset-0 w-full cursor-pointer text-base text-fg opacity-0"
      aria-label={text}
      value={current?.path ?? ''}
      onchange={(e) => router.go(e.currentTarget.value)}
    >
      {#if !current}<option value="" disabled>{text}</option>{/if}
      {#each items as entry (entry.path)}
        <option value={entry.path}>{entry.label}{entry.count ? ` (${formatNumber(entry.count)})` : ''}</option>
      {/each}
    </select>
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
  <nav aria-label={t('rail.label')}>
    <ul class="flex px-2">
      {#if view.settings}
        {@render menu(settingsItems(), t('settings.title'))}
      {:else}
        {#each tabs as entry (entry.path)}
          <li class="shrink-0">
            <a
              href={router.href(entry.path)}
              aria-current={entry.active ? 'page' : undefined}
              class={tabClass(entry.active)}
            >
              {@render label(entry)}
            </a>
          </li>
        {/each}
        {@render menu(others, t('rail.others'))}
      {/if}
    </ul>
  </nav>
</header>

<style>
  header :global(:focus-visible) {
    outline-color: var(--on-flow);
    outline-offset: -2px;
  }
</style>
