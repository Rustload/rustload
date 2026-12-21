<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import { inputClass } from './styles'

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    value: string
    invalid?: boolean
    mono?: boolean
    input?: HTMLInputElement
  }

  let {
    value = $bindable(),
    input = $bindable(),
    invalid = false,
    mono = false,
    type = 'text',
    class: className = '',
    ...rest
  }: Props = $props()
</script>

<div class="relative {className}">
  <input
    bind:this={input}
    bind:value
    {type}
    aria-invalid={invalid || undefined}
    class="{inputClass} {mono ? 'font-mono text-small' : ''} {invalid ? 'border-bad' : ''}"
    {...rest}
  />
</div>
