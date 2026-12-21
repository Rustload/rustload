<script lang="ts">
  import type { Snippet } from 'svelte'
  import ServiceRow from './ServiceRow.svelte'

  /** A connection kept in the settings: turned on, it shows what is left to fill in. */
  type Props = { title: string; description: string; enabled: boolean; children: Snippet }
  let { title, description, enabled = $bindable(), children: fields }: Props = $props()

  let open = $state(false)
</script>

<ServiceRow
  {title}
  {description}
  bind:enabled={() => enabled, (on) => (enabled = open = on)}
  bind:open
  configurable={enabled}
>
  <div class="space-y-4">{@render fields()}</div>
</ServiceRow>
