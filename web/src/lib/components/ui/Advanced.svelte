<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import type { Snippet } from 'svelte'
  import { t } from '$lib/i18n/index.svelte'

  /** Settings most people never need, folded away. */
  let { title, children }: { title?: string; children: Snippet } = $props()
</script>

<details class="group @4xl:ml-[20rem]">
  <summary class="flex cursor-pointer list-none items-center gap-2 text-lg font-semibold heading">
    <ChevronRight size={18} class="transition-transform duration-150 group-open:rotate-90" aria-hidden="true" />
    {title ?? t('settings.advanced')}
  </summary>
  <div class="mt-3 space-y-5 rounded-panel bg-panel px-5 py-5">{@render children()}</div>
</details>
