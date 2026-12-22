import { t } from '$lib/i18n/index.svelte'
import { router } from '$lib/router.svelte'
import { categories } from '$lib/stores/catalog.svelte'
import { filterPath, FILTERS, view } from '$lib/stores/view.svelte'

export const SETTINGS_SECTIONS = [
  'general',
  'downloads',
  'folders',
  'accounts',
  'media',
  'connections',
  'plugins',
  'system',
] as const
export type SettingsSectionId = (typeof SETTINGS_SECTIONS)[number]

export type NavItem = { path: string; label: string; active: boolean; count?: number }

/** The settings, and the statistics after them. */
export function settingsItems(): NavItem[] {
  const current = view.page === 'settings' ? (router.segments[1] ?? 'general') : null
  return [
    ...SETTINGS_SECTIONS.map((id) => ({
      path: `/settings/${id}`,
      label: t(`settings.sections.${id}`),
      active: current === id,
    })),
    { path: '/stats', label: t('stats.title'), active: view.page === 'stats' },
  ]
}

/** The filters worth showing: "failed" only when something did. */
export function filterItems(): NavItem[] {
  return FILTERS.filter((id) => id !== 'failed' || view.counts.failed > 0 || view.filter === 'failed').map((id) => ({
    path: filterPath(id),
    label: t(`rail.${id}`),
    active: view.list && view.folder === null && view.filter === id,
    count: view.counts[id],
  }))
}

/** What is on the disk. */
export function filesItem(): NavItem {
  return { path: '/files', label: t('files.title'), active: view.files }
}

/** The folders, when there is a choice. */
export function folderItems(): NavItem[] {
  if (categories.list.length < 2) return []
  return categories.list.map((c) => ({ path: `/folder/${c.id}`, label: c.name, active: view.folder === c.id }))
}
