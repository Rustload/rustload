import type { MediaQuality } from '$lib/api'
import { t } from '$lib/i18n/index.svelte'

const QUALITIES: MediaQuality[] = ['best', '2160', '1440', '1080', '720', '480', '360', 'audio']

export function qualityOptions(): { value: MediaQuality; label: string }[] {
  return QUALITIES.map((value) => ({
    value,
    label:
      value === 'best' || value === 'audio'
        ? t(`media.quality.${value}`)
        : t('media.quality.height', { height: value }),
  }))
}
