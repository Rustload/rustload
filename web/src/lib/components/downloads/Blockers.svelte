<script lang="ts">
  import { t } from '$lib/i18n/index.svelte'
  import { say } from '$lib/i18n/server.svelte'
  import { router } from '$lib/router.svelte'
  import { accounts } from '$lib/stores/catalog.svelte'
  import { system } from '$lib/stores/system.svelte'

  /** What holds downloads back and only the user can fix: a full disk, an account in error. */
  const broken = $derived(accounts.list.filter((a) => a.enabled && a.last_error))
</script>

{#snippet row(title: string, body: string, action: string, path: string)}
  <li class="flex flex-wrap items-center gap-x-4 gap-y-1 bg-bad-wash px-4 py-3 text-bad sm:px-7">
    <p class="font-semibold">{title}</p>
    <p class="min-w-0 flex-1 basis-60 break-words">{body}</p>
    <a href={router.href(path)} class="font-semibold text-fg underline-offset-4 hover:underline">{action}</a>
  </li>
{/snippet}

{#if system.diskLow || broken.length}
  <ul class="mt-0.5 space-y-0.5">
    {#if system.diskLow}
      {@render row(t('blockers.disk'), t('blockers.diskBody'), t('blockers.diskAction'), '/settings/folders')}
    {/if}
    {#each broken as account (account.id)}
      {@render row(
        t('blockers.account', { name: account.label }),
        say(account.last_error ?? ''),
        t('blockers.accountAction'),
        '/settings/accounts',
      )}
    {/each}
  </ul>
{/if}
