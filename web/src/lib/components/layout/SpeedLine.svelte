<script lang="ts">
  import { system } from '$lib/stores/system.svelte'

  /** The last minute and a half of speed, drawn in the rail's own ink. Decorative: the figure is right under it. */
  const WIDTH = 196
  const HEIGHT = 36

  /** Fewer say nothing yet; from there the line spans the column, then slides. */
  const ENOUGH = 8

  const line = $derived.by(() => {
    const samples = system.samples
    const peak = Math.max(...samples)
    if (samples.length < ENOUGH || peak <= 0) return null
    return samples
      .map((v, i) => {
        const x = (i / (samples.length - 1)) * WIDTH
        const y = HEIGHT - 1 - (v / peak) * (HEIGHT - 3)
        return `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`
      })
      .join('')
  })
</script>

<!-- Its place is kept, and given up on low windows. -->
<svg
  viewBox="0 0 {WIDTH} {HEIGHT}"
  preserveAspectRatio="none"
  class="mb-3.5 block h-9 w-full overflow-visible [@media(max-height:47.5rem)]:hidden"
  aria-hidden="true"
>
  {#if line}
    <path d="{line}L{WIDTH} {HEIGHT}L0 {HEIGHT}Z" fill="currentColor" opacity="0.18" />
    <path d={line} fill="none" stroke="currentColor" stroke-width="1.5" vector-effect="non-scaling-stroke" />
  {/if}
</svg>
