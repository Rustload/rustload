<script lang="ts">
  import { untrack } from 'svelte'
  import { ApiError, type Category, type CategoryKind } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { categories } from '$lib/stores/catalog.svelte'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import TagInput from '../ui/TagInput.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import Toggle from '../ui/Toggle.svelte'

  /** `category` null creates a new one. */
  let { category, open = $bindable() }: { category: Category | null; open: boolean } = $props()

  let name = $state('')
  let path = $state('')
  let extensions = $state<string[]>([])
  let pattern = $state('')
  let kind = $state<CategoryKind>('')
  let layout = $state('')
  let isDefault = $state(false)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let patternError = $state<string | null>(null)

  $effect(() => {
    if (!open) return
    untrack(() => {
      name = category?.name ?? ''
      path = category?.path ?? ''
      extensions = [...(category?.extensions ?? [])]
      pattern = category?.pattern ?? ''
      kind = category?.kind ?? ''
      layout = category?.layout ?? ''
      isDefault = category?.is_default ?? false
      error = null
      patternError = null
    })
  })

  /** The server is on Windows when its download root has a drive or is a network share. */
  const windows = $derived(/^[a-z]:[\\/]|^\\\\/i.test(categories.root))

  /** As the server decides: on Windows only a drive or a network share (`D:\Films`, `\\nas\films`)
   *  is absolute, and `/series` stays below the download root; elsewhere, a leading `/`. */
  function isAbsolute(p: string): boolean {
    return windows ? /^[a-z]:[\\/]|^\\\\/i.test(p) : p.startsWith('/')
  }

  const resolved = $derived.by(() => {
    const p = path.trim()
    if (isAbsolute(p)) return p
    const root = categories.root.replace(/[\\/]+$/, '')
    return p ? `${root}${windows ? '\\' : '/'}${p.replace(/^[\\/]+/, '')}` : root
  })

  /** What Jellyfin, Plex and Kodi expect to find. */
  const LAYOUTS: Record<CategoryKind, string> = {
    '': '',
    series: '{title}/Season {season}',
    movies: '{title} ({year})',
  }
  const SAMPLES = {
    series: { name: 'Severance.S02E03.1080p.WEB.mkv', title: 'Severance', year: '2022', season: '02' },
    movies: { name: 'Heat.1995.1080p.BluRay.mkv', title: 'Heat', year: '1995', season: '' },
  }

  function setKind(next: CategoryKind) {
    // A layout written by hand stays.
    if (!layout.trim() || Object.values(LAYOUTS).includes(layout)) layout = LAYOUTS[next]
    kind = next
  }

  const example = $derived.by(() => {
    if (!kind) return null
    const sample = SAMPLES[kind]
    const sub = layout.trim().replace(/\{(title|year|season|name)\}/g, (_, key: keyof typeof sample) => sample[key])
    return { name: sample.name, path: sub ? `${resolved}${windows ? '\\' : '/'}${sub}` : resolved }
  })

  function normalizeExtension(raw: string): string | null {
    const ext = raw.trim().toLowerCase().replace(/^\.+/, '')
    return /^[a-z0-9]{1,10}$/.test(ext) ? ext : null
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    if (!name.trim()) return
    saving = true
    error = null
    patternError = null
    try {
      await categories.save(category?.id ?? null, {
        name: name.trim(),
        path: path.trim(),
        extensions,
        pattern: pattern.trim(),
        kind,
        layout: layout.trim(),
        is_default: isDefault,
      })
      open = false
    } catch (err) {
      if (err instanceof ApiError && err.code === 'INVALID_PATTERN') {
        patternError = t('settings.folders.ruleInvalid', { reason: err.message.replace(/^invalid rule: /, '') })
      } else {
        error = errorMessage(err)
      }
    } finally {
      saving = false
    }
  }

  // The app has no volumes to mount: any existing folder of this computer will do.
  const pathHint = $derived(
    auth.desktop
      ? t('settings.folders.pathHintApp', {
          example: categories.root.includes('\\')
            ? 'D:\\Films'
            : categories.root.startsWith('/Users/')
              ? '/Volumes/Media/Films'
              : '/mnt/media/films',
        })
      : t('settings.folders.pathHint'),
  )
