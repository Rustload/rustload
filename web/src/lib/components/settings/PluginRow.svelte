<script lang="ts">
  import { untrack } from 'svelte'
  import { api, type Plugin, type PluginSetting } from '$lib/api'
  import { inLanguage, t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import { ui } from '$lib/stores/ui.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import Toggle from '../ui/Toggle.svelte'
  import ServiceRow from './ServiceRow.svelte'

  type Props = {
    plugin: Plugin
    /** Just picked: its settings are what comes next. */
    picked?: boolean
    /** The newer version of the catalogue. */
    update?: string | null
    onchange: () => Promise<void>
    onremove?: () => void
  }
  let { plugin, picked = false, update = null, onchange, onremove }: Props = $props()

  type Value = string | boolean

  let open = $state(untrack(() => picked && plugin.settings.length > 0))
  let busy = $state(false)
  let result = $state<{ ok: boolean; text: string } | null>(null)
  /** What the user typed; a secret starts empty and is only sent when filled in. */
  let values = $state<Record<string, Value>>(untrack(() => initial()))

  function initial(): Record<string, Value> {
    return Object.fromEntries(
      plugin.settings.map((s) => [s.key, s.type === 'toggle' ? Boolean(s.value) : String(s.value ?? '')]),
    )
  }

  const name = $derived(inLanguage(plugin.name))
  const missing = $derived(plugin.settings.some((s) => s.required && !s.set && !String(values[s.key]).trim()))

  const problem = $derived(plugin.error ?? (plugin.enabled && !result ? plugin.last_error : null))

  function changed(): Record<string, Value> {
    const before = initial()
    return Object.fromEntries(Object.entries(values).filter(([key, value]) => value !== before[key]))
  }

  async function run(action: () => Promise<string | void>) {
    busy = true
    result = null
    try {
      const text = await action()
      if (text) result = { ok: true, text }
    } catch (err) {
      result = { ok: false, text: errorMessage(err) }
    } finally {
      busy = false
    }
  }

  async function save(changes: { enabled?: boolean } = {}) {
    await api.plugins.update(plugin.id, { ...changes, settings: changed() })
    await onchange()
    values = initial()
  }

  function toggle(enabled: boolean) {
    if (busy) return
    if (enabled && missing) {
      // Turned on by "Connect", once the fields are filled in.
      open = true
      return
    }
    return run(() => save({ enabled }))
  }

  async function remove() {
    const { confirmed } = await ui.confirm({
      title: t('settings.plugins.removeTitle', { name }),
      body: t('settings.plugins.removeBody'),
      confirmLabel: t('common.remove'),
      danger: true,
    })
    if (confirmed)
      await run(async () => {
        await api.plugins.remove(plugin.id)
        onremove?.()
        await onchange()
      })
  }

  /** Saves, turns the plugin on, then checks that it works. */
  function connect() {
    return run(async () => {
      await save({ enabled: true })
      if (!plugin.capabilities.includes('test')) return
      return say((await api.plugins.test(plugin.id)).message)
    })
  }

  /** The new version keeps the settings, and stays on. */
  function upgrade() {
    return run(async () => {
      await api.plugins.install({ catalog: plugin.id })
      await onchange()
      return t('settings.plugins.updated', { name })
    })
  }
</script>

{#snippet field(setting: PluginSetting)}
  {#if setting.type === 'toggle'}
    <Toggle
      checked={Boolean(values[setting.key])}
      label={inLanguage(setting.label)}
      hint={setting.help ? inLanguage(setting.help) : undefined}
      onchange={(on) => (values[setting.key] = on)}
    />
  {:else}
    <Field
      label={inLanguage(setting.label)}
      hint={setting.help ? inLanguage(setting.help) : undefined}
      optional={!setting.required}
    >
      {#snippet children({ id, describedBy })}
        {#if setting.type === 'select'}
          <Select
            {id}
            value={String(values[setting.key])}
            options={setting.options.map((o) => ({ value: o.value, label: inLanguage(o.label) }))}
            onchange={(value) => (values[setting.key] = value)}
          />
        {:else}
          <TextInput
            {id}
            type={setting.type === 'secret' ? 'password' : 'text'}
            value={String(values[setting.key])}
            oninput={(e) => (values[setting.key] = e.currentTarget.value)}
            placeholder={setting.type === 'secret' && setting.set ? '••••••••••••' : (setting.placeholder ?? '')}
            autocomplete="off"
            spellcheck={false}
            aria-describedby={describedBy}
          />
        {/if}
      {/snippet}
    </Field>
  {/if}
{/snippet}

<ServiceRow
  rowId={`plugin-${plugin.id}`}
  title={name}
  description={inLanguage(plugin.description)}
  bind:enabled={() => plugin.enabled, (on) => void toggle(on)}
  bind:open
  configurable
  error={problem && say(problem)}
  disabled={!!plugin.error}
>
  <form
    class="space-y-4"
    onsubmit={(e) => {
      e.preventDefault()
      void connect()
    }}
  >
    {#each plugin.settings as setting (setting.key)}{@render field(setting)}{/each}
    <p class="text-small text-fg-muted">
      {plugin.hosts.length
        ? t('settings.plugins.contacts', { hosts: plugin.hosts.join(', ') })
        : t('settings.plugins.contactsNobody')}
    </p>
    <div class="flex flex-wrap gap-2">
      {#if plugin.settings.length}
        <Button type="submit" variant="primary" loading={busy} disabled={missing}>
          {t('settings.plugins.connect')}
        </Button>
      {/if}
      <Button onclick={remove}>{t('common.remove')}</Button>
    </div>
  </form>
  {#snippet footer()}
    {#if update}
      <div class="mt-3">
        <Button size="sm" loading={busy} onclick={upgrade}>{t('settings.plugins.update', { version: update })}</Button>
      </div>
    {/if}
    {#if result}
      <div class="mt-3"><Alert tone={result.ok ? 'ok' : 'bad'}>{result.text}</Alert></div>
    {/if}
  {/snippet}
</ServiceRow>
