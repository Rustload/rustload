<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '$lib/i18n/index.svelte'
  import Toggle from '../ui/Toggle.svelte'

  /** One service of a list: what it does, its switch, and its settings underneath. */
  type Props = {
    title: string
    description: string
    enabled: boolean
    open: boolean
    /** Whether there is something to set. */
    configurable: boolean
    error?: string | null
    disabled?: boolean
    /** Of the row, to scroll to it. */
    rowId?: string
    children: Snippet
    /** Stays visible under the settings, open or not. */
    footer?: Snippet
  }
  let {
    title,
    description,
    enabled = $bindable(),
    open = $bindable(),
    configurable,
    error,
    disabled,
    rowId,
    children,
    footer,
  }: Props = $props()

  const id = $props.id()
  const shown = $derived(configurable && open)
</script>

<li id={rowId} class="scroll-m-6 px-5 py-4">
  <div class="flex items-start gap-4">
    <div class="min-w-0 flex-1">
      <p class="font-medium">{title}</p>
      <p class="text-small text-fg-muted">{description}</p>
      {#if error}<p class="mt-1 text-small break-words text-bad">{error}</p>{/if}
      {#if configurable}
        <button
          type="button"
          class="mt-1.5 text-small font-semibold underline-offset-4 hover:underline"
          aria-expanded={open}
          aria-controls={shown ? id : undefined}
          onclick={() => (open = !open)}
        >
          {open ? t('common.close') : t('settings.plugins.configure')}
        </button>
      {/if}
    </div>
    <Toggle bind:checked={enabled} ariaLabel={title} {disabled} />
  </div>
  {#if shown}
    <div {id} class="mt-4">{@render children()}</div>
  {/if}
  {@render footer?.()}
</li>
