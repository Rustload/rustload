<script lang="ts">
  import X from '@lucide/svelte/icons/x'
  import { t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { adding, type SkipReason } from '$lib/stores/adding.svelte'
  import { formatBytes, formatDuration, hostOf } from '$lib/utils/format'
  import { linkName, type GrabbedLink, type LinkGroup } from '$lib/utils/grouping'
  import DisclosureButton from '../ui/DisclosureButton.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** One package to be: its name (editable), what it holds, and what is left out and why. */
  let { group }: { group: LinkGroup } = $props()

  let expanded = $state(false)
  const listId = $props.id()

  const alone = $derived(group.links.length === 1 ? group.links[0] : null)
  const kept = $derived(group.links.filter((l) => !adding.skipped(l)))
  const out = $derived(kept.length === 0)
  const checking = $derived(group.links.some((l) => adding.isChecking(l.url)))
  const media = $derived(alone?.info?.media ?? null)
  const folder = $derived(alone?.info?.folder ?? null)
  const entries = $derived(folder?.entries ?? [])

  const files = $derived(
    kept.reduce((sum, l) => sum + (l.info?.folder?.files ?? l.info?.media?.playlist?.count ?? 1), 0),
  )
  const size = $derived.by(() => {
    let sum = 0
    for (const link of kept) {
      const one = link.info?.folder?.size ?? link.info?.size
      if (one == null) return null
      sum += one
    }
    return sum || null
  })
  const placeholder = $derived(
    group.kind === 'magnet' ? t('source.magnet') : group.kind === 'playlist' ? t('adding.playlist') : '',
  )

  const facts = $derived.by(() => {
    const list: string[] = []
    if (alone) {
      const host = alone.info?.host ?? (alone.kind === 'http' ? hostOf(alone.url) : null)
      if (host) list.push(host)
      const via = handler(alone)
      if (via) list.push(via)
      if (media?.uploader) list.push(media.uploader)
      if (media?.playlist) list.push(t('adding.videos', { count: media.playlist.count }))
      if (folder) list.push(t('list.files', { count: folder.files }))
      if (adding.isHeld(alone.url)) list.push(t('adding.held'))
    } else {
      list.push(t('list.files', { count: files }))
      list.push([...new Set(group.links.map((l) => l.info?.host ?? hostOf(l.url)))].slice(0, 3).join(', '))
      const left = group.links.length - kept.length
      if (left && !out) list.push(t('adding.leftOut', { count: left }))
    }
    return list
  })

  function handler(link: GrabbedLink): string | null {
    const h = link.info?.handler
    if (!h) return null
    if (h.type === 'debrid' || h.type === 'magnet') return h.id ? t('list.via', { provider: h.name }) : null
    if (h.type === 'media') return h.id === 'hls' ? t('adding.hls') : null
    return null
  }

  function why(link: GrabbedLink, reason: SkipReason): string {
    const duplicate = link.info?.duplicate
    if (reason === 'duplicate' && duplicate)
      return t(duplicate.location === 'queue' ? 'adding.inQueue' : 'adding.inHistory', { name: duplicate.package_name })
    if (reason === 'offline') return link.info?.error ? say(link.info.error) : t('adding.offline')
    return t(reason === 'unsupported' ? 'adding.unsupported' : 'adding.nothing')
  }
</script>

{#snippet skipped(link: GrabbedLink)}
  {const reason = $derived(adding.reason(link))}
  {#if reason}
    <span class={adding.skipped(link) ? 'text-fg' : ''}>{why(link, reason)}</span>
    {#if adding.skipped(link)}
      <button
        type="button"
        class="font-semibold text-fg underline decoration-line-strong underline-offset-3 hover:decoration-fg"
        onclick={() => adding.keep(link.url)}
      >
        {t('adding.anyway')}
      </button>
    {/if}
  {/if}
{/snippet}

<li>
  <div class="flex min-h-13 items-center gap-3 px-4 py-1.5 sm:gap-4 sm:px-7">
    {#if media?.thumbnail}
      <img
        src={media.thumbnail}
        alt=""
        loading="lazy"
        referrerpolicy="no-referrer"
        class="hidden h-9 w-16 shrink-0 rounded-chip bg-sunken object-cover sm:block"
      />
    {/if}
    <div class="min-w-0 flex-1">
      <input
        value={adding.nameOf(group)}
        {placeholder}
        disabled={out}
        oninput={(e) => adding.names.set(group.key, e.currentTarget.value)}
        onkeydown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur()
        }}
        aria-label={t('adding.name')}
        spellcheck={false}
        class="-ml-2 block w-[calc(100%+0.5rem)] truncate rounded-chip bg-transparent px-2 py-0.5 font-medium outline-none
          placeholder:text-fg-muted enabled:hover:bg-sunken enabled:focus:bg-sunken {out
          ? 'text-fg-faint line-through'
          : ''}"
      />
      <p class="flex flex-wrap gap-x-4 text-small text-fg-muted">
        {#each facts as fact, i (i)}<span class="max-w-full truncate">{fact}</span>{/each}
        {#if alone}{@render skipped(alone)}{/if}
      </p>
    </div>
    <span class="shrink-0 text-fg-muted">
      {#if checking}
        <Spinner size={14} />
      {:else if size !== null}
        {formatBytes(size)}
      {:else if media?.duration_secs}
        {formatDuration(media.duration_secs)}
      {/if}
    </span>
    {#if !alone || entries.length}<DisclosureButton bind:expanded controls={expanded ? listId : undefined} />{/if}
    <IconButton
      icon={X}
      label={t('adding.remove', { name: adding.nameOf(group) || placeholder })}
      size="sm"
      onclick={() => adding.remove(group.links.map((l) => l.url))}
    />
  </div>

  {#if expanded}
    <ul id={listId} class="pb-2 pl-8 text-small sm:pl-14">
      {#if alone}
        {#each entries as entry, i (i)}
          <li class="flex gap-4 py-1 pr-18 text-fg-muted sm:pr-24">
            <span class="min-w-0 flex-1 truncate">{entry.rel_dir ? `${entry.rel_dir}/` : ''}{entry.name}</span>
            {#if entry.size !== null}<span class="shrink-0">{formatBytes(entry.size)}</span>{/if}
          </li>
        {/each}
        {#if folder && folder.files > entries.length}
          <li class="py-1 text-fg-faint">{t('adding.moreFiles', { count: folder.files - entries.length })}</li>
        {/if}
      {:else}
        {#each group.links as link (link.url)}
          <li class="flex items-center gap-4 pr-4 sm:pr-7">
            <p class="flex min-w-0 flex-1 flex-wrap gap-x-4 py-1 text-fg-muted" title={link.url}>
              <span class="max-w-full truncate {adding.skipped(link) ? 'line-through' : 'text-fg'}">
                {linkName(link)}
              </span>
              {@render skipped(link)}
            </p>
            {#if link.info?.size != null}<span class="shrink-0 text-fg-muted">{formatBytes(link.info.size)}</span>{/if}
            <IconButton
              icon={X}
              label={t('adding.remove', { name: linkName(link) })}
              size="sm"
              onclick={() => adding.remove([link.url])}
            />
          </li>
        {/each}
      {/if}
    </ul>
  {/if}
</li>
