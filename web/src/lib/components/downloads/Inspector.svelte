<script lang="ts">
  import { selection } from '$lib/stores/selection.svelte'
  import SelectedMany from './SelectedMany.svelte'
  import SelectedPackage from './SelectedPackage.svelte'

  /** Everything about what is selected, and everything that can be done with it. */
  const packages = $derived(selection.packages)
</script>

{#if packages.length === 1}
  {#key packages[0].id}
    <SelectedPackage pkg={packages[0]} />
  {/key}
{:else if packages.length > 1}
  <SelectedMany {packages} />
{/if}
