<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { view } from '$lib/stores/view.svelte'
  import { formatNumber } from '$lib/utils/format'
  import Logo from './Logo.svelte'
  import { filesItem, filterItems, folderItems, settingsItems, type NavItem } from './nav'
  import RailStatus from './RailStatus.svelte'

  /**
   * The coloured column every download grows out of. It says where you are (the current item opens onto
   * the page) and, at the bottom, what Rustload is doing.
   */
</script>

{#snippet item({ path, label, active, count }: NavItem)}
  <li>
    <a
      href={router.href(path)}
      aria-current={active ? 'page' : undefined}
      class="flex h-9 items-center gap-3 rounded-l-control {active
        ? 'bg-bg pr-5 pl-3 font-semibold text-fg'
        : 'pr-5 pl-3 font-medium text-on-flow hover:bg-white/12'}"
    >
      <span class="min-w-0 flex-1 truncate">{label}</span>
      {#if count}
        <span class="font-normal {active ? 'text-fg-muted' : 'text-on-flow-muted'}">{formatNumber(count)}</span>
      {/if}
    </a>
  </li>
{/snippet}

<aside class="rail hidden h-dvh flex-col bg-flow pt-5 pb-5 text-on-flow transition-colors duration-500 lg:flex">
  <a href={router.href('/')} class="mb-6 ml-5 shrink-0 self-start" aria-label={t('rail.home')}>
    <Logo size={26} withName mono />
  </a>

  <nav aria-label={t('rail.label')} class="min-h-0 flex-1 [scrollbar-width:none] overflow-y-auto pb-6 pl-2">
    {#if view.settings}
      <a
        href={router.href('/')}
        class="mb-4 flex h-9 items-center gap-2 rounded-l-control pl-3 font-medium text-on-flow hover:bg-white/12"
      >
        <ArrowLeft size={16} aria-hidden="true" />
        {t('rail.back')}
      </a>
      <ul>
        {#each settingsItems() as entry (entry.path)}{@render item(entry)}{/each}
      </ul>
    {:else}
      <ul>
        {#each filterItems() as entry (entry.path)}{@render item(entry)}{/each}
      </ul>
      {#if folderItems().length}
        <h2 class="mt-6 mb-1 pl-3 text-[0.9375rem] font-semibold">{t('rail.folders')}</h2>
        <ul>
          {#each folderItems() as entry (entry.path)}{@render item(entry)}{/each}
        </ul>
      {/if}
      <ul class="mt-6">{@render item(filesItem())}</ul>
    {/if}
  </nav>

  <RailStatus />
</aside>

<style>
  .rail :global(:focus-visible) {
    outline-color: var(--on-flow);
    outline-offset: -2px;
  }
</style>
