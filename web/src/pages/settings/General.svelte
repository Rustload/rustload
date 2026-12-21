<script lang="ts">
  import type { Settings } from '$lib/api'
  import Field from '$lib/components/ui/Field.svelte'
  import Panel from '$lib/components/ui/Panel.svelte'
  import Select from '$lib/components/ui/Select.svelte'
  import Toggle from '$lib/components/ui/Toggle.svelte'
  import { LOCALES, i18n, t } from '$lib/i18n/index.svelte'
  import ThemePicker from '$lib/components/settings/ThemePicker.svelte'
  import PasswordPanel from '$lib/components/settings/PasswordPanel.svelte'
  import { appWindow } from '$lib/utils/app'
  import { auth } from '$lib/stores/auth.svelte'
  import { desktop } from '$lib/stores/desktop.svelte'
  import { settings } from '$lib/stores/settings.svelte'

  /** Bumped after each answer so the switch is redrawn from the real state. */

  type General = Settings['general']

  // Language and theme apply (and save) immediately instead of going through the draft.
  function setLanguage(value: General['language']) {
    i18n.set(value)
    settings.patch((s) => (s.general.language = value))
  }
</script>

<Panel title={t('settings.general.theme')}>
  <ThemePicker />
</Panel>

<Panel title={t('settings.general.here')}>
  <Field label={t('settings.general.language')}>
    {#snippet children({ id })}
      <Select
        {id}
        value={i18n.locale}
        options={LOCALES.map((l) => ({ value: l.id, label: l.name }))}
        onchange={setLanguage}
        class="max-w-64"
      />
    {/snippet}
  </Field>
  {@render browserNotifications()}
</Panel>

<PasswordPanel />

{#snippet browserNotifications()}
  <!-- The desktop app shows system notifications itself. -->
  {#if !auth.desktop && !appWindow}
    <Toggle
      bind:checked={() => desktop.enabled, (on) => void (on ? desktop.enable() : desktop.disable())}
      label={t('settings.general.desktop')}
      hint={!desktop.supported
        ? t('settings.general.desktopUnsupported')
        : desktop.permission === 'denied'
          ? t('settings.general.desktopBlocked')
          : t('settings.general.desktopHint')}
      disabled={!desktop.supported || desktop.permission === 'denied'}
    />
  {/if}
{/snippet}
