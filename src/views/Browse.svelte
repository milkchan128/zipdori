<script lang="ts">
  import { api, toFailure, type Opened, type Row } from "../lib/api";
  import Icon from "../lib/Icon.svelte";
  import { formatDate, formatSize, locale, t } from "../lib/i18n.svelte";
  import Modal from "../lib/Modal.svelte";
  import PasswordForm from "../lib/PasswordForm.svelte";
  import { app, runJob, showError, toast, watchJob } from "../lib/state.svelte";

  let { archive, onback, onencoding }: { archive: Opened; onback: () => void; onencoding: (codePage?: number) => void } = $props();

  const ROW = 38;
  let dir = $state("");
  let query = $state("");
  let rows = $state.raw<Row[]>([]);
  let selected = $state.raw(new Set<string>());
  let anchor = $state(-1);
  let sort = $state<{ key: "name" | "size" | "modified"; up: boolean }>({ key: "name", up: true });
  let scrollTop = $state(0);
  let height = $state(400);
  let list: HTMLDivElement;
  let search: HTMLInputElement;
  let asking = $state<{ wrong: boolean; busy: boolean; then: () => void } | null>(null);
  let running = $state<string | null>(null);

  const crumbs = $derived(dir ? dir.split("/").map((name, i, all) => ({ name, path: all.slice(0, i + 1).join("/") })) : []);
  const sorted = $derived.by(() => {
    const names = new Intl.Collator(locale(), { numeric: true });
    const by = (a: Row, b: Row) =>
      sort.key === "name" ? names.compare(a.name, b.name) : (a[sort.key] ?? 0) - (b[sort.key] ?? 0) || names.compare(a.name, b.name);
    return [...rows].sort((a, b) => Number(b.isDir) - Number(a.isDir) || (sort.up ? by(a, b) : by(b, a)));
  });
  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 5));
  const visible = $derived(sorted.slice(first, first + Math.ceil(height / ROW) + 10));
  const selectedSize = $derived(rows.reduce((n, r) => (selected.has(r.path) ? n + r.size : n), 0));

  let request = 0;
  $effect(() => {
    const [d, q, id] = [dir, query.trim(), ++request];
    archive;
    (q ? api.search(q) : api.listDir(d)).then((r) => {
      if (id !== request) return;
      rows = r;
      selected = new Set();
      anchor = -1;
      list.scrollTop = 0;
    });
  });

  function go(path: string) {
    query = "";
    dir = path;
    list.focus();
  }

  function select(i: number, e: { ctrlKey: boolean; shiftKey: boolean }) {
    const path = sorted[i].path;
    if (e.shiftKey && anchor >= 0) {
      const [a, b] = [Math.min(anchor, i), Math.max(anchor, i)];
      selected = new Set(sorted.slice(a, b + 1).map((r) => r.path));
      return;
    }
    const next = new Set(e.ctrlKey ? selected : []);
    if (e.ctrlKey && next.has(path)) next.delete(path);
    else next.add(path);
    selected = next;
    anchor = i;
  }

  /** Runs `action`, asking for the password first when the archive needs one. */
  async function withPassword(action: () => Promise<unknown>) {
    try {
      await action();
    } catch (e) {
      const f = toFailure(e);
      if (f.code === "passwordRequired") asking = { wrong: false, busy: false, then: () => withPassword(action) };
      else if (f.code !== "confirmExecutable") showError(f);
    }
  }

  async function unlock(password: string) {
    const then = asking!.then;
    asking = { wrong: false, busy: true, then };
    try {
      await api.unlock(password);
      asking = null;
      then();
    } catch (e) {
      if (toFailure(e).code === "wrongPassword") asking = { wrong: true, busy: false, then };
      else {
        asking = null;
        showError(e);
      }
    }
  }

  function open(row: Row, confirmed = false) {
    if (row.isDir) return go(row.path);
    withPassword(async () => {
      const before = app.job?.id ?? 0;
      let ended = false;
      const watching = watchJob(before, () => ended);
      try {
        await api.openInner(row.path, confirmed);
        if (!confirmed) toast(t("openedCopy"));
      } catch (e) {
        if (toFailure(e).code === "confirmExecutable") running = row.path;
        throw e;
      } finally {
        ended = true;
        await watching;
      }
    });
  }

  async function extract(elsewhere: boolean) {
    const paths = selected.size ? [...selected] : null;
    let dest: string | undefined;
    if (elsewhere) {
      const start = archive.path.slice(0, archive.path.lastIndexOf("\\") + 1);
      const picked = await api.pickFolder(start);
      if (!picked) return;
      dest = picked;
    }
    runJob(() => api.extractOpen(paths, dest));
  }

  // Dragging: a press that moves a little becomes an Explorer drag.
  let press: { x: number; y: number; i: number; moved: boolean } | null = null;
  function down(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    press = { x: e.clientX, y: e.clientY, i, moved: false };
    // A press on a selected row may start a drag, so its selection changes on release.
    if (!selected.has(sorted[i].path)) select(i, e);
    else if (e.ctrlKey || e.shiftKey) {
      select(i, e);
      press = null;
    }
  }
  function move(e: PointerEvent) {
    if (!press || !(e.buttons & 1) || Math.hypot(e.clientX - press.x, e.clientY - press.y) < 6) return;
    press = null;
    const paths = [...selected];
    if (!paths.length) return;
    withPassword(async () => {
      const before = app.job?.id ?? 0;
      let ended = false;
      app.draggingOut = true;
      const watching = watchJob(before, () => ended);
      try {
        await api.dragOut(paths);
      } finally {
        ended = true;
        await watching;
        app.draggingOut = false;
      }
    });
  }
  function up(e: PointerEvent) {
    if (press && !e.ctrlKey && !e.shiftKey && selected.size > 1) select(press.i, e);
    press = null;
  }

  function key(e: KeyboardEvent) {
    const last = sorted.length - 1;
    if (e.key === "Backspace" && dir && !query) return go(dir.split("/").slice(0, -1).join("/"));
    if (e.ctrlKey && e.key === "a") {
      e.preventDefault();
      selected = new Set(sorted.map((r) => r.path));
      return;
    }
    if (last < 0) return;
    if (e.key === "Enter" && anchor >= 0) return open(sorted[anchor]);
    const step: Record<string, number> = { ArrowDown: anchor + 1, ArrowUp: anchor - 1, Home: 0, End: last };
    if (!(e.key in step)) return;
    e.preventDefault();
    const i = Math.min(last, Math.max(0, step[e.key]));
    select(i, { ctrlKey: false, shiftKey: false });
    if (i * ROW < list.scrollTop) list.scrollTop = i * ROW;
    else if ((i + 1) * ROW > list.scrollTop + height) list.scrollTop = (i + 1) * ROW - height;
  }
