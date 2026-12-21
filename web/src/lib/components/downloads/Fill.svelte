<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Flow } from '$lib/utils/packages'

  /**
   * A row that is its own progress bar. The content is drawn twice, once on the ground and once on
   * the fill, and the fill is cut where the download stands: the text turns white as it passes.
   */
  type Props = Flow & {
    label: string
    content: Snippet<[boolean]>
  }
  let { kind, ratio, label, content }: Props = $props()

  const pct = $derived(ratio === null ? 0 : Math.round(Math.min(1, Math.max(0, ratio)) * 1000) / 10)
  const looks: Record<Flow['kind'], string> = {
    arriving: 'bg-flow text-on-flow',
    remote: 'hatched text-fg',
    working: 'bg-work text-fg',
  }
</script>

<div class="relative overflow-hidden bg-sunken">
  {@render content(false)}
  <div
    class="fill pointer-events-none absolute inset-0 {looks[kind]}"
    style:clip-path="inset(0 {100 - pct}% 0 0)"
    aria-hidden="true"
    inert
  >
    {@render content(true)}
  </div>
  <div
    class="sr-only"
    role="progressbar"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={ratio === null ? undefined : pct}
  ></div>
</div>

<style>
  /* Values arrive once a second: a one-second linear glide makes them one steady movement. */
  .fill {
    transition:
      clip-path 1s linear,
      background-color 500ms;
  }
</style>
