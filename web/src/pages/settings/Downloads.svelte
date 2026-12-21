<script lang="ts">
  import ExtractionPanels from '$lib/components/settings/ExtractionPanels.svelte'
  import SchedulePanels from '$lib/components/settings/SchedulePanels.svelte'
  import Advanced from '$lib/components/ui/Advanced.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import NumberInput from '$lib/components/ui/NumberInput.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import Select from '$lib/components/ui/Select.svelte'
  import SpeedInput from '$lib/components/ui/SpeedInput.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import Toggle from '$lib/components/ui/Toggle.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'

  const d = $derived(settings.draft!.downloads)
  const p = $derived(settings.draft!.postprocess)

  const fileExistsOptions = $derived(
    (['rename', 'overwrite', 'skip'] as const).map((value) => ({
      value,
      label: t(`settings.downloads.fileExistsOptions.${value}`),
    })),
  )
</script>

<Panel title={t('settings.downloads.pace')}>
  <Field label={t('settings.downloads.parallel')}>
    {#snippet children({ id, describedBy })}
      <NumberInput {id} {describedBy} bind:value={d.max_parallel} min={1} max={20} class="max-w-40" />
    {/snippet}
  </Field>
  <Toggle bind:checked={d.speed_limit_enabled} label={t('settings.downloads.speedLimit')} />
  {#if d.speed_limit_enabled}
    <Field label={t('settings.downloads.speedLimitValue')}>
      {#snippet children({ id, describedBy })}
        <SpeedInput {id} {describedBy} bind:kib={d.speed_limit_kib} />
      {/snippet}
    </Field>
  {/if}
  <Toggle
    bind:checked={d.auto_start}
    label={t('settings.downloads.autoStart')}
    hint={t('settings.downloads.autoStartHint')}
  />
  <Field label={t('settings.downloads.fileExists')}>
    {#snippet children({ id })}
      <Select {id} bind:value={d.file_exists} options={fileExistsOptions} class="max-w-sm" />
    {/snippet}
  </Field>
</Panel>

<ExtractionPanels />
<SchedulePanels />

<Advanced>
  <Toggle
    bind:checked={p.verify_checksums}
    label={t('settings.postprocess.verify')}
    hint={t('settings.postprocess.verifyHint')}
  />
  <div class="grid gap-5 sm:grid-cols-2">
    <Field label={t('settings.downloads.connections')} hint={t('settings.downloads.connectionsHint')}>
      {#snippet children({ id, describedBy })}
        <NumberInput {id} {describedBy} bind:value={d.connections} min={1} max={32} class="max-w-40" />
      {/snippet}
    </Field>
    <Field label={t('settings.downloads.minSplit')} hint={t('settings.downloads.minSplitHint')}>
      {#snippet children({ id, describedBy })}
        <NumberInput
          {id}
          {describedBy}
          bind:value={d.min_split_size_mib}
          min={1}
          max={64}
          suffix={t('units.mib')}
          class="max-w-40"
        />
      {/snippet}
    </Field>
    <Field label={t('settings.downloads.retries')} hint={t('settings.downloads.retriesHint')}>
      {#snippet children({ id, describedBy })}
        <NumberInput {id} {describedBy} bind:value={d.max_retries} min={0} max={50} class="max-w-40" />
      {/snippet}
    </Field>
    <Field label={t('settings.downloads.retryDelay')}>
      {#snippet children({ id, describedBy })}
        <NumberInput
          {id}
          {describedBy}
          bind:value={d.retry_delay_secs}
          min={1}
          max={3600}
          suffix={t('settings.downloads.secondsSuffix')}
          class="max-w-40"
        />
      {/snippet}
    </Field>
    <Field label={t('settings.downloads.timeout')}>
      {#snippet children({ id, describedBy })}
        <NumberInput
          {id}
          {describedBy}
          bind:value={d.timeout_secs}
          min={5}
          max={600}
          suffix={t('settings.downloads.secondsSuffix')}
          class="max-w-40"
        />
      {/snippet}
    </Field>
    <Field label={t('settings.downloads.userAgent')}>
      {#snippet children({ id })}
        <TextInput {id} bind:value={d.user_agent} mono spellcheck={false} autocomplete="off" />
      {/snippet}
    </Field>
  </div>
</Advanced>
