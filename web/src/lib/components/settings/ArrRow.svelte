<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import { t } from '$lib/i18n/index.svelte'
  import { docs } from '$lib/config'
  import { settings } from '$lib/stores/settings.svelte'
  import { copy } from '$lib/actions'
  import Button from '../ui/Button.svelte'
  import ConnectionRow from './ConnectionRow.svelte'

  /** Sonarr and Radarr send their downloads here, as they would to qBittorrent. */
  const arr = $derived(settings.draft!.integrations.arr)
  const { hostname, port, protocol } = window.location
  const apiKey = $derived(settings.current?.integrations.api_key ?? '')
  const fields: [string, string][] = $derived([
    ['Host', hostname],
    ['Port', port || (protocol === 'https:' ? '443' : '80')],
    ['Username', 'rustload'],
    ['Password', t('settings.arr.password')],
  ])
</script>

<ConnectionRow title={t('settings.arr.title')} description={t('settings.arr.intro')} bind:enabled={arr.enabled}>
  <p>{t('settings.arr.how')}</p>
  <dl class="grid grid-cols-[6rem_1fr] gap-y-1.5">
    {#each fields as [name, value] (name)}
      <dt class="text-fg-muted">{name}</dt>
      <dd class="break-all">{value}</dd>
    {/each}
    <dt class="text-fg-muted">Category</dt>
    <dd>tv-sonarr, radarr…</dd>
  </dl>
  <Button size="sm" icon={Copy} onclick={() => copy(apiKey)} disabled={!apiKey}>{t('settings.arr.copyKey')}</Button>
  <p class="text-small text-fg-muted">
    {t('settings.arr.paths')}
    <a class="text-fg underline underline-offset-4" href={docs('sonarr-radarr.html')} target="_blank" rel="noreferrer">
      {t('settings.arr.guide')}
    </a>
  </p>
</ConnectionRow>
