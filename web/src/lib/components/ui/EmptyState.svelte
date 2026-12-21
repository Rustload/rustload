<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'
  import type { Snippet } from 'svelte'

  type Props = {
    icon: LucideIcon
    title: string
    body?: string
    action?: Snippet
  }

  let { icon: Icon, title, body, action }: Props = $props()
</script>

<div class="flex flex-col items-center px-6 py-14 text-center">
  <div class="mb-4 grid size-12 place-items-center rounded-full border border-line text-fg-faint">
    <Icon size={22} strokeWidth={1.75} aria-hidden="true" />
  </div>
  <h2 class="text-base font-semibold heading">{title}</h2>
  {#if body}
    <p class="mt-1.5 max-w-[42ch] text-fg-muted">{body}</p>
  {/if}
  {#if action}
    <div class="mt-5">{@render action()}</div>
  {/if}
</div>
