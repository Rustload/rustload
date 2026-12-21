<script lang="ts">
  import { untrack } from 'svelte'
  import { inputClass } from './styles'

  /** Edits a string list as one entry per line. */
  type Props = {
    values: string[]
    id?: string
    describedBy?: string
    rows?: number
  }

  let { values = $bindable(), id, describedBy, rows = 4 }: Props = $props()

  let text = $state('')

  function parse(value: string): string[] {
    return value
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
  }

  // Re-sync the text when the list changes from outside.
  $effect.pre(() => {
    const next = values
    untrack(() => {
      if (JSON.stringify(parse(text)) !== JSON.stringify(next)) text = next.join('\n')
    })
  })
</script>

<textarea
  {id}
  {rows}
  spellcheck={false}
  autocomplete="off"
  aria-describedby={describedBy}
  bind:value={text}
  oninput={() => (values = parse(text))}
  class="{inputClass} h-auto resize-y py-2 font-mono text-small leading-relaxed"></textarea>
