<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { api, toFailure, type CompressRequest, type Opened } from "./lib/api";
  import Icon from "./lib/Icon.svelte";
  import { setLanguage, setSystemLanguage, t } from "./lib/i18n.svelte";
  import JobPanel from "./lib/JobPanel.svelte";
  import Modal from "./lib/Modal.svelte";
  import PasswordForm from "./lib/PasswordForm.svelte";
  import { app, dismiss, runJob, showError, succeeded, watchJob } from "./lib/state.svelte";
  import Titlebar from "./lib/Titlebar.svelte";
  import Browse from "./views/Browse.svelte";
  import Compress from "./views/Compress.svelte";
  import Home from "./views/Home.svelte";
  import Settings from "./views/Settings.svelte";

  type Page =
    | { name: "none" | "home" | "job" }
    | { name: "browse"; archive: Opened }
    | { name: "compress"; inputs: string[] };

  let page = $state.raw<Page>({ name: "none" });
  let settingsOpen = $state(false);
  /** Started from Explorer for one task, so the window closes when it is done. */
  let single = $state(false);
  let hovering = $state(false);
  let opening = $state<string | null>(null);
  let locked = $state<{ path: string; codePage?: number; password: string; wrong: boolean; busy: boolean } | null>(null);
  let panel = $state(false);

  const close = () => getCurrentWindow().close();
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

  // Short jobs never flash a dialog; questions appear at once.
  $effect(() => {
    const j = app.job;
    if (single || !j) return;
    if (j.asked || (j.finished && !succeeded(j) && !j.cancelled)) panel = true;
    else if (j.finished) {
      if (!panel) return;
      const timer = setTimeout(() => (panel = false), succeeded(j) ? 700 : 0);
      return () => clearTimeout(timer);
    }
  });
  let delay: ReturnType<typeof setTimeout>;
  $effect(() => {
    if (single || !app.job?.id) return;
    clearTimeout(delay);
    delay = setTimeout(() => app.job && !app.job.finished && (panel = true), 300);
  });

  async function openArchive(path: string, password?: string, codePage?: number) {
    const timer = setTimeout(() => (opening = path.split("\\").pop()!), 200);
    try {
      const archive = await api.openArchive(path, password, codePage);
      app.settings = (await api.startup()).settings;
      locked = null;
      settingsOpen = false;
      page = { name: "browse", archive };
    } catch (e) {
      const f = toFailure(e);
      if (f.code === "passwordRequired" || f.code === "wrongPassword") {
        locked = { path, codePage, password: "", wrong: f.code === "wrongPassword", busy: false };
      } else {
        locked = null;
        showError(f);
      }
      if (page.name === "none") page = { name: "home" };
    } finally {
      clearTimeout(timer);
      opening = null;
    }
  }

  async function receive(paths: string[], as: "auto" | "files") {
    if (app.job && !app.job.finished) return showError({ code: "busy" });
    const kind = as === "files" ? "files" : await api.classify(paths);
    if (kind === "archive") return openArchive(paths[0]);
    if (kind === "files") {
      settingsOpen = false;
      page = { name: "compress", inputs: paths };
      return;
    }
    const dest = await api.pickFolder(paths[0].slice(0, paths[0].lastIndexOf("\\") + 1));
    if (dest) runJob(() => api.extractFiles(paths, dest));
  }

  async function finishSingle() {
    const s = await watchJob();
    if (!s) return;
    if (succeeded(s)) {
      await api.jobDone();
      // Long enough to see the door shut; the files are already in place.
      await sleep(900);
      close();
    } else if (s.items.every((i) => i.state === "done" || i.state === "cancelled")) close();
  }

  async function startCompress(request: CompressRequest) {
    if (!single) {
      if (await runJob(() => api.compress(request))) page = { name: "home" };
      return;
    }
    const before = page;
    try {
      await api.compress(request);
      app.job = await api.jobStatus();
      page = { name: "job" };
      finishSingle();
    } catch (e) {
      page = before;
      showError(e);
    }
  }

  async function installUpdate() {
    try {
      await api.installUpdate();
    } catch (e) {
      showError(e);
    }
  }

  onMount(() => {
    (async () => {
      const s = await api.startup();
      setSystemLanguage(s.isKorean);
      setLanguage(s.settings.language);
      Object.assign(app, { settings: s.settings, isStore: s.isStore, version: s.version });
      if (s.view === "browse") await openArchive(s.path);
      else if (s.view === "compress") {
        single = true;
        page = { name: "compress", inputs: s.inputs };
      } else if (s.view === "job") {
        single = true;
        app.job = await api.jobStatus();
        page = { name: "job" };
        finishSingle();
      } else page = { name: "home" };
      await tick();
      requestAnimationFrame(() => requestAnimationFrame(() => api.painted()));
    })();

    const off = [
      listen<string>("update-ready", (e) => (app.update = e.payload)),
      getCurrentWebview().onDragDropEvent(({ payload: p }) => {
        if (app.draggingOut || page.name === "job") return;
        hovering = p.type === "enter" || p.type === "over";
        if (p.type === "drop" && p.paths.length) receive(p.paths, "auto");
      }),
    ];
    return () => off.forEach((o) => o.then((f) => f()));
  });
