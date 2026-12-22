<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check'
  import CircleX from '@lucide/svelte/icons/circle-x'
  import Download from '@lucide/svelte/icons/download'
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert'
  import Upload from '@lucide/svelte/icons/upload'
  import { onMount } from 'svelte'
  import { api, type DiagnosticCheck } from '$lib/api'
  import AboutPanel from '$lib/components/settings/AboutPanel.svelte'
  import LogsPanel from '$lib/components/settings/LogsPanel.svelte'
  import ScriptsPanel from '$lib/components/settings/ScriptsPanel.svelte'
  import Alert from '$lib/components/ui/Alert.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Loading from '$lib/components/ui/Loading.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import { hasMessage, t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { accounts, categories } from '$lib/stores/catalog.svelte'
  import { queue } from '$lib/stores/queue.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { errorMessage, toasts } from '$lib/stores/toasts.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import { checkTone, toneText } from '$lib/utils/status'

  let checks = $state<DiagnosticCheck[] | null>(null)
  let restoring = $state(false)
  let fileInput: HTMLInputElement | undefined = $state()

  const ICONS = { ok: CircleCheck, warn: TriangleAlert, error: CircleX }

  const problems = $derived((checks ?? []).filter((c) => c.status !== 'ok'))
  const fine = $derived((checks ?? []).filter((c) => c.status === 'ok'))

  const summary = $derived.by(() => {
    if (!checks) return null
    return problems.length ? t('settings.system.problems', { count: problems.length }) : t('settings.system.allGood')
  })

  async function runChecks() {
    try {
      checks = (await api.tools.diagnostics()).checks
    } catch (err) {
      if (!checks) toasts.error(err)
    }
  }

  // Checked again while the page is open: a problem fixed elsewhere clears by itself.
  onMount(() => {
    runChecks()
    const timer = setInterval(() => document.visibilityState === 'visible' && runChecks(), 30_000)
    return () => clearInterval(timer)
  })

  /** Server titles are English; known checks get a translated title. */
  function title(check: DiagnosticCheck): string {
    const key = `settings.system.checks.${check.id}`
    return hasMessage(key) ? t(key) : check.title
  }

  async function restore(file: File) {
    let backup: unknown
    try {
      backup = JSON.parse(await file.text())
    } catch {
      toasts.push('error', t('settings.system.invalidFile'))
      return
    }
    const { confirmed, checked } = await ui.confirm({
      title: t('settings.system.restoreTitle'),
      body: t('settings.system.restoreBody'),
      checkbox: t('settings.system.restoreQueue'),
      confirmLabel: t('settings.system.restore'),
      danger: true,
    })
    if (!confirmed) return
    restoring = true
    try {
      const result = await api.tools.restore(backup, checked)
      await Promise.all([settings.load(), categories.load(), accounts.load(), queue.load()])
      toasts.success(t('settings.system.restored'))
      if (result.skipped?.length) {
        toasts.push('warning', t('settings.system.restoreHeld', { list: result.skipped.map((s) => s.key).join(', ') }))
      }
      if (result.errors.length) {
        toasts.push(
          'warning',
          t('settings.system.restoreSkipped', { count: result.errors.length, first: result.errors[0] }),
        )
      }
    } catch (err) {
      toasts.push('error', errorMessage(err))
    } finally {
      restoring = false
    }
  }
</script>

{#snippet list(items: DiagnosticCheck[])}
  <ul class="divide-y divide-line">
    {#each items as check (check.id)}
      {const Icon = $derived(ICONS[check.status])}
      {const tone = $derived(toneText[checkTone[check.status]])}
      <li class="flex gap-3 py-2.5">
        <Icon size={16} class="mt-0.5 shrink-0 {tone}" aria-label={t(`settings.system.status.${check.status}`)} />
        <div class="min-w-0 flex-1">
          <p class="font-medium">{title(check)}</p>
          <p class="text-small break-words text-fg-muted">{say(check.detail)}</p>
          {#if check.hint}
            <p class="mt-0.5 text-small {tone}">{say(check.hint)}</p>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{/snippet}

<Panel
  title={t('settings.system.health')}
  description={summary ?? (auth.desktop ? t('settings.system.healthHintApp') : t('settings.system.healthHint'))}
>
  {#if checks}
    {#if problems.length}{@render list(problems)}{/if}
    {#if fine.length}
      <details>
        <summary class="cursor-pointer text-fg-muted hover:text-fg">
          {t('settings.system.passed', { count: fine.length })}
        </summary>
        <div class="pt-2">{@render list(fine)}</div>
      </details>
    {/if}
  {:else}
    <Loading compact />
  {/if}
</Panel>

<Panel title={t('settings.system.backup')} description={t('settings.system.backupHint')}>
  <Alert tone="warn" icon={TriangleAlert} class="text-small">{t('settings.system.backupSecrets')}</Alert>
  <div class="flex flex-wrap gap-2">
    <Button icon={Download} href={api.tools.backupUrl()} download>{t('settings.system.download')}</Button>
    <Button icon={Upload} loading={restoring} onclick={() => fileInput?.click()}>
      {t('settings.system.restoreFrom')}
    </Button>
    <input
      bind:this={fileInput}
      type="file"
      accept="application/json,.json"
      class="hidden"
      onchange={(e) => {
        const file = e.currentTarget.files?.[0]
        e.currentTarget.value = ''
        if (file) restore(file)
      }}
    />
  </div>
</Panel>

<AboutPanel />

<ScriptsPanel />

<LogsPanel />
