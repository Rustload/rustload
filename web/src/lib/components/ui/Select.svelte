<script lang="ts" generics="T">
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import { inputClass } from './styles'

  type Option = { value: T; label: string }

  type Props = {
    value: T
    options: Option[]
    id?: string
    ariaLabel?: string
    onchange?: (value: T) => void
    class?: string
  }

  let { value = $bindable(), options, id, ariaLabel, onchange, class: className = '' }: Props = $props()
</script>

<div class="relative {className}">
  <select
    {id}
    aria-label={ariaLabel}
    bind:value
    onchange={() => onchange?.(value)}
    class="{inputClass} cursor-pointer appearance-none pr-9 text-ellipsis"
  >
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
  <ChevronDown
    size={16}
    class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-fg-faint"
    aria-hidden="true"
  />
</div>
