<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./Icon.svelte";
  import { t } from "./i18n.svelte";

  let { resizable, onsettings }: { resizable: boolean; onsettings?: () => void } = $props();
  const win = getCurrentWindow();
</script>

<header data-tauri-drag-region>
  <svg class="logo" viewBox="0 0 24 24" aria-hidden="true">
    <path d="M4.5 11h15v7.5a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" class="wall" />
    <path d="M10.8 3.4a2 2 0 0 1 2.4 0l8.3 6.1c1 .8.5 2.5-.8 2.5H3.3c-1.3 0-1.8-1.7-.8-2.5z" class="roof" />
    <path d="M10 20.5v-4a2 2 0 0 1 4 0v4z" class="door" />
  </svg>
  <span data-tauri-drag-region>{t("appName")}</span>
  <div class="space" data-tauri-drag-region></div>
  {#if onsettings}
    <button class="tool" onclick={onsettings} title={t("settings")} aria-label={t("settings")}><Icon name="gear" size={18} /></button>
  {/if}
  <button tabindex="-1" onclick={() => win.minimize()} aria-label={t("minimize")}>
    <svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg>
  </button>
  {#if resizable}
    <button tabindex="-1" onclick={() => win.toggleMaximize()} aria-label={t("maximize")}>
      <svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" rx="1.5" /></svg>
    </button>
  {/if}
  <button tabindex="-1" class="close" onclick={() => win.close()} aria-label={t("close")}>
    <svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" /></svg>
  </button>
</header>

<style>
  header { display: flex; flex: none; align-items: center; height: 38px; padding-left: 12px; font-size: 13px; font-weight: 600; }
  .logo { width: 18px; height: 18px; margin-right: 7px; pointer-events: none; }
  .wall { fill: light-dark(#efc98c, #f3dfbd); }
  .roof { fill: var(--roof); }
  .door { fill: #5a3d2b; }
  .space { flex: 1; height: 100%; }
  button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 100%;
    border: 0;
    background: transparent;
    transition: background-color 0.15s, color 0.15s;
  }
  button:hover { background: var(--hover); }
  .tool { color: var(--muted); }
  .close:hover { background: #c42b1c; color: #fff; }
  button svg:not([width]) { width: 10px; height: 10px; fill: none; stroke: currentColor; }
</style>
