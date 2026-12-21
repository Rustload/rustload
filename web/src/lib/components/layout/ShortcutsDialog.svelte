<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { isApple } from '$lib/utils/app'
  import Dialog from '../ui/Dialog.svelte'

  const mod = isApple ? '⌘' : 'Ctrl'
  const shortcuts = $derived([
    { keys: [mod, 'V'], label: t('shortcuts.paste') },
    { keys: [mod, 'K'], label: t('shortcuts.field') },
    { keys: ['↑', '↓'], label: t('shortcuts.move') },
    { keys: [t('shortcuts.shift'), t('shortcuts.click')], label: t('shortcuts.range') },
    { keys: [mod, 'A'], label: t('shortcuts.all') },
    { keys: [t('shortcuts.space')], label: t('shortcuts.pause') },
    { keys: [t('shortcuts.del')], label: t('shortcuts.remove') },
    { keys: ['?'], label: t('shortcuts.help') },
  ])
</script>

<Dialog bind:open={ui.shortcutsOpen} title={t('shortcuts.title')} size="sm">
  <ul class="space-y-2.5">
    {#each shortcuts as shortcut, i (i)}
      <li class="flex items-center justify-between gap-4">
        <span>{shortcut.label}</span>
        <span class="flex shrink-0 gap-1">
          {#each shortcut.keys as key, k (k)}
            <kbd class="grid h-6 min-w-6 place-items-center rounded-chip bg-sunken px-1.5 text-small">{key}</kbd>
          {/each}
        </span>
      </li>
    {/each}
  </ul>
</Dialog>