</script>

<svelte:window
  onpointermove={move}
  onpointerup={up}
  onkeydown={(e) => { if (e.ctrlKey && e.key === "f") { e.preventDefault(); search.focus(); } }}
/>

<main>
  <nav>
    <button class="btn quiet icon" onclick={onback} aria-label={t("back")} title={t("back")}><Icon name="back" /></button>
    <div class="crumbs">
      <button class={["ellipsis", !dir && "current"]} onclick={() => go("")} title={archive.path}>{archive.name}</button>
      {#each crumbs as c, i}
        <Icon name="chevron" size={14} />
        <button class={["ellipsis", (i === crumbs.length - 1) && "current"]} onclick={() => go(c.path)}>{c.name}</button>
      {/each}
    </div>
    <label class="search">
      <Icon name="search" size={18} />
      <input bind:this={search} bind:value={query} class="field" placeholder={t("searchFiles")} onkeydown={(e) => e.key === "Escape" && go(dir)} />
    </label>
  </nav>

  <div class="table" role="grid" aria-rowcount={sorted.length}>
    <div class="head" role="row">
      {#each ["name", "size", "modified"] as const as k}
        <button role="columnheader" aria-sort={sort.key === k ? (sort.up ? "ascending" : "descending") : "none"}
          onclick={() => (sort = { key: k, up: sort.key === k ? !sort.up : k === "name" })}>
          {t(k)}{#if sort.key === k}<svg class={[!sort.up && "down"]} viewBox="0 0 8 5"><path d="M1 4l3-3 3 3" /></svg>{/if}
        </button>
      {/each}
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="list" role="rowgroup" tabindex="0" bind:this={list} bind:clientHeight={height} onscroll={() => (scrollTop = list.scrollTop)} onkeydown={key}>
      {#if sorted.length}
        <div style:height="{sorted.length * ROW}px">
          <div style:translate="0 {first * ROW}px">
            {#each visible as row, n (row.path)}
              {const i = $derived(first + n)}
              <div class={["row", selected.has(row.path) && "selected"]} role="row" tabindex="-1" aria-selected={selected.has(row.path)}
                onpointerdown={(e) => down(e, i)} ondblclick={() => open(row)}>
                <span class="name" role="gridcell" title={row.path}>
                  <span class={["glyph", row.isDir && "dir"]}><Icon name={row.isDir ? "folder" : "file"} /></span>
                  <span class="ellipsis">{row.name}</span>
                  {#if query && row.path !== row.name}<small class="ellipsis">{row.path.slice(0, -row.name.length - 1)}</small>{/if}
                  {#if row.encrypted}<span class="lock" title={t("locked")}><Icon name="lock" size={16} /></span>{/if}
                </span>
                <span role="gridcell">{formatSize(row.size)}</span>
                <span role="gridcell">{formatDate(row.modified)}</span>
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <p class="empty">{query ? t("noResults", { q: query }) : t("emptyFolder")}</p>
      {/if}
    </div>
  </div>

  <footer>
    <p class="muted ellipsis">
      {selected.size
        ? t("selectedCount", { n: selected.size.toLocaleString(), size: formatSize(selectedSize) })
        : t("fileCount", { n: archive.files.toLocaleString(), size: formatSize(archive.size) })}
    </p>
    {#if archive.legacyNames}
      <label class="encoding">
        <span class="muted">{t("encoding")}</span>
        <select class="field" value={String(archive.codePage ?? "")} onchange={(e) => onencoding(Number(e.currentTarget.value) || undefined)}>
          <option value="">{t("encodingAuto")}</option>
          <option value="949">{t("korean")}</option>
          <option value="932">{t("japanese")}</option>
          <option value="936">{t("chineseSimplified")}</option>
          <option value="950">{t("chineseTraditional")}</option>
          <option value="65001">UTF-8</option>
        </select>
      </label>
    {/if}
    <button class="btn" onclick={() => extract(true)}>{t("extractElsewhere")}</button>
    <button class="btn primary" onclick={() => extract(false)}>
      {selected.size ? t("extractSelected", { n: selected.size.toLocaleString() }) : t("extractAll")}
    </button>
  </footer>
</main>

{#if asking}
  <Modal oncancel={() => (asking = null)}>
    <PasswordForm name={archive.name} wrong={asking.wrong} busy={asking.busy} onsubmit={unlock} oncancel={() => (asking = null)} />
  </Modal>
{/if}

{#if running}
  {const path = $derived(running)}
  <Modal oncancel={() => (running = null)}>
    <h2>{t("runTitle")}</h2>
    <p class="muted">{t("runBody", { name: path.split("/").pop()! })}</p>
    <div class="buttons">
      <button class="btn" onclick={() => { running = null; open(rows.find((r) => r.path === path)!, true); }}>{t("run")}</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn primary" autofocus onclick={() => (running = null)}>{t("cancel")}</button>
    </div>
  </Modal>
{/if}

<style>
  main { display: flex; flex: 1; flex-direction: column; min-height: 0; }
  nav { display: flex; align-items: center; gap: 4px; padding: 0 16px 8px 8px; }
  .icon { padding: 0 8px; }
  .crumbs { display: flex; flex: 1; align-items: center; min-width: 0; color: var(--muted); }
  .crumbs button { min-width: 24px; padding: 4px 6px; border: 0; border-radius: 6px; background: transparent; transition: background-color 0.15s; }
  .crumbs button:hover { background: var(--hover); }
  .crumbs .current { color: var(--text); font-size: 15px; font-weight: 650; }
  .search { position: relative; flex: 0 0 220px; color: var(--muted); }
  .search :global(svg) { position: absolute; top: 9px; left: 10px; }
  .search .field { padding-left: 34px; color: var(--text); }

  .table { display: flex; flex: 1; flex-direction: column; min-height: 0; }
  .head, .row { display: grid; grid-template-columns: minmax(0, 1fr) 96px 190px; }
  .head { padding: 0 28px 0 16px; border-bottom: 1px solid var(--line); }
  .head button { display: flex; align-items: center; gap: 6px; padding: 6px 8px; border: 0; background: transparent; color: var(--muted); font-size: 12px; font-weight: 600; }
  .head button:hover { color: var(--text); }
  .head svg { width: 8px; fill: none; stroke: currentColor; stroke-width: 1.5; transition: rotate 0.15s; }
  .head .down { rotate: 180deg; }
  .list { flex: 1; padding: 4px 16px; overflow-y: scroll; }
  .list:focus-visible { outline-offset: -2px; }
  .row { align-items: center; height: 38px; border-radius: 7px; }
  .row:hover { background: var(--hover); }
  .row.selected { background: var(--select); }
  .row > span { padding: 0 8px; color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .row > .name { display: flex; align-items: center; gap: 10px; min-width: 0; color: var(--text); font-size: 14px; }
  .glyph { display: flex; color: var(--muted); }
  .glyph.dir { color: var(--roof); }
  .name small { flex: 1; color: var(--muted); font-size: 12px; }
  .lock { display: flex; color: var(--muted); }
  .empty { padding: 64px 0; color: var(--muted); text-align: center; }

  footer { display: flex; align-items: center; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--line); }
  footer p { flex: 1; font-size: 13px; }
  .encoding { display: flex; align-items: center; gap: 8px; font-size: 13px; white-space: nowrap; }
  h2 { margin-bottom: 8px; font-size: 17px; font-weight: 650; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; margin-top: 20px; }
</style>
