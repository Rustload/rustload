<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import X from '@lucide/svelte/icons/x'
  import { removePackages } from '$lib/actions'
  import { api, type Package } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { selection } from '$lib/stores/selection.svelte'
  import { hasFailure } from '$lib/utils/packages'
  import { formatBytes } from '$lib/utils/format'
  import { isPausedPackage, packageProgress } from '$lib/utils/packages'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'

  let { packages }: { packages: Package[] } = $props()

  const queued = $derived(packages.filter((p) => p.finished_at === null))
  const running = $derived(queued.filter((p) => !isPausedPackage(p)))
  const paused = $derived(queued.filter(isPausedPackage))
  const failed = $derived(queued.filter(hasFailure))
  const size = $derived(packages.reduce((sum, p) => sum + packageProgress(p).total, 0))

  const each = (list: Package[], action: (id: number) => Promise<unknown>) =>
    queue.run(() => Promise.all(list.map((p) => action(p.id))))
</script>

<div class="px-5 pt-5 pb-8 sm:px-6">
  <div class="flex items-start gap-3">
    <h2 class="min-w-0 flex-1 text-[1.4375rem] leading-tight font-semibold tracking-[-0.018em]">
      {t('inspector.many', { count: packages.length })}
    </h2>
    <IconButton icon={X} label={t('inspector.close')} class="-mt-1 -mr-2" onclick={() => selection.clear()} />
  </div>
  <p class="mt-1 text-fg-muted">{formatBytes(size)}</p>
  <div class="mt-5 grid gap-1.5">
    {#if running.length}
      <Button icon={Pause} onclick={() => each(running, api.packages.pause)}>{t('common.pause')}</Button>
    {/if}
    {#if paused.length}
      <Button icon={Play} onclick={() => each(paused, api.packages.resume)}>{t('common.resume')}</Button>
    {/if}
    {#if failed.length}
      <Button icon={RotateCcw} onclick={() => each(failed, api.packages.retry)}>{t('common.retry')}</Button>
    {/if}
    <Button icon={Trash2} onclick={() => removePackages(packages)}>{t('common.delete')}</Button>
  </div>
</div>
