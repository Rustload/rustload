<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'
  import { toneText, toneWash, type Tone } from '$lib/utils/status'

  type Props = { label: string; tone: Tone; icon?: LucideIcon }
  let { label, tone, icon: Icon }: Props = $props()
</script>

<span
  class="inline-flex h-5 max-w-full shrink-0 items-center gap-1.5 rounded-full px-2 text-xs font-medium whitespace-nowrap
    {toneWash[tone]} {toneText[tone]}"
>
  {#if Icon}<Icon size={12} strokeWidth={2.25} aria-hidden="true" />{/if}
  <span class="truncate">{label}</span>
</span>
