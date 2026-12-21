<script lang="ts">
  import ArrowRight from '@lucide/svelte/icons/arrow-right'
  import Check from '@lucide/svelte/icons/check'
  import { t } from '$lib/i18n/index.svelte'
  import { router } from '$lib/router.svelte'
  import { accounts, categories } from '$lib/stores/catalog.svelte'

  /** The page before the first download: what to do now, and two things that make it better. */
  const touch = matchMedia('(pointer: coarse)').matches
  const steps = $derived([
    {
      title: t('first.account'),
      body: t('first.accountBody'),
      path: '/settings/accounts',
      done: accounts.list.length > 0,
    },
    { title: t('first.sort'), body: t('first.sortBody'), path: '/settings/folders', done: categories.list.length > 1 },
    { title: t('first.browser'), body: t('first.browserBody'), path: '/settings/connections', done: false },
  ])
</script>

<div class="px-4 pt-8 pb-16 sm:px-7 sm:pt-14">
  <p class="max-w-[17ch] text-[2.25rem] leading-[1.05] font-semibold tracking-[-0.025em] sm:text-[2.75rem]">
    {t('first.title')}
  </p>
  <p class="mt-4 max-w-[52ch] text-lg text-fg-muted">{t(touch ? 'first.bodyTouch' : 'first.body')}</p>
  <h2 class="mt-14 mb-2 text-xl font-semibold heading">{t('first.also')}</h2>
  <ul class="max-w-2xl">
    {#each steps as step (step.path)}
      <li>
        <a
          href={router.href(step.path)}
          class="group -mx-4 flex items-center gap-5 px-4 py-4 hover:bg-panel sm:-mx-7 sm:px-7"
        >
          <span class="min-w-0 flex-1">
            <span class="block text-base font-semibold">{step.title}</span>
            <span class="mt-0.5 block text-fg-muted">{step.body}</span>
          </span>
          {#if step.done}
            <Check size={22} class="shrink-0 text-ok" aria-label={t('first.done')} />
          {:else}
            <ArrowRight
              size={22}
              class="shrink-0 transition-transform duration-150 group-hover:translate-x-1"
              aria-hidden="true"
            />
          {/if}
        </a>
      </li>
    {/each}
  </ul>
</div>
