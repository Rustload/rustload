<script lang="ts">
  import { untrack } from 'svelte'
  import { ApiError, type Category, type CategoryKind } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { categories } from '$lib/stores/catalog.svelte'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import { contentOf, FILE_TYPES, LAYOUTS, ruleToWords, wordsToRule, type Content } from '$lib/utils/folders'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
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
  let content = $state<Content>('none')
  let words = $state<string[]>([])
  let advanced = $state(false)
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
      readContent()
      // Whatever the choice above does not tell is shown.
      advanced =
        content === 'custom' || (!!kind && (!!pattern || extensions.length > 0)) || layout !== (layout && LAYOUTS[kind])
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

  const SAMPLES = {
    series: { name: 'Severance.S02E03.1080p.WEB.mkv', title: 'Severance', year: '2022', season: '02' },
    movies: { name: 'Heat.1995.1080p.BluRay.mkv', title: 'Heat', year: '1995', season: '' },
  }

  const CONTENTS = ['series', 'movies', 'videos', 'music', 'books', 'software', 'words', 'none'] as const

  /** After a change made by hand in the advanced fields. */
  function readContent() {
    content = contentOf({ kind, pattern: pattern.trim(), extensions })
    words = content === 'words' ? (ruleToWords(pattern.trim()) ?? []) : []
  }

  function setContent(next: Content) {
    content = next
    words = []
    pattern = ''
    patternError = null
    extensions = next in FILE_TYPES ? [...FILE_TYPES[next as keyof typeof FILE_TYPES]] : []
    kind = next === 'series' || next === 'movies' ? next : ''
    // A layout written by hand stays.
    if (!layout.trim() || Object.values(LAYOUTS).includes(layout)) layout = LAYOUTS[kind]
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
    if (incomplete) return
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
        advanced = true
        patternError = t('settings.folders.ruleInvalid', { reason: err.message.replace(/^invalid rule: /, '') })
      } else {
        error = errorMessage(err)
      }
    } finally {
      saving = false
    }
  }

  // The app has no volumes to mount: any existing folder of this computer will do.
  const incomplete = $derived(!name.trim() || (content === 'words' && !words.length))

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
        {#if resolved !== path.trim()}
          <p class="mt-1.5 truncate font-mono text-xs text-fg-faint" title={resolved}>
            {t('settings.folders.resolved', { path: resolved })}
          </p>
        {/if}
      {/snippet}
    </Field>
    <fieldset>
      <legend class="mb-1.5 font-medium">{t('settings.folders.content')}</legend>
      <div class="grid grid-cols-2 gap-1.5 sm:grid-cols-3">
        {#each CONTENTS as option (option)}
          <label
            class="flex cursor-pointer items-center gap-2.5 rounded-control px-3 py-2 outline-2 -outline-offset-2
              has-focus-visible:outline-info
              {option === 'words' || option === 'none' ? 'col-span-full' : ''}
              {content === option ? 'bg-raised outline-fg' : 'bg-sunken outline-transparent hover:bg-raised'}"
          >
            <input
              type="radio"
              name="content"
              value={option}
              checked={content === option}
              onchange={() => setContent(option)}
              class="size-4 shrink-0 accent-[var(--fg)]"
            />
            {t(`settings.folders.contents.${option}`)}
          </label>
        {/each}
      </div>
    </fieldset>
    {#if content === 'words'}
      <Field label={t('settings.folders.words')} hint={t('settings.folders.wordsHint')}>
        {#snippet children({ id, describedBy })}
          <TagInput
            {id}
            {describedBy}
            phrases
            bind:values={
              () => words,
              (next) => {
                words = next
                pattern = wordsToRule(next)
              }
            }
            placeholder={t('settings.folders.wordsPlaceholder')}
          />
        {/snippet}
      </Field>
    {:else if content === 'custom'}
      <p class="text-small text-fg-muted">{t('settings.folders.customHint')}</p>
    {:else if content in FILE_TYPES}
      <p class="text-small text-fg-muted">
        {t('settings.folders.typesHint', { extensions: extensions.join(', ') })}
      </p>
    {/if}
    {#if kind}
      <Toggle
        bind:checked={() => !!layout.trim(), (on) => (layout = on ? LAYOUTS[kind] : '')}
        label={t(`settings.folders.sort.${kind}`)}
        hint={t('settings.folders.sortHint')}
      />
    {/if}
    {#if example}
      <p class="rounded-control bg-sunken px-3 py-2 text-small break-all text-fg-muted">
        {example.name}<br />
        <span class="text-fg">→ {example.path}</span>
      </p>
    {/if}
    <details bind:open={advanced}>
      <summary class="cursor-pointer text-fg-muted hover:text-fg">{t('settings.advanced')}</summary>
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
              oninput={() => {
                patternError = null
                readContent()
              }}
            />
          {/snippet}
        </Field>
        <Field label={t('settings.folders.extensions')} hint={t('settings.folders.extensionsHint')} optional>
          {#snippet children({ id, describedBy })}
            <TagInput
              {id}
              {describedBy}
              bind:values={
                () => extensions,
                (next) => {
                  extensions = next
                  readContent()
                }
              }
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
    <Button type="submit" form="category-form" variant="primary" loading={saving} disabled={incomplete}>
      {t('common.save')}
    </Button>
  {/snippet}
</Dialog>
