<script lang="ts">
  import type { Choice, Prompt } from "./api";
  import { formatDate, formatSize, t } from "./i18n.svelte";

  let { prompt, onchoose }: {
    prompt: Extract<Prompt, { kind: "conflict" }>;
    onchoose: (choice: Choice, all: boolean) => void;
  } = $props();
  let all = $state(false);
  const focus = (el: HTMLElement) => el.focus();
</script>

<div>
  <h2>{t("conflictTitle")}</h2>
  <p class="ellipsis" title={prompt.name}>{prompt.name}</p>
  <dl>
    <dt>{t("conflictOld")}</dt><dd>{formatSize(prompt.oldSize)}</dd><dd>{formatDate(prompt.oldModified)}</dd>
    <dt>{t("conflictNew")}</dt><dd>{formatSize(prompt.newSize)}</dd><dd>{formatDate(prompt.newModified)}</dd>
  </dl>
  <label><input type="checkbox" bind:checked={all} />{t("applyAll")}</label>
  <footer>
    <button class="btn" onclick={() => onchoose("skip", all)}>{t("skip")}</button>
    <button class="btn" onclick={() => onchoose("overwrite", all)}>{t("overwrite")}</button>
    <button class="btn primary" {@attach focus} onclick={() => onchoose("keepBoth", all)}>{t("keepBoth")}</button>
  </footer>
</div>

<style>
  h2 { margin-bottom: 4px; font-size: 17px; font-weight: 650; }
  p { font-weight: 550; }
  dl { display: grid; grid-template-columns: auto auto 1fr; gap: 2px 16px; margin: 12px 0; color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; }
  dt { color: var(--text); }
  dd { margin: 0; }
  label { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  input { width: 16px; height: 16px; margin: 0; accent-color: var(--accent); }
  footer { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>
