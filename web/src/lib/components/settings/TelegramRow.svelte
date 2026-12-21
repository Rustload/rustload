<script lang="ts">
  import Send from '@lucide/svelte/icons/send'
  import { api } from '$lib/api'
  import { t } from '$lib/i18n/index.svelte'
  import { settings } from '$lib/stores/settings.svelte'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import TagInput from '../ui/TagInput.svelte'
  import TextInput from '../ui/TextInput.svelte'
  import ConnectionRow from './ConnectionRow.svelte'

  /** A bot that adds the links sent to it. */
  const bot = $derived(settings.draft!.telegram_bot)

  let testing = $state(false)
  let result = $state<{ ok: boolean; text: string } | null>(null)

  async function test() {
    testing = true
    result = null
    try {
      const { username } = await api.tools.testTelegram(bot.token.trim())
      result = { ok: true, text: t('settings.telegram.testOk', { name: `@${username}` }) }
    } catch (err) {
      result = { ok: false, text: errorMessage(err) }
    } finally {
      testing = false
    }
  }
</script>

<ConnectionRow
  title={t('settings.telegram.title')}
  description={t('settings.telegram.intro')}
  bind:enabled={bot.enabled}
>
  <ol class="list-decimal space-y-1 pl-5 text-small text-fg-muted">
    <li>{t('settings.telegram.step1')}</li>
    <li>{t('settings.telegram.step2')}</li>
    <li>{t('settings.telegram.step3')}</li>
  </ol>
  <Field label={t('settings.telegram.token')}>
    {#snippet children({ id })}
      <div class="flex gap-2">
        <TextInput
          {id}
          type="password"
          bind:value={bot.token}
          mono
          autocomplete="off"
          spellcheck={false}
          placeholder="123456789:AA…"
          class="flex-1"
        />
        <Button icon={Send} loading={testing} disabled={!bot.token.trim()} onclick={test}>
          {t('settings.telegram.test')}
        </Button>
      </div>
    {/snippet}
  </Field>
  {#if result}
    <p role="status" class="text-small {result.ok ? 'text-ok' : 'text-bad'}">{result.text}</p>
  {/if}
  <Field label={t('settings.telegram.chats')} hint={t('settings.telegram.chatsHint')}>
    {#snippet children({ id, describedBy })}
      <TagInput {id} {describedBy} bind:values={bot.allowed_chats} placeholder="123456789" />
    {/snippet}
  </Field>
  <p class="text-small text-fg-muted">{t('settings.telegram.commands')}</p>
</ConnectionRow>
