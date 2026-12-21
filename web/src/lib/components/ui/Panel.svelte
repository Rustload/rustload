<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    title: string
    description?: string
    actions?: Snippet
    children: Snippet
    /** Removes the inner padding, for lists that draw their own rows. */
    flush?: boolean
  }

  let { title, description, actions, children, flush = false }: Props = $props()
</script>

<!-- What the group is, then its settings: beside it when there is room, under it otherwise. -->
<section class="@4xl:grid @4xl:grid-cols-[17rem_minmax(0,1fr)] @4xl:items-start @4xl:gap-x-12">
  <header class="mb-3 flex flex-wrap items-end justify-between gap-x-4 gap-y-3 @4xl:mb-0 @4xl:block">
    <div class="min-w-0 flex-1 basis-64">
      <h2 class="text-lg leading-snug font-semibold heading">{title}</h2>
      {#if description}<p class="mt-1 max-w-[62ch] text-fg-muted">{description}</p>{/if}
    </div>
    {#if actions}<div class="flex items-center gap-2 @4xl:mt-4">{@render actions()}</div>{/if}
  </header>
  <div class="min-w-0 rounded-panel bg-panel {flush ? 'overflow-hidden' : 'space-y-5 px-5 py-5'}">
    {@render children()}
  </div>
</section>