</script>

<svelte:window
  oncontextmenu={(e) => { if (!(e.target instanceof HTMLInputElement)) e.preventDefault(); }}
  onkeydown={(e) => { if (["F5", "F7"].includes(e.key) || (e.ctrlKey && ["r", "p", "g", "j"].includes(e.key))) e.preventDefault(); }}
/>

<Titlebar resizable={!single} onsettings={single || page.name === "none" ? undefined : () => (settingsOpen = !settingsOpen)} />

{#if app.update && !single}
  <div class="update" transition:fly={{ y: -8, duration: 180 }}>
    <span>{t("updateReady", { v: app.update })}</span>
    <button class="btn" onclick={installUpdate}>{t("updateNow")}</button>
  </div>
{/if}

{#key settingsOpen ? "settings" : page.name}
  <div class="page" in:fly={{ y: 6, duration: 180 }}>
    {#if settingsOpen}
      <Settings onback={() => (settingsOpen = false)} />
    {:else if page.name === "home"}
      <Home {hovering} onpaths={receive} />
    {:else if page.name === "browse"}
      {const archive = $derived(page.archive)}
      {#key archive.path}
        <Browse {archive} onback={() => { api.closeArchive(); page = { name: "home" }; }} onencoding={(cp) => openArchive(archive.path, undefined, cp)} />
      {/key}
    {:else if page.name === "compress"}
      <Compress inputs={page.inputs} onback={single ? undefined : () => (page = { name: "home" })} onstart={startCompress} />
    {:else if page.name === "job" && app.job}
      <div class="job"><JobPanel job={app.job} onclose={close} /></div>
    {/if}
  </div>
{/key}

{#if opening}
  <div class="opening" transition:fade={{ duration: 150 }} role="status"><strong>{t("opening")}</strong><span class="ellipsis">{opening}</span></div>
{/if}

{#if locked}
  {const l = $derived(locked)}
  <Modal oncancel={() => (locked = null)}>
    <PasswordForm
      name={l.path.split("\\").pop()!}
      wrong={l.wrong}
      busy={l.busy}
      onsubmit={(password) => { locked = { ...l, wrong: false, busy: true }; openArchive(l.path, password, l.codePage); }}
      oncancel={() => (locked = null)}
    />
  </Modal>
{/if}

{#if panel && app.job && !single}
  <Modal oncancel={() => (app.job?.finished ? (panel = false) : api.jobCancel())}>
    <JobPanel job={app.job} onclose={() => (panel = false)} />
  </Modal>
{/if}

<div class="toasts" aria-live="polite">
  {#each app.toasts as item (item.id)}
    <div class={["toast", item.error && "error"]} role={item.error ? "alert" : undefined} transition:fly={{ y: 12, duration: 180 }}>
      <span>{item.text}</span>
      {#if item.action}<button class="btn" onclick={() => { item.action!.run(); dismiss(item.id); }}>{item.action.label}</button>{/if}
      <button class="x" onclick={() => dismiss(item.id)} aria-label={t("close")}><Icon name="close" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  :global(#app) { display: flex; flex-direction: column; }
  .page { display: flex; flex: 1; flex-direction: column; min-height: 0; }
  .job { display: flex; flex: 1; flex-direction: column; justify-content: center; padding: 0 28px 16px; }
  .update { display: flex; align-items: center; justify-content: space-between; margin: 0 16px 8px; padding: 6px 6px 6px 16px; border-radius: 10px; background: var(--select); font-weight: 550; }
  .opening { position: fixed; inset: 38px 0 0; z-index: 5; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 24px; background: color-mix(in srgb, var(--bg) 88%, transparent); }
  .opening strong { font-size: 18px; }
  .opening span { max-width: 100%; color: var(--muted); }
  .toasts { position: fixed; bottom: 72px; left: 50%; z-index: 10; display: flex; flex-direction: column; align-items: center; gap: 8px; width: max-content; max-width: calc(100vw - 32px); translate: -50% 0; }
  .toast { display: flex; align-items: center; gap: 12px; padding: 6px 8px 6px 16px; border-radius: 10px; background: var(--text); color: var(--bg); box-shadow: var(--shadow); }
  .toast span { padding: 5px 0; }
  .toast .btn { min-height: 30px; padding: 0 12px; border-color: transparent; background: color-mix(in srgb, var(--bg) 18%, transparent); color: inherit; }
  .toast .btn:hover { background: color-mix(in srgb, var(--bg) 30%, transparent); }
  .toast.error { background: light-dark(#8f1d16, #ffb4a8); color: light-dark(#fff, #3a0905); }
  .x { display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: 7px; background: transparent; color: inherit; opacity: 0.7; }
  .x:hover { opacity: 1; }
</style>
