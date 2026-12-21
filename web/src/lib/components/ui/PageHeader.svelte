<script lang="ts">
  import type { Snippet } from 'svelte'

  /** The title of a page, and what goes beside it. In small windows the bar above already names it. */
  let { title, children }: { title: string; children: Snippet } = $props()
</script>

<header class="mb-7 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-3">
  <h1 class="text-[1.75rem] leading-tight font-semibold tracking-[-0.02em] max-lg:sr-only">{title}</h1>
  {@render children()}
</header>
