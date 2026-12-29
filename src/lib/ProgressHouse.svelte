<script lang="ts">
  /** One window lights up for every tenth. When finished the door shuts and smoke rises. */
  let { percent, state }: { percent: number; state: "running" | "done" | "stopped" } = $props();
  const windows = Array.from({ length: 10 }, (_, i) => ({ x: 24 + (i % 5) * 19, y: 58 + Math.floor(i / 5) * 21 }));
</script>

<svg viewBox="0 0 140 140" class={state} aria-hidden="true">
  <g class="smoke">
    <circle cx="103" cy="14" r="5" />
    <circle cx="107" cy="6" r="6.5" />
    <circle cx="103" cy="-4" r="8" />
  </g>
  <path d="M97 18h11v24H97z" class="chimney" />
  <path d="M16 50h108v76a6 6 0 0 1-6 6H22a6 6 0 0 1-6-6z" class="wall" />
  <path d="M64 12a12 12 0 0 1 12 0l55 31c8 5 5 14-3 14H12c-8 0-11-9-3-14z" class="tiles" />
  {#each windows as w, i}
    <rect x={w.x} y={w.y + 6} width="13" height="14" rx="2.5" class={["window", (percent >= (i + 1) * 10 - 0.01) && "lit"]} />
  {/each}
  <path d="M59 132v-17a11 11 0 0 1 22 0v17z" class="inside" />
  <path d="M59 132v-17a11 11 0 0 1 22 0v17z" class="door" />
</svg>

<style>
  svg { width: 132px; flex: none; overflow: visible; }
  .wall { fill: var(--wall); }
  .tiles { fill: var(--roof); }
  .chimney, .door { fill: var(--timber); }
  .inside { fill: var(--lamp); }
  .window { fill: var(--window-off); transition: fill 0.25s; }
  .window.lit { fill: var(--lamp); }
  .stopped .window.lit, .stopped .inside { fill: var(--window-off); }
  .door { transform-origin: 59px 132px; transform: scaleX(0.28); transition: transform 0.3s var(--ease); }
  .done .door, .stopped .door { transform: none; }
  .smoke circle { fill: var(--muted); opacity: 0; }
  .done .smoke circle { animation: rise 0.9s ease-out both; }
  .done .smoke circle:nth-child(2) { animation-delay: 0.12s; }
  .done .smoke circle:nth-child(3) { animation-delay: 0.24s; }
  @keyframes rise {
    from { opacity: 0; transform: translateY(10px); }
    40% { opacity: 0.45; }
    to { opacity: 0; transform: translateY(-10px); }
  }
</style>
