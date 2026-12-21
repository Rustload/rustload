<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, aside, children }: { title: string; aside?: string; children?: Snippet } = $props()
</script>

<div class="flex items-baseline gap-2.5 px-4 pt-8 pb-2 sm:px-7">
  <h2 class="text-lg leading-snug font-semibold heading">{title}</h2>
  {#if aside}<span class="text-fg-muted">{aside}</span>{/if}
  {#if children}<div class="ml-auto">{@render children()}</div>{/if}
</div>
