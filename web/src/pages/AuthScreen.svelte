<script lang="ts">
  import { ApiError } from '$lib/api'
  import FallingMark from '$lib/components/layout/FallingMark.svelte'
  import Logo from '$lib/components/layout/Logo.svelte'
  import Alert from '$lib/components/ui/Alert.svelte'
  import Button from '$lib/components/ui/Button.svelte'
  import Checkbox from '$lib/components/ui/Checkbox.svelte'
  import Field from '$lib/components/ui/Field.svelte'
  import TextInput from '$lib/components/ui/TextInput.svelte'
  import { t } from '$lib/i18n/index.svelte'
  import { auth } from '$lib/stores/auth.svelte'
  import { iconPlace } from '$lib/utils/app'
  import { errorMessage } from '$lib/stores/toasts.svelte'
  import { passwordErrors } from '$lib/utils/password'

  let { mode }: { mode: 'setup' | 'login' } = $props()

  let username = $state('')
  let password = $state('')
  let confirm = $state('')
  let code = $state('')
  let remember = $state(true)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let usernameInput: HTMLInputElement | undefined = $state()

  // Signing in takes the password as it is; the rules only apply to a new one.
  const rules = $derived(mode === 'setup' ? passwordErrors(password, confirm) : null)
  /** The server asks for the code of its logs, so nobody else can take a fresh install. */
  const needsCode = $derived(mode === 'setup' && (auth.status?.setup_code_required ?? false))
  const canSubmit = $derived(
    username.trim() !== '' && password !== '' && (rules?.ok ?? true) && (!needsCode || code.trim() !== ''),
  )

  $effect(() => {
    usernameInput?.focus()
  })

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    if (!canSubmit) return
    busy = true
    error = null
    try {
      if (mode === 'setup') await auth.setup(username.trim(), password, needsCode ? code.trim() : undefined)
      else await auth.login(username.trim(), password, remember)
    } catch (err) {
      if (err instanceof ApiError && err.code === 'SETUP_CODE') {
        error = t('auth.setupCodeWrong')
        return
      }
      if (err instanceof ApiError && err.code === 'INVALID_CREDENTIALS') error = t('auth.invalid')
      else if (err instanceof ApiError && err.code === 'ALREADY_SETUP') {
        error = t('auth.alreadySetup')
        await auth.load()
      } else error = errorMessage(err)
      password = ''
    } finally {
      busy = false
    }
  }
</script>

<main class="flex min-h-dvh flex-col lg:flex-row">
  <div class="flex flex-1 items-center justify-center overflow-hidden bg-flow text-on-flow lg:h-dvh">
    <div class="h-[20dvh] pb-6 lg:h-[min(76dvh,48vw)] lg:pb-0"><FallingMark /></div>
  </div>
  <div class="px-6 py-8 lg:w-[clamp(27rem,40vw,38rem)] lg:py-12">
    <div class="mx-auto flex h-full max-w-sm flex-col">
      <Logo size={28} withName />
      <div class="my-auto py-10">
        <h1 class="text-[1.75rem] leading-tight font-semibold tracking-[-0.02em] text-balance">
          {mode === 'setup' ? t('auth.setupTitle') : t('auth.loginTitle')}
        </h1>
        {#if mode === 'setup'}
          <p class="mt-2 text-fg-muted">{t('auth.setupIntro')}</p>
        {:else if auth.desktop}
          <p class="mt-2 text-fg-muted">{t('auth.desktopNote', { place: iconPlace() })}</p>
        {/if}
        <form class="mt-6 space-y-4" onsubmit={submit} novalidate>
          {#if needsCode}
            <Field label={t('auth.setupCode')} hint={t('auth.setupCodeHint')}>
              {#snippet children({ id, describedBy })}
                <TextInput
                  {id}
                  bind:value={code}
                  aria-describedby={describedBy}
                  autocomplete="one-time-code"
                  required
                />
              {/snippet}
            </Field>
          {/if}
          <Field label={t('auth.username')}>
            {#snippet children({ id })}
              <TextInput {id} bind:value={username} bind:input={usernameInput} autocomplete="username" required />
            {/snippet}
          </Field>
          <Field label={t('auth.password')} error={rules?.next}>
            {#snippet children({ id, describedBy, invalid })}
              <TextInput
                {id}
                type="password"
                bind:value={password}
                {invalid}
                aria-describedby={describedBy}
                autocomplete={mode === 'setup' ? 'new-password' : 'current-password'}
                required
              />
            {/snippet}
          </Field>
          {#if mode === 'setup'}
            <Field label={t('auth.passwordConfirm')} error={rules?.confirm}>
              {#snippet children({ id, describedBy, invalid })}
                <TextInput
                  {id}
                  type="password"
                  bind:value={confirm}
                  {invalid}
                  aria-describedby={describedBy}
                  autocomplete="new-password"
                  required
                />
              {/snippet}
            </Field>
          {:else}
            <Checkbox bind:checked={remember} label={t('auth.remember')} />
          {/if}

          {#if error}
            <Alert>{error}</Alert>
          {/if}

          <Button type="submit" variant="primary" class="w-full" loading={busy} disabled={!canSubmit}>
            {mode === 'setup' ? t('auth.setupSubmit') : t('auth.loginSubmit')}
          </Button>
        </form>
      </div>
    </div>
  </div>
</main>
