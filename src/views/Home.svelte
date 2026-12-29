<script lang="ts">
  import { api } from "../lib/api";
  import DropHouse from "../lib/DropHouse.svelte";
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/state.svelte";

  let { hovering, onpaths }: { hovering: boolean; onpaths: (paths: string[], as: "auto" | "files") => void } = $props();

  let menu = $state(false);
  const fileName = (p: string) => p.split("\\").pop();
  const folder = (p: string) => p.slice(0, p.lastIndexOf("\\"));

  async function pick(kind: "archives" | "files" | "folders") {
    menu = false;
    const paths = kind === "folders" ? await api.pickFolders() : await api.pickFiles(kind === "archives");
    if (paths.length) onpaths(paths, kind === "archives" ? "auto" : "files");
  }
  async function answerDefault(yes: boolean) {
    app.settings = await api.updateSettings({ askedDefaultApp: true });
    if (yes) api.openLink("defaultApps");
  }
</script>

<svelte:window onclick={() => (menu = false)} onkeydown={(e) => e.key === "Escape" && (menu = false)} />

<main>
  {#if app.settings && !app.settings.askedDefaultApp}
    <aside>
      <p>{t("askDefault")}</p>
      <button class="btn quiet" onclick={() => answerDefault(false)}>{t("askDefaultNo")}</button>
      <button class="btn" onclick={() => answerDefault(true)}>{t("askDefaultYes")}</button>
    </aside>
  {/if}

  <section class="drop">
    <DropHouse open={hovering} />
    <h1>{hovering ? t("dropNow") : t("dropHere")}</h1>
    <div class="actions">
      <div class="menu-anchor">
        <button class="btn primary" aria-haspopup="menu" aria-expanded={menu} onclick={(e) => { e.stopPropagation(); menu = !menu; }}>{t("compress")}</button>
        {#if menu}
          <div class="menu" role="menu">
            <button role="menuitem" onclick={() => pick("files")}><Icon name="file" size={18} />{t("chooseFiles")}</button>
            <button role="menuitem" onclick={() => pick("folders")}><Icon name="folder" size={18} />{t("chooseFolders")}</button>
          </div>
        {/if}
      </div>
      <button class="btn" onclick={() => pick("archives")}>{t("extract")}</button>
    </div>
  </section>

  {#if app.settings?.recent.length}
    <section class="recent">
      <header>
        <h2>{t("recent")}</h2>
        <button class="btn quiet" onclick={async () => (app.settings = await api.updateSettings({ clearRecent: true }))}>{t("clearRecent")}</button>
      </header>
      <ul>
        {#each app.settings.recent.slice(0, 4) as path (path)}
          <li>
            <button onclick={() => onpaths([path], "auto")} title={path}>
              <span class="ellipsis">{fileName(path)}</span>
              <small class="ellipsis">{folder(path)}</small>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</main>

<style>
  main { display: flex; flex: 1; flex-direction: column; min-height: 0; padding: 0 24px 20px; overflow-y: auto; }
  aside { display: flex; align-items: center; gap: 8px; padding: 8px 8px 8px 16px; border-radius: 10px; background: var(--select); }
  aside p { flex: 1; font-weight: 550; }
  .drop { display: flex; flex: 1; flex-direction: column; align-items: center; justify-content: center; padding: 16px 0; }
  h1 { margin: 12px 0 20px; font-size: 21px; font-weight: 650; letter-spacing: -0.01em; }
  .actions { display: flex; gap: 8px; }
  .actions .btn { min-width: 120px; min-height: 40px; }
  .menu-anchor { position: relative; }
  .menu {
    position: absolute;
    z-index: 2;
    bottom: calc(100% + 6px);
    left: 0;
    width: max-content;
    min-width: 100%;
    padding: 4px;
    border-radius: 10px;
    background: var(--surface);
    box-shadow: var(--shadow);
    transition: opacity 0.15s, translate 0.15s var(--ease);
  }
  @starting-style { .menu { opacity: 0; translate: 0 6px; } }
  .menu button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 8px 12px; border: 0; border-radius: 7px; background: transparent; }
  .menu button:hover { background: var(--hover); }
  .recent { width: 100%; max-width: 640px; margin: 0 auto; }
  .recent header { display: flex; align-items: center; justify-content: space-between; }
  .recent h2 { color: var(--muted); font-size: 13px; font-weight: 600; }
  .recent header .btn { min-height: 28px; padding: 0 8px; font-size: 12px; }
  ul { margin: 0; padding: 0; list-style: none; }
  li button { display: flex; align-items: baseline; gap: 12px; width: 100%; padding: 6px 8px; border: 0; border-radius: 7px; background: transparent; text-align: left; transition: background-color 0.15s; }
  li button:hover { background: var(--hover); }
  li span { flex: 0 1 auto; max-width: 60%; }
  li small { flex: 1; min-width: 0; color: var(--muted); font-size: 12px; text-align: right; }
</style>
