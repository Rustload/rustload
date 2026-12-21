<script lang="ts">
  type Props = {
    checked: boolean
    label: string
    onchange?: (checked: boolean) => void
    class?: string
  }

  let { checked = $bindable(), label, onchange, class: className = '' }: Props = $props()
</script>

<label class="inline-flex cursor-pointer items-center gap-2.5 text-sm {className}">
  <input
    type="checkbox"
    bind:checked
    onchange={() => onchange?.(checked)}
    class="size-4 shrink-0 rounded-chip accent-[var(--fg)]"
  />
  <span>{label}</span>
</label>
