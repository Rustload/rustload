<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import { splitName } from '$lib/utils/files'

  type Props = {
    name: string
    /** A folder has no extension to keep. */
    folder?: boolean
    label?: string
    onsave: (name: string) => void
    /** Left without a change, or with Escape. */
    oncancel: () => void
  }

  /** Edits a name where it stands: Enter or leaving saves, Escape gives up. The extension stays. */
  let { name, folder = false, label, onsave, oncancel }: Props = $props()

  // svelte-ignore state_referenced_locally
  const [stem, suffix] = folder ? [name, ''] : splitName(name)
  let value = $state(stem)
  let done = false

  function finish(save: boolean) {
    if (done) return
    done = true
    const next = value.trim()
    if (save && next && next !== stem) onsave(next + suffix)
    else oncancel()
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') finish(true)
    else if (event.key === 'Escape') finish(false)
    else return
    event.preventDefault()
    event.stopPropagation()
  }
</script>

<span class="flex min-w-0 flex-1 items-center gap-1">
  <input
    bind:value
    {onkeydown}
    onblur={() => finish(true)}
    aria-label={label ?? t('files.newName')}
    spellcheck={false}
    autocomplete="off"
    maxlength={230}
    class="h-8 min-w-0 flex-1 rounded-control border border-line bg-bg px-2 text-base text-fg outline-none focus:border-info"
    {@attach (input) => {
      input.focus()
      input.select()
    }}
  />
  {#if suffix}<span class="shrink-0 text-fg-muted">{suffix}</span>{/if}
</span>
