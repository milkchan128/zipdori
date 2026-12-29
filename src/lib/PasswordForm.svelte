<script lang="ts">
  import Icon from "./Icon.svelte";
  import { t } from "./i18n.svelte";

  let { name, wrong, busy = false, onsubmit, oncancel }: {
    name: string;
    wrong: boolean;
    busy?: boolean;
    onsubmit: (password: string) => void;
    oncancel: () => void;
  } = $props();

  let password = $state("");
  let visible = $state(false);
  let input: HTMLInputElement;
  $effect(() => {
    // Runs again after a wrong attempt, so the next try replaces the last one.
    if (wrong || !busy) input.select();
    input.focus();
  });
</script>

<form onsubmit={(e) => { e.preventDefault(); if (password) onsubmit(password); }}>
  <h2>{t("passwordTitle")}</h2>
  <p class="muted">{t("passwordFor", { name })}</p>
  <div class="row">
    <input bind:this={input} bind:value={password} type={visible ? "text" : "password"} class="field" aria-label={t("password")} aria-invalid={wrong} autocomplete="off" />
    <button type="button" class="btn quiet" aria-pressed={visible} aria-label={t("showPassword")} title={t("showPassword")} onclick={() => (visible = !visible)}><Icon name="eye" /></button>
  </div>
  <p class="wrong" role="alert">{wrong ? t("passwordWrong") : ""}</p>
  <footer>
    <button type="button" class="btn" onclick={oncancel}>{t("cancel")}</button>
    <button class="btn primary" disabled={!password || busy}>{t("unlock")}</button>
  </footer>
</form>

<style>
  h2 { margin-bottom: 4px; font-size: 17px; font-weight: 650; }
  p { overflow-wrap: anywhere; }
  .row { display: flex; gap: 4px; margin-top: 16px; }
  .row .btn { padding: 0 8px; }
  .wrong { min-height: 21px; margin-top: 4px; color: var(--danger); font-size: 13px; }
  footer { display: flex; justify-content: flex-end; gap: 8px; margin-top: 12px; }
</style>
