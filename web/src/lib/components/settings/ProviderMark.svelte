<script lang="ts">
  let { name }: { name: string } = $props()

  // "AllDebrid" → "AD", "Real-Debrid" → "RD", "TorBox" → "TB", "put.io" → "PU".
  const capitals = $derived(name.match(/[A-Z0-9]/g) ?? [])
  const initials = $derived((capitals.length > 1 ? capitals.join('') : name).slice(0, 2).toUpperCase())
</script>

<span
  aria-hidden="true"
  class="grid size-9 shrink-0 place-items-center rounded-control border border-line bg-sunken text-xs font-semibold heading text-fg-muted"
>
  {initials}
</span>
