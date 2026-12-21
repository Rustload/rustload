<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import { api } from '$lib/api'
  import Button from '$lib/components/ui/Button.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import LinesInput from '$lib/components/ui/LinesInput.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import Toggle from '$lib/components/ui/Toggle.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { toasts } from '$lib/stores/toasts.svelte'

  const p = $derived(settings.draft!.postprocess)
  const extractor = $derived(system.info?.extractor ?? null)
  let installing = $state(false)

  async function install() {
    installing = true
    try {
      system.info = await api.system.installExtractor()
      toasts.success(t('settings.postprocess.extractorInstalled'))
    } catch (err) {
      toasts.error(err)
    } finally {
      installing = false
    }
  }
</script>

<Panel title={t('settings.postprocess.title')}>
  <Toggle
    bind:checked={p.extract}
    label={t('settings.postprocess.extract')}
    hint={t('settings.postprocess.extractHint')}
  />
  <Toggle bind:checked={p.delete_archives} label={t('settings.postprocess.deleteArchives')} disabled={!p.extract} />
  {#if system.info && !extractor}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-control bg-warn-wash px-4 py-3">
      <div class="min-w-0 flex-1 basis-64">
        <p class="font-medium text-warn">{t('settings.postprocess.extractorMissing')}</p>
        <p class="text-small text-fg-muted">
          {system.info.extractor_installable
            ? t('settings.postprocess.extractorInstallHint')
            : t('settings.postprocess.extractorSystemHint')}
        </p>
      </div>
      {#if system.info.extractor_installable}
        <Button icon={Download} loading={installing || system.info.installing_extractor} onclick={install}>
          {t('settings.media.install')}
        </Button>
      {/if}
    </div>
  {/if}
  <Field label={t('settings.postprocess.passwords')} hint={t('settings.postprocess.passwordsHint')}>
    {#snippet children({ id, describedBy })}
      <LinesInput {id} {describedBy} bind:values={p.passwords} rows={3} />
    {/snippet}
  </Field>
</Panel>
