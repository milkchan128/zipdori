<script lang="ts">
  import { api, type Settings } from "../lib/api";
  import Icon from "../lib/Icon.svelte";
  import { setLanguage, t } from "../lib/i18n.svelte";
  import Segment from "../lib/Segment.svelte";
  import { app } from "../lib/state.svelte";

  let { onback }: { onback: () => void } = $props();
  const s = $derived(app.settings!);

  async function save(patch: Parameters<typeof api.updateSettings>[0]) {
    app.settings = await api.updateSettings(patch);
    if (patch.language) setLanguage(patch.language);
  }
</script>

{#snippet toggle(key: "openFolderAfter" | "keepRecent" | "autoUpdate", note?: string)}
  <label class="line">
    <span>{t(key === "openFolderAfter" ? "openAfter" : key)}{#if note}<small>{note}</small>{/if}</span>
    <input type="checkbox" role="switch" checked={s[key]} onchange={(e) => save({ [key]: e.currentTarget.checked })} />
  </label>
{/snippet}

<main>
  <header>
    <button class="btn quiet icon" onclick={onback} aria-label={t("back")} title={t("back")}><Icon name="back" /></button>
    <h1>{t("settings")}</h1>
  </header>

  <div class="line">
    <span>{t("doubleClick")}</span>
    <Segment
      label={t("doubleClick")}
      bind:value={() => (s.extractOnOpen ? "extract" : "show"), (v) => save({ extractOnOpen: v === "extract" })}
      options={[{ value: "show", label: t("doubleClickShow") }, { value: "extract", label: t("doubleClickExtract") }]}
    />
  </div>
  {@render toggle("openFolderAfter")}
  {@render toggle("keepRecent")}
  {#if !app.isStore}{@render toggle("autoUpdate", t("autoUpdateNote"))}{/if}
  <div class="line">
    <span>{t("defaultApp")}<small>{t("defaultAppNote")}</small></span>
    <button class="btn" onclick={() => api.openLink("defaultApps")}>{t("open")}</button>
  </div>
  <label class="line">
    <span>{t("language")}</span>
    <select class="field" value={s.language} onchange={(e) => save({ language: e.currentTarget.value as Settings["language"] })}>
      <option value="auto">{t("languageAuto")}</option>
      <option value="ko">한국어</option>
      <option value="en">English</option>
    </select>
  </label>

  <footer>
    <p>{t("appName")} {t("version", { v: app.version })}</p>
    <p class="muted">{t("licenses")}</p>
    <div>
      <button class="btn quiet" onclick={() => api.openLink("support")}>{t("support")}</button>
      <button class="btn quiet" onclick={() => api.openLink("issues")}>GitHub Issues</button>
      <button class="btn quiet" onclick={() => api.openLink("source")}>{t("source")}</button>
    </div>
  </footer>
</main>

<style>
  main { flex: 1; width: 100%; max-width: 640px; margin: 0 auto; padding: 4px 24px 24px; overflow-y: auto; }
  header { display: flex; align-items: center; gap: 4px; margin: 0 0 8px -8px; }
  h1 { font-size: 20px; font-weight: 650; }
  .icon { padding: 0 8px; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 24px; min-height: 60px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .line > span { font-weight: 550; }
  small { display: block; color: var(--muted); font-size: 13px; font-weight: 400; }
  [role="switch"] {
    position: relative;
    flex: none;
    width: 42px;
    height: 24px;
    margin: 0;
    border-radius: 12px;
    appearance: none;
    background: var(--window-off);
    transition: background-color 0.2s;
  }
  [role="switch"]::before {
    content: "";
    position: absolute;
    inset: 3px auto 3px 3px;
    width: 18px;
    border-radius: 50%;
    background: var(--surface);
    transition: translate 0.2s var(--ease);
  }
  [role="switch"]:checked { background: var(--accent); }
  [role="switch"]:checked::before { translate: 18px 0; }
  footer { margin-top: 24px; font-size: 13px; }
  footer div { margin: 8px 0 0 -12px; }
  footer .btn { min-height: 32px; padding: 0 12px; }
</style>
