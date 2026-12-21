<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import Eye from '@lucide/svelte/icons/eye'
  import EyeOff from '@lucide/svelte/icons/eye-off'
  import RefreshCw from '@lucide/svelte/icons/refresh-cw'
  import { api } from '$lib/api'
  import NotificationsPanel from '$lib/components/settings/NotificationsPanel.svelte'
  import ArrRow from '$lib/components/settings/ArrRow.svelte'
  import BrowserPanel from '$lib/components/settings/BrowserPanel.svelte'
  import ConnectionRow from '$lib/components/settings/ConnectionRow.svelte'
  import TelegramRow from '$lib/components/settings/TelegramRow.svelte'
  import Advanced from '$lib/components/ui/Advanced.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import IconButton from '$lib/components/ui/IconButton.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import Select from '$lib/components/ui/Select.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import Toggle from '$lib/components/ui/Toggle.svelte'
  import { t, type MessageKey } from '$lib/i18n/index.svelte'
  import { isWindows } from '$lib/utils/app'
  import { auth } from '$lib/stores/auth.svelte'
  import { categories } from '$lib/stores/catalog.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { toasts } from '$lib/stores/toasts.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { copy } from '$lib/actions'

  const s = $derived(settings.draft!)
  const apiKey = $derived(settings.current?.integrations.api_key ?? '')

  let revealed = $state(false)
  let regenerating = $state(false)

  const metricsUrl = `${window.location.origin}${window.location.pathname}metrics`
  const scrapeConfig = $derived(
    [
      'scrape_configs:',
      '  - job_name: rustload',
      ...(window.location.protocol === 'https:' ? ['    scheme: https'] : []),
      `    metrics_path: ${new URL(metricsUrl).pathname}`,
      '    authorization:',
      `      credentials: ${revealed ? apiKey : '<api key>'}`,
      '    static_configs:',
      `      - targets: ['${window.location.host}']`,
    ].join('\n'),
  )

  const ENV_VARS: [string, MessageKey][] = [
    ['RUSTLOAD_EVENT', 'settings.integrations.envVars.event'],
    ['RUSTLOAD_PACKAGE_ID', 'settings.integrations.envVars.id'],
    ['RUSTLOAD_PACKAGE_NAME', 'settings.integrations.envVars.name'],
    ['RUSTLOAD_PACKAGE_DIR', 'settings.integrations.envVars.dir'],
    ['RUSTLOAD_PACKAGE_STATUS', 'settings.integrations.envVars.status'],
    ['RUSTLOAD_PACKAGE_SIZE', 'settings.integrations.envVars.size'],
    ['RUSTLOAD_FILES', 'settings.integrations.envVars.files'],
  ]

  async function regenerate() {
    const { confirmed } = await ui.confirm({
      title: t('settings.integrations.regenerateTitle'),
      body: t('settings.integrations.regenerateBody'),
      confirmLabel: t('settings.integrations.regenerate'),
      danger: true,
    })
    if (!confirmed) return
    regenerating = true
    try {
      const { api_key } = await api.settings.regenerateApiKey()
      settings.setApiKey(api_key)
      revealed = true
      toasts.success(t('settings.integrations.regenerated'))
    } catch (err) {
      toasts.error(err)
    } finally {
      regenerating = false
    }
  }

  const hookPlaceholder = $derived(
    !auth.desktop
      ? t('settings.integrations.hookPlaceholder')
      : isWindows
        ? 'C:\\Scripts\\on-finished.cmd'
        : '~/scripts/on-finished.sh',
  )
</script>

<BrowserPanel />

<Panel title={t('settings.integrations.sources')} flush>
  <ul class="divide-y divide-line">
    <ArrRow />
    <TelegramRow />
    <ConnectionRow
      title={t('settings.integrations.watch')}
      description={t('settings.integrations.watchHint')}
      bind:enabled={s.watch.enabled}
    >
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label={t('settings.integrations.watchDir')}>
          {#snippet children({ id })}
            <TextInput {id} bind:value={s.watch.dir} mono spellcheck={false} autocomplete="off" />
          {/snippet}
        </Field>
        <Field label={t('settings.integrations.watchCategory')}>
          {#snippet children({ id })}
            <Select {id} bind:value={s.watch.category_id} options={categories.options} />
          {/snippet}
        </Field>
      </div>
      <p class="text-small text-fg-muted">{t('settings.integrations.watchTxtHint')}</p>
    </ConnectionRow>
    <ConnectionRow
      title={t('settings.integrations.clicknload')}
      description={auth.desktop
        ? t('settings.integrations.clicknloadHintApp')
        : t('settings.integrations.clicknloadHint')}
      bind:enabled={s.clicknload.enabled}
    >
      <Toggle bind:checked={s.clicknload.paused} label={t('settings.integrations.clicknloadPaused')} />
    </ConnectionRow>
  </ul>
</Panel>

<NotificationsPanel />

<Panel title={t('settings.integrations.apiKey')} description={t('settings.integrations.apiKeyHint')}>
  <div class="flex flex-wrap items-center gap-2">
    <code
      class="min-w-0 flex-1 truncate rounded-control border border-line bg-sunken px-3 py-2 font-mono text-small select-all"
    >
      {revealed ? apiKey : '•'.repeat(Math.min(32, apiKey.length || 32))}
    </code>
    <IconButton
      icon={revealed ? EyeOff : Eye}
      label={revealed ? t('common.hide') : t('common.show')}
      variant="secondary"
      onclick={() => (revealed = !revealed)}
    />
    <IconButton
      icon={Copy}
      label={t('common.copy')}
      variant="secondary"
      onclick={() => copy(apiKey)}
      disabled={!apiKey}
    />
  </div>
  <Button icon={RefreshCw} loading={regenerating} onclick={regenerate}>{t('settings.integrations.regenerate')}</Button>
</Panel>

<Advanced title={t('settings.integrations.advanced')}>
  <Field label={t('settings.integrations.hookFinished')}>
    {#snippet children({ id })}
      <TextInput
        {id}
        bind:value={s.hooks.package_finished}
        mono
        spellcheck={false}
        autocomplete="off"
        placeholder={hookPlaceholder}
      />
    {/snippet}
  </Field>
  <Field label={t('settings.integrations.hookFailed')}>
    {#snippet children({ id })}
      <TextInput {id} bind:value={s.hooks.package_failed} mono spellcheck={false} autocomplete="off" />
    {/snippet}
  </Field>
  <div>
    <p class="text-small text-fg-muted">
      {auth.desktop
        ? t('settings.integrations.hooksHintApp', { shell: isWindows ? 'cmd' : 'sh' })
        : t('settings.integrations.hooksHint')}
    </p>
    <dl class="mt-2 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-small">
      {#each ENV_VARS as [name, description] (name)}
        <dt class="font-mono text-xs leading-5">{name}</dt>
        <dd class="text-fg-muted">{t(description)}</dd>
      {/each}
    </dl>
  </div>
  <!-- Prometheus scrapes servers; the app only answers on its own computer. -->
  {#if !auth.desktop}
    <div class="space-y-5 pt-2">
      <Toggle
        bind:checked={s.integrations.metrics}
        label={t('settings.metrics.enabled')}
        hint={t('settings.metrics.intro')}
      />
      {#if s.integrations.metrics}
        <p class="text-small text-fg-muted">{t('settings.metrics.auth')}</p>
        <pre
          class="overflow-x-auto rounded-control border border-line bg-sunken px-3 py-2.5 font-mono text-xs leading-relaxed">{scrapeConfig}</pre>
      {/if}
    </div>
  {/if}
</Advanced>
