import type { DiagnosticCheck, DownloadStatus, LogLevel } from '$lib/api'
import type { ToastLevel } from '$lib/stores/toasts.svelte'

export type Tone = 'ok' | 'bad' | 'info' | 'warn' | 'muted'

export const toastTone: Record<ToastLevel, Tone> = {
  success: 'ok',
  info: 'info',
  warning: 'warn',
  error: 'bad',
}

export const logTone: Record<LogLevel, Tone> = {
  ERROR: 'bad',
  WARN: 'warn',
  INFO: 'info',
  DEBUG: 'muted',
}

/** System diagnostics. */
export const checkTone: Record<DiagnosticCheck['status'], Tone> = {
  ok: 'ok',
  warn: 'warn',
  error: 'bad',
}

/** Text colour class per tone. */
export const toneText: Record<Tone, string> = {
  ok: 'text-ok',
  bad: 'text-bad',
  info: 'text-info',
  warn: 'text-warn',
  muted: 'text-fg-muted',
}

/** Subtle background class per tone (badges, banners). */
export const toneWash: Record<Tone, string> = {
  ok: 'bg-ok-wash',
  bad: 'bg-bad-wash',
  info: 'bg-info-wash',
  warn: 'bg-warn-wash',
  muted: 'bg-sunken',
}

export function isActiveDownload(status: DownloadStatus): boolean {
  return status === 'downloading' || status === 'resolving'
}

export function isFinishedDownload(status: DownloadStatus): boolean {
  return status === 'completed' || status === 'skipped'
}
