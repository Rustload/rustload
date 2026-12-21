<script lang="ts">
  /**
   * The arrow of the logo, its three lanes coming from above the screen. Each one fills on its own,
   * as the rows of the list do, until the arrow is whole; then it starts again.
   */
  const ARROW = 'M9 -60H12.2L14.6 24L14.4 -60H17.6L17.4 24L19.8 -60H23V15H30L16 30L2 15H9Z'
  const LANES = [
    { x: 2, width: 12.6, delay: -4.2 },
    { x: 14.5, width: 3, delay: -5 },
    { x: 17.4, width: 12.6, delay: -3.5 },
  ]
  const id = $props.id()
</script>

<svg viewBox="2 0 28 30" class="h-full overflow-visible" aria-hidden="true">
  <clipPath {id}><path d={ARROW} /></clipPath>
  <path d={ARROW} class="fill-black/14" />
  <g clip-path="url(#{id})" fill="currentColor">
    {#each LANES as { x, width, delay } (x)}
      <rect {x} {width} y="-72" height="60" style:animation-delay="{delay}s" />
    {/each}
  </g>
</svg>

<style>
  rect {
    animation: fall 14s linear infinite;
  }
  @keyframes fall {
    to {
      transform: translateY(102px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    rect {
      animation: none;
      transform: translateY(48px);
    }
  }
</style>
