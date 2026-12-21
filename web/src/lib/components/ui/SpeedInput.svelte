<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import NumberInput from './NumberInput.svelte'

  /** A speed kept in KiB/s by the server, typed in MiB/s like everywhere else on screen. */
  let { kib = $bindable(), id, describedBy }: { kib: number; id?: string; describedBy?: string } = $props()
</script>

<NumberInput
  {id}
  {describedBy}
  bind:value={() => Math.round((kib / 1024) * 100) / 100, (mib) => (kib = Math.round(mib * 1024))}
  min={0.1}
  step={1}
  suffix={t('units.perSecond', { value: t('units.mib') })}
  class="max-w-40"
/>
