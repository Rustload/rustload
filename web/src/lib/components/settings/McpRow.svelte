<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import { copy } from '$lib/actions'
  import { docs } from '$lib/config'
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import Button from '../ui/Button.svelte'
  import ConnectionRow from './ConnectionRow.svelte'

  /** AI assistants use Rustload through the Model Context Protocol. */
  const integrations = $derived(settings.draft!.integrations)
  const apiKey = $derived(settings.current?.integrations.api_key ?? '')
  const address = `${window.location.origin}${window.location.pathname}mcp`
  const command = (key: string) =>
    `claude mcp add --transport http rustload ${address} --header "Authorization: Bearer ${key}"`
</script>

<ConnectionRow title={t('settings.mcp.title')} description={t('settings.mcp.intro')} bind:enabled={integrations.mcp}>
  <p>{t('settings.mcp.how')}</p>
  <dl class="grid grid-cols-[6rem_1fr] gap-y-1.5">
    <dt class="text-fg-muted">{t('settings.mcp.address')}</dt>
    <dd class="break-all">{address}</dd>
    <dt class="text-fg-muted">{t('settings.mcp.header')}</dt>
    <dd class="break-all">Authorization: Bearer {t('settings.mcp.key')}</dd>
  </dl>
  <div class="flex flex-wrap gap-2">
    <Button size="sm" icon={Copy} onclick={() => copy(address)}>{t('settings.mcp.copyAddress')}</Button>
    <Button size="sm" icon={Copy} onclick={() => copy(apiKey)} disabled={!apiKey}>{t('settings.arr.copyKey')}</Button>
    <Button size="sm" icon={Copy} onclick={() => copy(command(apiKey))} disabled={!apiKey}>
      {t('settings.mcp.copyCommand')}
    </Button>
  </div>
  <p class="text-small text-fg-muted">
    {t('settings.mcp.safe')}
    <a class="text-fg underline underline-offset-4" href={docs('assistants.html')} target="_blank" rel="noreferrer">
      {t('settings.mcp.guide')}
    </a>
  </p>
</ConnectionRow>
