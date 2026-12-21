<script lang="ts">
  import { selection } from '$lib/stores/selection.svelte'

  /** Covers a row and selects it. Not a <button>: Firefox does not drag rows from those. */
  let { id, name }: { id: number; name: string } = $props()

  const selected = $derived(selection.has(id))
</script>

<div
  role="button"
  tabindex="0"
  class="absolute inset-0 cursor-default select-none focus-visible:-outline-offset-3"
  aria-pressed={selected}
  aria-label={name}
  onclick={(e) => selection.pick(id, e)}
  onkeydown={(e) => {
    // Space pauses what is selected (see the page): another row is selected first.
    if ((e.key !== 'Enter' && (e.key !== ' ' || selected)) || e.target !== e.currentTarget) return
    e.preventDefault()
    selection.only(id)
  }}
></div>
{#if selected}
  <span class="pointer-events-none absolute inset-y-0 right-0 w-1 bg-fg" aria-hidden="true"></span>
{/if}
