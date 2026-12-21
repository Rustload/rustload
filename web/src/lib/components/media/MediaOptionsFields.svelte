<script lang="ts">
  import type { MediaOptions } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import Toggle from '../ui/Toggle.svelte'
  import ContainerField from './ContainerField.svelte'
  import { qualityOptions } from './quality'

  /**
   * Quality and extras for media sites (yt-dlp). `defaults` leaves the rarer choices to the page of the
   * settings; `quality` is false where the quality is chosen elsewhere.
   */
  type Props = { options: MediaOptions; defaults?: boolean; quality?: boolean }
  let { options = $bindable(), defaults = false, quality = true }: Props = $props()

  const audioOptions = $derived(
    (['best', 'm4a', 'mp3', 'opus', 'flac'] as const).map((value) => ({
      value,
      label: value === 'best' ? t('media.audioBest') : value.toUpperCase(),
    })),
  )
</script>

<!-- Stacked in narrow places; two by two across a wide one. -->
<div class="@container">
  <div class="grid gap-x-8 gap-y-4 @2xl:grid-cols-2">
    {#if quality}
      <Field label={t('media.qualityLabel')}>
        {#snippet children({ id })}
          <Select {id} bind:value={options.quality} options={qualityOptions()} />
        {/snippet}
      </Field>
    {/if}

    {#if options.quality === 'audio'}
      <Field label={t('media.audioFormat')}>
        {#snippet children({ id })}
          <Select {id} bind:value={options.audio_format} options={audioOptions} />
        {/snippet}
      </Field>
    {:else if !defaults}
      <ContainerField bind:value={options.container} />
    {/if}

    <div class="space-y-3.5 self-start">
      <Toggle bind:checked={options.subtitles} label={t('media.subtitles')} />
      {#if options.subtitles}
        <Field label={t('media.subtitleLangs')} hint={t('media.subtitleLangsHint')}>
          {#snippet children({ id, describedBy })}
            <TextInput {id} aria-describedby={describedBy} bind:value={options.subtitle_langs} spellcheck={false} />
          {/snippet}
        </Field>
      {/if}
    </div>

    <div>
      <p class="mb-1.5 font-medium">{t('media.sponsorblock')}</p>
      <Segmented
        label={t('media.sponsorblock')}
        bind:value={options.sponsorblock}
        options={[
          { value: 'off', label: t('media.sponsorOff') },
          { value: 'mark', label: t('media.sponsorMark') },
          { value: 'remove', label: t('media.sponsorRemove') },
        ]}
      />
      <p class="mt-1.5 text-small text-fg-muted">{t('media.sponsorblockHint')}</p>
    </div>
  </div>
</div>
