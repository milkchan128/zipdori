<script lang="ts">
  /** A box with a roof for a lid. It opens while files hover over the window. */
  let { open }: { open: boolean } = $props();
</script>

<svg viewBox="0 0 260 210" class={[open && "open"]} aria-hidden="true">
  <ellipse cx="130" cy="196" rx="92" ry="7" class="ground" />
  <path d="M62 104h136v-12H62z" class="glow" />
  <g class="file">
    <path d="M112 30h26l14 14v44h-40z" class="paper" />
    <path d="M138 30v14h14" class="fold" />
  </g>
  <path d="M56 100h148v84a12 12 0 0 1-12 12H68a12 12 0 0 1-12-12z" class="wall" />
  <path d="M56 100h148v10H56z" class="shade" />
  <rect x="78" y="124" width="32" height="32" rx="4" class="window" />
  <path d="M94 124v32M78 140h32" class="bar" />
  <path d="M138 196v-46a20 20 0 0 1 40 0v46z" class="door" />
  <circle cx="169" cy="172" r="3" class="knob" />
  <g class="roof">
    <path d="M168 40h18v36h-18z" class="chimney" />
    <path d="M120 27a18 18 0 0 1 20 0l84 56c12 8 6 23-7 23H43c-13 0-19-15-7-23z" class="tiles" />
  </g>
</svg>

<style>
  svg { width: 240px; overflow: visible; }
  .ground { fill: var(--line); opacity: 0.6; }
  .wall { fill: var(--wall); }
  .shade { fill: var(--timber); opacity: 0.12; }
  .window { fill: var(--window-off); transition: fill 0.25s; }
  .bar { stroke: var(--wall); stroke-width: 3; }
  .door { fill: var(--timber); }
  .knob { fill: var(--lamp); }
  .chimney { fill: var(--timber); }
  .tiles { fill: var(--roof); }
  .glow { fill: var(--lamp); opacity: 0; transition: opacity 0.2s; }
  .paper { fill: #fffdf8; stroke: #d9c7a8; stroke-width: 2; }
  .fold { fill: none; stroke: #d9c7a8; stroke-width: 2; }
  .file { opacity: 0; translate: 0 34px; transition: opacity 0.15s, translate 0.25s var(--ease); }
  .roof { transform-origin: 40px 104px; transition: rotate 0.25s var(--ease); }
  .open .roof { rotate: -24deg; }
  .open .glow { opacity: 1; }
  .open .window { fill: var(--lamp); }
  .open .file { opacity: 1; translate: 0 6px; }
</style>
