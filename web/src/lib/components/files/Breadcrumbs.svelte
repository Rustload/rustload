<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import type { FileRoot } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { isInside, splitPath } from '$lib/utils/files'

  type Props = { roots: FileRoot[]; path: string | null; onselect: (path: string | null) => void }
  let { roots, path, onselect }: Props = $props()

  /** From the user's folders to the one shown. */
  const steps = $derived.by(() => {
    const list: { name: string; path: string | null }[] = [{ name: t('files.all'), path: null }]
    if (path === null) return list
    const root = roots.filter((r) => isInside(path, r.path)).sort((a, b) => b.path.length - a.path.length)[0]
    if (!root) return list
    const below: typeof list = []
    for (let at = path; at !== root.path && isInside(at, root.path); at = splitPath(at)[0])
      below.unshift({ name: splitPath(at)[1], path: at })
    return [...list, { name: root.name ?? (splitPath(root.path)[1] || root.path), path: root.path }, ...below]
  })
</script>

<nav aria-label={t('files.where')}>
  <ol class="flex flex-wrap items-center gap-x-1 gap-y-0.5">
    {#each steps as step, i (step.path)}
      <li class="flex min-w-0 items-center gap-1">
        {#if i}<ChevronRight size={15} class="shrink-0 text-fg-faint" aria-hidden="true" />{/if}
        {#if i === steps.length - 1}
          <span class="truncate px-1 font-semibold" aria-current="location">{step.name}</span>
        {:else}
          <button
            type="button"
            class="truncate rounded-chip px-1 text-fg-muted hover:bg-sunken hover:text-fg"
            onclick={() => onselect(step.path)}
          >
            {step.name}
          </button>
        {/if}
      </li>
    {/each}
  </ol>
</nav>
