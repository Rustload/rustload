<script lang="ts">
  import type { Component } from 'svelte'
  import { SETTINGS_SECTIONS, type SettingsSectionId } from '$lib/components/layout/nav'
  import Loading from '$lib/components/ui/Loading.svelte'
  import PageHeader from '$lib/components/ui/PageHeader.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { clock } from '$lib/stores/ui.svelte'
  import Accounts from './settings/Accounts.svelte'
  import Connections from './settings/Connections.svelte'
  import Downloads from './settings/Downloads.svelte'
  import Folders from './settings/Folders.svelte'
  import General from './settings/General.svelte'
  import Media from './settings/Media.svelte'
  import Plugins from './settings/Plugins.svelte'
  import System from './settings/System.svelte'

  let { section }: { section?: string } = $props()

  const VIEWS: Record<SettingsSectionId, Component> = {
    general: General,
    downloads: Downloads,
    folders: Folders,
    accounts: Accounts,
    media: Media,
    connections: Connections,
    plugins: Plugins,
    system: System,
  }

  const current = $derived(SETTINGS_SECTIONS.find((id) => id === section) ?? 'general')
  const View = $derived(VIEWS[current])

  /** The text field being filled in: saving waits until the user leaves it. */
  let editing = $state(false)

  function isTextField(target: EventTarget | null): boolean {
    return !!(target as HTMLElement | null)?.closest(
      'textarea, input:not([type="checkbox"], [type="radio"], [type="file"])',
    )
  }

  $effect(() => {
    // Every edit counts, not only the first one after a save.
    void JSON.stringify(settings.draft)
    if (!settings.pending.length || settings.saving || editing) return
    const timer = setTimeout(() => settings.save(), 250)
    return () => clearTimeout(timer)
  })
  // Leaving the settings leaves the field too.
  $effect(() => () => void settings.save())

  const justSaved = $derived(settings.savedAt !== null && clock.now - settings.savedAt < 3000)
</script>

<div
  class="@container mx-auto max-w-2xl xl:max-w-[68rem]"
  onfocusin={(e) => (editing = isTextField(e.target))}
  onfocusout={() => (editing = false)}
  role="presentation"
>
  <PageHeader title={t(`settings.sections.${current}`)}>
    <p class="mr-auto text-fg-muted" role="status">
      {#if settings.saving}{t('settings.saving')}{:else if justSaved && !settings.dirty}{t('settings.saved')}{/if}
    </p>
  </PageHeader>
  {#if settings.error}
    <p role="alert" class="mb-6 rounded-control bg-bad-wash px-4 py-3 text-bad">{settings.error}</p>
  {/if}
  {#if settings.draft}
    <div class="space-y-10 @4xl:space-y-14"><View /></div>
  {:else}
    <Loading />
  {/if}
</div>
