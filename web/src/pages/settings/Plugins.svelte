<script lang="ts">
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import { onMount } from 'svelte'
  import { api } from '$lib/api'
  import PluginRow from '$lib/components/settings/PluginRow.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import Loading from '$lib/components/ui/Loading.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { docs } from '$lib/config'
  import { plugins } from '$lib/stores/catalog.svelte'
  import { errorMessage, toasts } from '$lib/stores/toasts.svelte'

  let address = $state('')
  let installing = $state(false)
  let error = $state<string | null>(null)

  onMount(() => {
    plugins.load().catch((err) => toasts.error(err))
    return () => (plugins.list = null)
  })

  async function install(event: SubmitEvent) {
    event.preventDefault()
    installing = true
    error = null
    try {
      await api.plugins.install(address.trim())
      address = ''
      await plugins.load()
    } catch (err) {
      error = errorMessage(err)
    } finally {
      installing = false
    }
  }
</script>

<Panel title={t('settings.plugins.installed')} description={t('settings.plugins.intro')} flush>
  {#if plugins.list}
    <ul class="divide-y divide-line">
      {#each plugins.list as plugin (plugin.id)}
        <PluginRow {plugin} onchange={() => plugins.load()} />
      {/each}
    </ul>
  {:else}
    <div class="p-5"><Loading compact /></div>
  {/if}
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