</script>

<Dialog bind:open title={category ? t('settings.folders.edit') : t('settings.folders.add')} initialFocus="input">
  <form id="category-form" class="space-y-4" onsubmit={save}>
    <Field label={t('settings.folders.name')}>
      {#snippet children({ id })}
        <TextInput {id} bind:value={name} required maxlength={60} />
      {/snippet}
    </Field>
    <Field label={t('settings.folders.path')} hint={pathHint}>
      {#snippet children({ id, describedBy })}
        <TextInput {id} bind:value={path} mono spellcheck={false} autocomplete="off" aria-describedby={describedBy} />
        <p class="mt-1.5 truncate font-mono text-xs text-fg-faint" title={resolved}>
          {t('settings.folders.resolved', { path: resolved })}
        </p>
      {/snippet}
    </Field>
    <div>
      <p class="mb-1.5 font-medium">{t('settings.folders.automatic')}</p>
      <Segmented
        value={kind}
        onchange={setKind}
        label={t('settings.folders.automatic')}
        options={[
          { value: '', label: t('settings.folders.kinds.any') },
          { value: 'series', label: t('settings.folders.kinds.series') },
          { value: 'movies', label: t('settings.folders.kinds.movies') },
        ]}
      />
      {#if example}
        <p class="mt-2.5 text-small break-all text-fg-muted">
          {example.name}<br />
          <span class="text-fg">→ {example.path}</span>
        </p>
      {:else}
        <p class="mt-2 text-small text-fg-muted">{t('settings.folders.automaticHint')}</p>
      {/if}
    </div>
    <details open={!!category && (!!category.pattern || category.extensions.length > 0)}>
      <summary class="cursor-pointer text-fg-muted hover:text-fg">{t('settings.folders.finer')}</summary>
      <div class="space-y-4 pt-4">
        <Field label={t('settings.folders.rule')} hint={t('settings.folders.ruleHint')} error={patternError} optional>
          {#snippet children({ id, describedBy, invalid })}
            <TextInput
              {id}
              bind:value={pattern}
              {invalid}
              mono
              spellcheck={false}
              autocomplete="off"
              maxlength={500}
              placeholder={t('settings.folders.rulePlaceholder')}
              aria-describedby={describedBy}
              oninput={() => (patternError = null)}
            />
          {/snippet}
        </Field>
        <Field label={t('settings.folders.extensions')} hint={t('settings.folders.extensionsHint')} optional>
          {#snippet children({ id, describedBy })}
            <TagInput
              {id}
              {describedBy}
              bind:values={extensions}
              normalize={normalizeExtension}
              placeholder={t('settings.folders.extensionsPlaceholder')}
            />
          {/snippet}
        </Field>
        <Field label={t('settings.folders.layout')} hint={t('settings.folders.layoutHint')} optional>
          {#snippet children({ id, describedBy })}
            <TextInput
              {id}
              bind:value={layout}
              mono
              spellcheck={false}
              autocomplete="off"
              maxlength={200}
              placeholder={LAYOUTS.series}
              aria-describedby={describedBy}
            />
          {/snippet}
        </Field>
      </div>
    </details>
    <Toggle
      bind:checked={isDefault}
      label={t('settings.folders.default')}
      hint={t('settings.folders.defaultHint')}
      disabled={category?.is_default}
    />
    {#if error}
      <Alert>{error}</Alert>
    {/if}
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button type="submit" form="category-form" variant="primary" loading={saving} disabled={!name.trim()}>
      {t('common.save')}
    </Button>
  {/snippet}
</Dialog>
