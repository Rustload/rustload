<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { theme } from '$lib/stores/theme.svelte'
  import { VARIANTS, type Variant } from '$lib/themes'
  import Toggle from '../ui/Toggle.svelte'

  /** Six small Rustloads to pick from: three light, three dark. */
  const id = $props.id()
  const follow = $derived(theme.mode === 'system')

  /** A pick always shows at once: one the system would keep hidden stops following it. */
  function pick(v: Variant) {
    const keepFollowing = follow && v.dark === theme.current.dark
    settings.setTheme({
      ...(v.dark ? { dark_variant: v.id } : { light_variant: v.id }),
      ...(keepFollowing ? {} : { theme: v.dark ? ('dark' as const) : ('light' as const) }),
    })
  }
</script>

{#each [false, true] as dark (dark)}
  <div role="group" aria-labelledby="{id}-{dark}">
    <p id="{id}-{dark}" class="mb-1.5 font-medium">{t(dark ? 'settings.general.dark' : 'settings.general.light')}</p>
    <div class="-mx-1 grid grid-cols-3 gap-1 sm:gap-2.5">
      {#each VARIANTS.filter((v) => v.dark === dark) as v (v.id)}
        <button
          type="button"
          aria-pressed={v.id === theme.current.id}
          onclick={() => pick(v)}
          class="rounded-control p-1 text-left outline-2 -outline-offset-2 {v.id === theme.current.id
            ? 'outline-fg'
            : 'outline-transparent hover:bg-sunken'}"
        >
          <svg viewBox="0 0 120 68" class="block w-full rounded-chip" aria-hidden="true">
            <rect width="120" height="68" fill={v.ground} />
            <rect width="26" height="68" fill={v.flow} />
            <path d="M8 8h18v9H8a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2z" fill={v.ground} />
            <rect x="26" y="20" width="94" height="13" fill={v.row} />
            <rect x="26" y="20" width="58" height="13" fill={v.flow} />
            <rect x="26" y="34" width="94" height="13" fill={v.row} />
            <rect x="26" y="34" width="27" height="13" fill={v.flow} />
            <rect x="33" y="9" width="36" height="3" rx="1.5" fill={v.ink} opacity="0.55" />
            <rect x="33" y="54" width="44" height="3" rx="1.5" fill={v.ink} opacity="0.8" />
            <rect x="100" y="54" width="13" height="3" rx="1.5" fill={v.ink} opacity="0.4" />
          </svg>
          <span class="block truncate px-1 pt-1.5 pb-0.5 max-sm:text-small">
            {t(`settings.general.variants.${v.id}`)}
          </span>
        </button>
      {/each}
    </div>
  </div>
{/each}
<Toggle
  checked={follow}
  label={t('settings.general.followSystem')}
  hint={t('settings.general.followSystemHint')}
  onchange={(on) => settings.setTheme({ theme: on ? 'system' : theme.current.dark ? 'dark' : 'light' })}
/>
