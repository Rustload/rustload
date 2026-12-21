<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down'
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert'
  import X from '@lucide/svelte/icons/x'
  import { slide } from 'svelte/transition'
  import { t } from '$lib/i18n/index.svelte'
  import { adding } from '$lib/stores/adding.svelte'
  import { accounts, categories } from '$lib/stores/catalog.svelte'
  import { formatBytes } from '$lib/utils/format'
  import MediaOptionsFields from '../media/MediaOptionsFields.svelte'
  import { qualityOptions } from '../media/quality'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Checkbox from '../ui/Checkbox.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Select from '../ui/Select.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import AddGroup from './AddGroup.svelte'

  /** What is about to be downloaded, under the field it was pasted in. */
  let more = $state(false)

  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches
  const left = $derived(adding.groups.length - adding.planned.length)
</script>

<section
  aria-label={t('adding.title')}
  class="bg-panel"
  transition:slide={{ duration: reduced ? 0 : 180 }}
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.defaultPrevented) adding.clear()
  }}
  role="presentation"
>
  <ul class="max-h-[46dvh] overflow-y-auto pt-2">
    {#each adding.groups as group (group.key)}
      <AddGroup {group} />
    {/each}
    {#each adding.files as file (file.name)}
      <li class="flex min-h-12 items-center gap-4 px-4 py-2 sm:px-7">
        <div class="min-w-0 flex-1">
          <p class="truncate font-medium">{file.name}</p>
          <p class="text-small text-fg-muted">{t('adding.torrentFile')}</p>
        </div>
        <span class="text-fg-muted">{formatBytes(file.size)}</span>
        <IconButton
          icon={X}
          label={t('adding.remove', { name: file.name })}
          size="sm"
          onclick={() => adding.removeFile(file)}
        />
      </li>
    {/each}
  </ul>

  {#if more}
    <div class="space-y-5 px-4 pt-4 pb-1 sm:px-7" transition:slide={{ duration: reduced ? 0 : 150 }}>
      <div class="flex flex-wrap gap-x-7 gap-y-3">
        {#if adding.links.length > 1}
          <Checkbox bind:checked={adding.single} label={t('adding.single')} />
        {/if}
        <Checkbox bind:checked={adding.options.create_subfolder} label={t('adding.subfolder')} />
        <Checkbox bind:checked={adding.options.extract} label={t('adding.extract')} />
        {#if adding.options.extract}
          <Checkbox bind:checked={adding.options.delete_archives} label={t('adding.deleteArchives')} />
        {/if}
        <Checkbox bind:checked={adding.paused} label={t('adding.paused')} />
      </div>
      {#if adding.options.extract}
        <label class="flex max-w-md items-center gap-3">
          <span class="shrink-0">{t('adding.password')}</span>
          <TextInput
            bind:value={adding.options.archive_password}
            autocomplete="off"
            spellcheck={false}
            class="flex-1"
          />
        </label>
      {/if}
      {#if adding.hasMedia}<MediaOptionsFields bind:options={adding.media} quality={false} />{/if}
    </div>
  {/if}

  {#if adding.needsMagnets && !accounts.magnetCapable}
    <div class="px-4 pt-3 sm:px-7">
      <Alert tone="warn" icon={TriangleAlert}>{t('adding.noMagnetAccount')}</Alert>
    </div>
  {/if}
  {#if adding.error}
    <div class="px-4 pt-3 sm:px-7"><Alert>{adding.error}</Alert></div>
  {/if}

  <div class="flex flex-wrap items-center gap-2 px-4 pt-4 pb-5 sm:px-7">
    <Select
      bind:value={adding.options.category_id}
      options={categories.options}
      ariaLabel={t('adding.folder')}
      class="min-w-36 flex-1 sm:max-w-56"
    />
    {#if adding.hasMedia}
      <Select
        bind:value={adding.media.quality}
        options={qualityOptions()}
        ariaLabel={t('media.qualityLabel')}
        class="min-w-36 flex-1 sm:max-w-48"
      />
    {/if}
    <Button variant="ghost" aria-expanded={more} onclick={() => (more = !more)}>
      {more ? t('adding.less') : t('adding.more')}
    </Button>
    <div class="ml-auto flex items-center gap-2 max-sm:w-full">
      <Button variant="ghost" onclick={() => adding.clear()}>{t('common.cancel')}</Button>
      <Button
        variant="primary"
        icon={ArrowDown}
        loading={adding.submitting}
        disabled={adding.count === 0}
        class="max-sm:flex-1"
        onclick={() => adding.submit()}
      >
        {adding.paused
          ? t('adding.submitPaused', { count: adding.count })
          : t('adding.submit', { count: adding.count })}
      </Button>
    </div>
  </div>
  <!-- Announced once, when every link has been looked at, instead of at each change. -->
  <p class="sr-only" aria-live="polite">
    {#if !adding.checking}{t('adding.ready', { count: adding.count, left })}{/if}
  </p>
</section>
