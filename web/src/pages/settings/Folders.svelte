<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down'
  import ArrowUp from '@lucide/svelte/icons/arrow-up'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Plus from '@lucide/svelte/icons/plus'
  import Star from '@lucide/svelte/icons/star'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert'
  import { api, type Category } from '$lib/api'
  import CategoryDialog from '$lib/components/settings/CategoryDialog.svelte'
  import Badge from '$lib/components/ui/Badge.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import Menu from '$lib/components/ui/Menu.svelte'
  import NumberInput from '$lib/components/ui/NumberInput.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import Toggle from '$lib/components/ui/Toggle.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { categories } from '$lib/stores/catalog.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { runWithToast } from '$lib/stores/toasts.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { contentOf, ruleToWords } from '$lib/utils/folders'
  import { formatBytes } from '$lib/utils/format'

  const storage = $derived(settings.draft!.storage)

  // Where a name typed in the test field would go, asked again when the folders change.
  let sample = $state('')
  let placed = $state<string | null>(null)
  $effect(() => {
    const name = sample.trim()
    void categories.list
    if (!name) return
    const timer = setTimeout(() => {
      api.categories
        .preview(name)
        .then(({ path }) => (placed = path))
        .catch(() => (placed = null))
    }, 200)
    return () => clearTimeout(timer)
  })

  let editing = $state<Category | null>(null)
  let dialogOpen = $state(false)

  function open(category: Category | null) {
    editing = category
    dialogOpen = true
  }

  function makeDefault(category: Category) {
    runWithToast(() =>
      categories.save(category.id, {
        name: category.name,
        path: category.path,
        extensions: category.extensions,
        pattern: category.pattern,
        kind: category.kind,
        layout: category.layout,
        is_default: true,
      }),
    )
  }

  async function remove(category: Category) {
    const { confirmed } = await ui.confirm({
      title: t('settings.folders.deleteTitle', { name: category.name }),
      body: t('settings.folders.deleteBody'),
      confirmLabel: t('common.delete'),
      danger: true,
    })
    if (confirmed) runWithToast(() => categories.remove(category.id))
  }
</script>

<Panel
  title={t('settings.folders.root')}
  description={auth.desktop ? t('settings.folders.rootHintApp') : t('settings.folders.rootHint')}
>
  <p class="rounded-control bg-sunken px-3 py-2 font-mono text-small break-all">{categories.root || '—'}</p>
  <Toggle
    bind:checked={storage.create_subfolder}
    label={t('settings.folders.subfolder')}
    hint={t('settings.folders.subfolderHint')}
  />
</Panel>

<Panel title={t('settings.folders.categories')} description={t('settings.folders.categoriesHint')} flush>
  {#snippet actions()}
    <Button size="sm" icon={Plus} onclick={() => open(null)}>{t('settings.folders.add')}</Button>
  {/snippet}
  <ul class="divide-y divide-line">
    {#each categories.list as category, i (category.id)}
      {const content = $derived(contentOf(category))}
      {const words = $derived(ruleToWords(category.pattern))}
      <li class="flex items-center gap-3 py-3 pr-3 pl-5">
        <div class="min-w-0 flex-1">
          <p class="flex items-center gap-2 font-medium">
            {category.name}
            {#if category.is_default}
              <Badge tone="muted" icon={Star} label={t('settings.folders.default')} />
            {/if}
          </p>
          <p class="mt-0.5 truncate font-mono text-xs text-fg-muted" title={category.resolved_path}>
            {category.resolved_path}
          </p>
          {#if category.missing}
            <p class="mt-1 flex items-start gap-1.5 text-small text-warn">
              <TriangleAlert size={14} class="mt-0.5 shrink-0" aria-hidden="true" />
              {auth.desktop ? t('settings.folders.missingApp') : t('settings.folders.missing')}
            </p>
          {/if}
          <p class="mt-1.5 flex flex-wrap gap-1">
            {#if content !== 'none' && content !== 'words' && content !== 'custom'}
              <span class="rounded-chip bg-sunken px-1.5 text-xs text-fg">
                {t(`settings.folders.contents.${content}`)}
              </span>
            {/if}
            {#if words}
              {#each words as word (word)}
                <span class="rounded-chip bg-sunken px-1.5 text-xs text-fg-muted">{word}</span>
              {/each}
            {:else if category.pattern}
              <span class="rounded-chip bg-sunken px-1.5 text-xs text-fg-muted">
                {t('settings.folders.ruleChip')}
                <span class="font-mono text-fg">{category.pattern}</span>
              </span>
            {/if}
            {#if content === 'custom' || category.kind}
              {#each category.extensions.slice(0, 10) as ext (ext)}
                <span class="rounded-chip bg-sunken px-1.5 text-xs text-fg-muted">{ext}</span>
              {/each}
              {#if category.extensions.length > 10}
                <span class="px-1 text-xs text-fg-faint">+{category.extensions.length - 10}</span>
              {/if}
            {/if}
            {#if content === 'none'}
              <span class="text-xs text-fg-faint">
                {category.is_default ? t('settings.folders.catchAll') : t('settings.folders.manualOnly')}
              </span>
            {/if}
          </p>
        </div>
        <Menu
          items={[
            { label: t('common.edit'), icon: Pencil, onselect: () => open(category) },
            {
              label: t('settings.folders.makeDefault'),
              icon: Star,
              disabled: category.is_default,
              onselect: () => makeDefault(category),
            },
            {
              label: t('settings.moveUp'),
              icon: ArrowUp,
              disabled: i === 0,
              onselect: () => runWithToast(() => categories.move(i, -1)),
            },
            {
              label: t('settings.moveDown'),
              icon: ArrowDown,
              disabled: i === categories.list.length - 1,
              onselect: () => runWithToast(() => categories.move(i, 1)),
            },
            'separator',
            {
              label: t('common.delete'),
              icon: Trash2,
              danger: true,
              disabled: category.is_default,
              onselect: () => remove(category),
            },
          ]}
        />
      </li>
    {/each}
  </ul>
  <div class="border-t border-line px-5 py-4">
    <TextInput
      bind:value={sample}
      placeholder={t('settings.folders.tryPlaceholder')}
      aria-label={t('settings.folders.try')}
    />
    {#if sample.trim() && placed}
      <p class="mt-2 text-small break-all">→ {placed}</p>
    {:else}
      <p class="mt-2 text-small text-fg-muted">{t('settings.folders.try')}</p>
    {/if}
  </div>
</Panel>

<CategoryDialog category={editing} bind:open={dialogOpen} />

<Panel title={t('settings.folders.guard')} description={t('settings.folders.guardHint')}>
  <Field
    label={t('settings.folders.minFree')}
    hint={status.diskFree !== null
      ? t('settings.folders.freeNow', { free: formatBytes(status.diskFree) })
      : t('settings.folders.minFreeOff')}
  >
    {#snippet children({ id, describedBy })}
      <NumberInput
        {id}
        {describedBy}
        bind:value={() => storage.min_free_mib / 1024, (gib) => (storage.min_free_mib = Math.round(gib * 1024))}
        min={0}
        step={0.5}
        suffix={t('units.gib')}
        class="max-w-48"
      />
    {/snippet}
  </Field>
</Panel>
