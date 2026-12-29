<script lang="ts">
  const paths = {
    folder: "M3 6.5A1.5 1.5 0 0 1 4.5 5h4l2 2h7A1.5 1.5 0 0 1 19 8.5v8a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 3 16.5z",
    file: "M6 3h6.5L17 7.5V19H6zM12.5 3v4.5H17",
    search: "M10 4.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM14 14l4.5 4.5",
    back: "M13 5l-6 6 6 6",
    chevron: "M8.5 6l5 5-5 5",
    lock: "M6.5 10h9v8h-9zM8.5 10V7.5a2.5 2.5 0 0 1 5 0V10",
    gear: "M4 7h8M16 7h2M4 15h2M10 15h8M14 5v4M8 13v4",
    eye: "M2.5 11S5.5 5.5 11 5.5 19.5 11 19.5 11 16.5 16.5 11 16.5 2.5 11 2.5 11zM11 8.8a2.2 2.2 0 1 1 0 4.4 2.2 2.2 0 0 1 0-4.4z",
    close: "M6 6l10 10M16 6L6 16",
  };
  let { name, size = 20 }: { name: keyof typeof paths; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 22 22" aria-hidden="true"><path d={paths[name]} /></svg>

<style>
  svg { flex: none; }
  path { fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
</style>
