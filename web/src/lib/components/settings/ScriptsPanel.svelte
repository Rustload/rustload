<script lang="ts">
  import { t, type MessageKey } from '$lib/i18n/index.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { isWindows } from '$lib/utils/app'
  import Advanced from '../ui/Advanced.svelte'
  import Field from '../ui/Field.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import Toggle from '../ui/Toggle.svelte'

  /** What plugins cannot do: run a program, and give numbers to Prometheus. */
  const s = $derived(settings.draft!)

  const metricsUrl = `${window.location.origin}${window.location.pathname}metrics`
  const scrapeConfig = [
    'scrape_configs:',
    '  - job_name: rustload',
    ...(window.location.protocol === 'https:' ? ['    scheme: https'] : []),
    `    metrics_path: ${new URL(metricsUrl).pathname}`,
    '    authorization:',
    '      credentials: <api key>',
    '    static_configs:',
    `      - targets: ['${window.location.host}']`,
  ].join('\n')

  const ENV_VARS: [string, MessageKey][] = [
    ['RUSTLOAD_EVENT', 'settings.integrations.envVars.event'],
    ['RUSTLOAD_PACKAGE_ID', 'settings.integrations.envVars.id'],
    ['RUSTLOAD_PACKAGE_NAME', 'settings.integrations.envVars.name'],
    ['RUSTLOAD_PACKAGE_DIR', 'settings.integrations.envVars.dir'],
    ['RUSTLOAD_PACKAGE_STATUS', 'settings.integrations.envVars.status'],
    ['RUSTLOAD_PACKAGE_SIZE', 'settings.integrations.envVars.size'],
    ['RUSTLOAD_FILES', 'settings.integrations.envVars.files'],
  ]

  const hookPlaceholder = $derived(
    !auth.desktop
      ? t('settings.integrations.hookPlaceholder')
      : isWindows
        ? 'C:\\Scripts\\on-finished.cmd'
        : '~/scripts/on-finished.sh',
  )
</script>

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
