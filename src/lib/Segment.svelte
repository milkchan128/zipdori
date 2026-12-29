<script lang="ts" generics="T extends string">
  let { value = $bindable(), options, label }: { value: T; options: { value: T; label: string }[]; label: string } = $props();
  const index = $derived(options.findIndex((o) => o.value === value));
</script>

<div role="radiogroup" aria-label={label} style:--n={options.length} style:--i={index}>
  <span class="thumb"></span>
  {#each options as o}
    <label class={[(o.value === value) && "on"]}><input type="radio" bind:group={value} value={o.value} />{o.label}</label>
  {/each}
</div>

<style>
  div { position: relative; display: grid; grid-template-columns: repeat(var(--n), 1fr); padding: 3px; border-radius: 9px; background: var(--hover); }
  .thumb {
    position: absolute;
    inset: 3px auto 3px 3px;
    width: calc((100% - 6px) / var(--n));
    border-radius: 7px;
    background: var(--surface);
    box-shadow: 0 1px 3px rgb(60 35 10 / 0.18);
    translate: calc(100% * var(--i)) 0;
    transition: translate 0.2s var(--ease);
  }
  label { position: relative; padding: 5px 12px; border-radius: 7px; color: var(--muted); font-weight: 550; text-align: center; transition: color 0.15s; }
  label.on { color: var(--text); }
  label:has(:focus-visible) { outline: 2px solid var(--accent); }
  input { position: absolute; opacity: 0; pointer-events: none; }
</style>
