<script lang="ts">
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import { onMount, tick } from 'svelte'
  import { api, type CatalogPlugin, type Plugin } from '$lib/api'
  import PluginRow from '$lib/components/settings/PluginRow.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import Loading from '$lib/components/ui/Loading.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import { inLanguage, t } from '$lib/i18n/index.svelte'
  import { docs } from '$lib/config'
  import { plugins } from '$lib/stores/catalog.svelte'
  import { errorMessage, toasts } from '$lib/stores/toasts.svelte'

  let address = $state('')
  let installing = $state(false)
  let error = $state<string | null>(null)
  /** Picked in the catalogue since the page opened. */
  let picked = $state<string[]>([])
  let busy = $state<string | null>(null)

  onMount(() => {
    plugins.load().catch((err) => toasts.error(err))
    void plugins.loadCatalog()
    return () => (plugins.list = null)
  })

  /** The ones Rustload comes with wait in the catalogue until they are picked. */
  const used = $derived(
    plugins.list?.filter(
      (p) => p.enabled || !p.builtin || p.error || picked.includes(p.id) || p.settings.some((s) => s.set),
    ),
  )
  const offered = $derived(
    [
      ...(plugins.list ?? []).filter((p) => !used?.includes(p)),
      ...(plugins.catalog ?? []).filter((p) => !plugins.list?.some((installed) => installed.id === p.id)),
    ].sort((a, b) => inLanguage(a.name).localeCompare(inLanguage(b.name))),
  )

  function newVersion(id: string): string | null {
    return plugins.catalog?.find((p) => p.id === id && p.update)?.version ?? null
  }

  async function reload() {
    await Promise.all([plugins.load(), plugins.loadCatalog()])
  }

  /** The list above may have grown out of sight. */
  async function show(id: string) {
    await tick()
    document.getElementById(`plugin-${id}`)?.scrollIntoView({ block: 'nearest' })
  }

  async function pick(plugin: Plugin | CatalogPlugin) {
    busy = plugin.id
    try {
      const installed = 'builtin' in plugin ? plugin : await api.plugins.install({ catalog: plugin.id })
      // Nothing to fill in: it works at once.
      if (!installed.settings.some((s) => s.required && !s.set)) {
        await api.plugins.update(plugin.id, { enabled: true })
      }
      picked.push(plugin.id)
      await plugins.load()
      await show(plugin.id)
    } catch (err) {
      toasts.error(err)
    } finally {
      busy = null
    }
  }

  async function install(event: SubmitEvent) {
    event.preventDefault()
    installing = true
    error = null
    try {
      const { id } = await api.plugins.install({ url: address.trim() })
      address = ''
      picked.push(id)
      await reload()
      await show(id)
    } catch (err) {
      error = errorMessage(err)
    } finally {
      installing = false
    }
  }
</script>

<Panel title={t('settings.plugins.installed')} description={t('settings.plugins.intro')} flush>
  {#if used?.length}
    <ul class="divide-y divide-line">
      {#each used as plugin (plugin.id)}
        <PluginRow
          {plugin}
          picked={picked.includes(plugin.id)}
          update={newVersion(plugin.id)}
          onchange={reload}
          onremove={() => (picked = picked.filter((id) => id !== plugin.id))}
        />
      {/each}
    </ul>
  {:else if used}
    <p class="p-5 text-fg-muted">{t('settings.plugins.none')}</p>
  {:else}
    <div class="p-5"><Loading compact /></div>
  {/if}
</Panel>

<Panel title={t('settings.plugins.catalog')} description={t('settings.plugins.catalogHint')} flush>
  <ul class="divide-y divide-line">
    {#each offered as plugin (plugin.id)}
      {const name = $derived(inLanguage(plugin.name))}
      <li class="flex items-center gap-4 px-5 py-4">
        <div class="min-w-0 flex-1">
          <p class="font-medium">{name}</p>
          <p class="text-small text-fg-muted">{inLanguage(plugin.description)}</p>
        </div>
        <Button
          size="sm"
          loading={busy === plugin.id}
          disabled={busy !== null}
          aria-label={`${t('settings.plugins.install')} ${name}`}
          onclick={() => pick(plugin)}
        >
          {t('settings.plugins.install')}
        </Button>
      </li>
    {/each}
    {#if plugins.catalogError}
      <li class="flex items-center gap-4 px-5 py-4">
        <p class="min-w-0 flex-1 text-small break-words text-fg-muted">{plugins.catalogError}</p>
        <Button size="sm" onclick={() => plugins.loadCatalog()}>{t('settings.plugins.retry')}</Button>
      </li>
    {:else if !plugins.catalog}
      <li class="p-5"><Loading compact /></li>
    {/if}
  </ul>
</Panel>

<Panel title={t('settings.plugins.more')} description={t('settings.plugins.moreHint')}>
  {#snippet actions()}
    <Button size="sm" icon={ExternalLink} href={docs('plugins.html')} external>
      {t('settings.plugins.write')}
    </Button>
  {/snippet}
  <form onsubmit={install}>
    <Field label={t('settings.plugins.address')} hint={t('settings.plugins.trust')} {error}>
      {#snippet children({ id, describedBy, invalid })}
        <div class="flex gap-2">
          <TextInput
            {id}
            type="url"
            bind:value={address}
            {invalid}
            placeholder="https://…/plugin.js"
            autocomplete="off"
            spellcheck={false}
            aria-describedby={describedBy}
            class="flex-1"
          />
          <Button type="submit" loading={installing} disabled={!address.trim()}>{t('settings.plugins.install')}</Button>
        </div>
      {/snippet}
    </Field>
  </form>
</Panel>
