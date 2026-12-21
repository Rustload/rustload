// User actions on packages and files, with the confirmation the ones that lose data need.

import { api, type Download, type Package } from '$lib/api'
import { t } from '$lib/i18n/index.svelte'
import { history } from '$lib/stores/history.svelte'
import { queue } from '$lib/stores/queue.svelte'
import { selection } from '$lib/stores/selection.svelte'
import { toasts } from '$lib/stores/toasts.svelte'
import { ui } from '$lib/stores/ui.svelte'
import { copyText } from '$lib/utils/clipboard'
import { displayName } from '$lib/utils/format'

/** Removes packages from the queue or from the finished ones. */
export async function removePackages(packages: Package[]): Promise<void> {
  if (packages.length === 0) return
  const unfinished = packages.some((p) => p.finished_at === null)
  const { confirmed, checked } = await ui.confirm({
    title: t('remove.title', { count: packages.length, name: packages[0].name }),
    body: t(unfinished ? 'remove.unfinished' : 'remove.finished'),
    checkbox: t('remove.files'),
    confirmLabel: t('common.delete'),
    danger: true,
  })
  if (!confirmed) return
  const ok = await queue.run(() =>
    Promise.all(
      packages.map((p) =>
        p.finished_at === null ? api.packages.remove(p.id, checked) : api.history.remove(p.id, checked),
      ),
    ),
  )
  history.invalidate(0)
  if (ok) selection.clear()
}

export async function removeFile(file: Download): Promise<void> {
  const { confirmed } = await ui.confirm({
    title: t('remove.fileTitle', { name: displayName(file) }),
    body: t('remove.fileBody'),
    confirmLabel: t('common.delete'),
    danger: true,
  })
  if (confirmed) await queue.run(() => api.downloads.remove(file.id))
}

export async function clearHistory(): Promise<void> {
  const { confirmed } = await ui.confirm({
    title: t('remove.allTitle'),
    body: t('remove.allBody'),
    confirmLabel: t('remove.all'),
    danger: true,
  })
  if (confirmed && (await history.run(() => api.history.clear()))) selection.clear()
}

export async function redownload(pkg: Package): Promise<void> {
  try {
    const { packages } = await api.history.redownload(pkg.id)
    queue.invalidate()
    toasts.success(t('add.added', { count: packages.length }))
  } catch (err) {
    toasts.error(err)
  }
}

export async function copy(text: string): Promise<void> {
  if (await copyText(text)) toasts.success(t('common.copied'))
  else toasts.push('error', t('errors.copy'))
}
