<script lang="ts">
  import { untrack } from 'svelte'
  import { api, type Plugin, type PluginSetting } from '$lib/api'
  import { hasMessage, t } from '$lib/i18n/index.svelte'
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

  let { plugin, onchange }: { plugin: Plugin; onchange: () => Promise<void> } = $props()

  type Value = string | boolean

  let open = $state(false)
  let busy = $state(false)
  let result = $state<{ ok: boolean; text: string } | null>(null)
  /** What the user typed; a secret starts empty and is only sent when filled in. */
  let values = $state<Record<string, Value>>(untrack(() => initial()))

  function initial(): Record<string, Value> {
    return Object.fromEntries(
      plugin.settings.map((s) => [s.key, s.type === 'toggle' ? Boolean(s.value) : String(s.value ?? '')]),
    )
  }

  /** The plugins shipped with Rustload speak the user's language; others keep their own words. */
  function text(key: string, fallback: string): string {
    return plugin.builtin && hasMessage(key) ? t(key) : fallback
  }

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
      title: t('settings.plugins.removeTitle', { name: plugin.name }),
      body: t('settings.plugins.removeBody'),
      confirmLabel: t('common.remove'),
      danger: true,
    })
    if (confirmed)
      await run(async () => {
        await api.plugins.remove(plugin.id)
        await onchange()
      })
  }

  /** Saves, turns the plugin on, then checks that it works. */
  function connect() {
    return run(async () => {
      await save({ enabled: true })
      if (!plugin.capabilities.includes('test')) return
      const { message } = await api.plugins.test(plugin.id)
      const name = /^Connected to (.+)$/.exec(message)?.[1]
      return name && plugin.builtin ? t('settings.plugins.connectedTo', { name }) : message
    })
  }
</script>

{#snippet field(setting: PluginSetting)}
  {#if setting.type === 'toggle'}
    <Toggle
      checked={Boolean(values[setting.key])}
      label={text(`settings.plugins.fields.${setting.key}`, setting.label)}
      hint={setting.help ?? undefined}
      onchange={(on) => (values[setting.key] = on)}
    />
  {:else}
    <Field
      label={text(`settings.plugins.fields.${setting.key}`, setting.label)}
      hint={text(`settings.plugins.hints.${setting.type === 'secret' ? plugin.id : setting.key}`, setting.help ?? '')}
      optional={!setting.required}
    >
      {#snippet children({ id, describedBy })}
        {#if setting.type === 'select'}
          <Select
            {id}
            value={String(values[setting.key])}
            options={setting.options}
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
  title={plugin.name}
  description={text(`settings.plugins.known.${plugin.id}`, plugin.description)}
  bind:enabled={() => plugin.enabled, (on) => void toggle(on)}
  bind:open
  configurable={plugin.settings.length > 0 || !plugin.builtin}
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
      {#if !plugin.builtin}
        <Button onclick={remove}>{t('common.remove')}</Button>
      {/if}
    </div>
  </form>
  {#snippet footer()}
    {#if result}
      <div class="mt-3"><Alert tone={result.ok ? 'ok' : 'bad'}>{result.text}</Alert></div>
    {/if}
  {/snippet}
</ServiceRow>
