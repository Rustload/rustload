<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { status } from '$lib/stores/status.svelte'
  import { system } from '$lib/stores/system.svelte'
  import { formatSpeed, kibToBytes } from '$lib/utils/format'
  import Menu, { type MenuItem } from '../ui/Menu.svelte'

  /** Speed limit: none, a usual value, or the one set in the settings. */
  let { class: className }: { class: string } = $props()

  const PRESETS = [5, 10, 25, 50].map((mib) => mib * 1024)

  const saved = $derived(settings.current?.downloads.speed_limit_kib ?? 0)
  const current = $derived(settings.speedLimit > 0 ? saved : null)
  const values = $derived([...new Set([...PRESETS, ...(saved > 0 ? [saved] : [])])].sort((a, b) => a - b))
  const label = $derived(status.limit > 0 ? formatSpeed(status.limit, { trim: true }) : t('limit.none'))

  const items: MenuItem[] = $derived([
    { label: t('limit.unlimited'), checked: current === null, onselect: () => settings.setSpeedLimit(null) },
    ...values.map((kib) => ({
      label: formatSpeed(kibToBytes(kib), { trim: true }),
      checked: current === kib,
      onselect: () => void settings.setSpeedLimit(kib),
    })),
    'separator',
    { label: t('limit.more'), onselect: () => router.go('/settings/downloads') },
  ])
</script>

<Menu
  {items}
  align="start"
  text={label}
  label={system.stats?.speed_rule_active ? t('limit.byRule', { speed: label }) : t('limit.title', { speed: label })}
  class={className}
/>
