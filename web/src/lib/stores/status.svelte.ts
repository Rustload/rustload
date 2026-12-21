import { t } from '$lib/i18n/index.svelte'
import { finishAt, formatBytes } from '$lib/utils/format'
import { live } from './live.svelte'
import { queue } from './queue.svelte'
import { settings } from './settings.svelte'
import { system } from './system.svelte'
import { clock } from './ui.svelte'

export type State =
  'lost' | 'paused' | 'downloading' | 'remote' | 'processing' | 'diskLow' | 'scheduled' | 'waiting' | 'idle'

/** What Rustload is doing right now, in a word and a line. */
class Status {
  state: State = $derived.by(() => {
    const active = system.stats?.active ?? queue.active.length
    const queued = system.stats?.queued ?? 0
    if (live.lost) return 'lost'
    if (system.paused) return 'paused'
    if (active > 0 || system.speed > 0) return 'downloading'
    if (queue.remote.length) return 'remote'
    if (queue.postprocessing.length) return 'processing'
    if (queued === 0) return 'idle'
    return system.diskLow ? 'diskLow' : system.scheduleOpen ? 'waiting' : 'scheduled'
  })

  /** Nothing moves because the user or the connection stopped it: the rust turns to steel. */
  atRest = $derived(this.state === 'lost' || this.state === 'paused')

  title = $derived(this.state === 'downloading' ? null : t(`state.${this.state}`))

  detail = $derived.by(() => {
    const remaining = system.stats?.queue_remaining ?? 0
    switch (this.state) {
      case 'downloading': {
        const end = finishAt(system.stats?.eta, clock.now, 'weekday')
        if (!end) return remaining > 0 ? t('state.remaining', { size: formatBytes(remaining) }) : null
        return end.day === null
          ? t('state.finishToday', { time: end.time })
          : t('state.finishLater', { day: end.day, time: end.time })
      }
      case 'paused':
      case 'waiting':
        return remaining > 0 ? t('state.remaining', { size: formatBytes(remaining) }) : null
      case 'scheduled':
        return t('state.scheduledAt', { time: settings.current?.schedule.start ?? '' })
      case 'diskLow':
        return t('state.diskLowHint')
      default:
        return null
    }
  })

  /** The limit in force in bytes/s, 0 for none: the global one or a speed rule. */
  limit = $derived(system.stats ? system.stats.speed_limit : settings.speedLimit)
  diskFree = $derived(system.stats?.disk_free ?? system.info?.disk?.free ?? null)
}

export const status = new Status()
