<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    title?: string
    description?: string
    actions?: Snippet
    children: Snippet
    /** Removes the inner padding, for lists that draw their own rows. */
    flush?: boolean
  }

  let { title, description, actions, children, flush = false }: Props = $props()
</script>

<section>
  {#if title || description || actions}
    <header class="mb-3 flex flex-wrap items-end justify-between gap-x-4 gap-y-3">
      <div class="min-w-0 flex-1 basis-64">
        {#if title}<h2 class="text-lg leading-snug font-semibold tracking-[-0.012em]">{title}</h2>{/if}
        {#if description}<p class="mt-0.5 max-w-[62ch] text-fg-muted">{description}</p>{/if}
      </div>
      {#if actions}<div class="flex items-center gap-2">{@render actions()}</div>{/if}
    </header>
  {/if}
  <div class="rounded-panel bg-panel {flush ? 'overflow-hidden' : 'space-y-5 px-5 py-5'}">
    {@render children()}
  </div>
</section>
