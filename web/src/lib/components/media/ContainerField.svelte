<script lang="ts">
  import type { MediaOptions } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import Segmented from '../ui/Segmented.svelte'

  let { value = $bindable() }: { value: MediaOptions['container'] } = $props()
</script>

<div>
  <p class="mb-1.5 font-medium">{t('media.container')}</p>
  <Segmented
    label={t('media.container')}
    bind:value
    options={[
      { value: 'auto', label: t('media.containerAuto') },
      { value: 'mp4', label: 'MP4' },
      { value: 'mkv', label: 'MKV' },
    ]}
  />
</div>
