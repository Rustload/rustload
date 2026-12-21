<script lang="ts">
  import { SPEED_WINDOW, system } from '$lib/stores/system.svelte'

  /** The last minute and a half of speed, drawn in the rail's own ink. Decorative: the figure is right under it. */
  const WIDTH = 196
  const HEIGHT = 36

  const samples = $derived(system.samples)
  const line = $derived.by(() => {
    const peak = Math.max(...samples)
    if (samples.length < 3 || peak <= 0) return null
    // The line grows from the right, like the time it shows.
    const start = SPEED_WINDOW - samples.length
    return samples
      .map((v, i) => {
        const x = ((start + i) / (SPEED_WINDOW - 1)) * WIDTH
        const y = HEIGHT - 1 - (v / peak) * (HEIGHT - 3)
        return `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`
      })
      .join('')
  })
  const left = $derived(((SPEED_WINDOW - samples.length) / (SPEED_WINDOW - 1)) * WIDTH)
</script>

{#if line}
  <svg
    viewBox="0 0 {WIDTH} {HEIGHT}"
    preserveAspectRatio="none"
    class="mb-3.5 block h-9 w-full overflow-visible"
    aria-hidden="true"
  >
    <path d="{line}L{WIDTH} {HEIGHT}L{left} {HEIGHT}Z" fill="currentColor" opacity="0.18" />
    <path d={line} fill="none" stroke="currentColor" stroke-width="1.5" vector-effect="non-scaling-stroke" />
  </svg>
{/if}
