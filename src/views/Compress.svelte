<script lang="ts">
  import { untrack } from "svelte";
  import { api, type CompressRequest } from "../lib/api";
  import Icon from "../lib/Icon.svelte";
  import { errorText, t } from "../lib/i18n.svelte";
  import Segment from "../lib/Segment.svelte";

  let { inputs, onback, onstart }: { inputs: string[]; onback?: () => void; onstart: (r: CompressRequest) => void } = $props();

  let name = $state("");
  let dir = $state("");
  let format = $state<CompressRequest["format"]>("zip");
  let level = $state<CompressRequest["level"]>("normal");
  let password = $state("");
  let visible = $state(false);

  api.compressDefaults(untrack(() => inputs)).then((d) => ({ name, dir } = d));

  const firstName = $derived(inputs[0].split("\\").filter(Boolean).pop() ?? "");
  const badPassword = $derived(format === "zip" && /[^ -~]/.test(password));
  const badName = $derived(/[<>:"/\\|?*]/.test(name) || /[. ]$/.test(name));
  const ready = $derived(name.trim() !== "" && dir !== "" && !badPassword && !badName);

  function submit(e: Event) {
    e.preventDefault();
    if (ready) onstart({ inputs, dir, name, format, level, password: password || null });
  }
</script>

<form onsubmit={submit}>
  <header>
    {#if onback}
      <button type="button" class="btn quiet icon" onclick={onback} aria-label={t("back")} title={t("back")}><Icon name="back" /></button>
    {/if}
    <h1 class="ellipsis" title={inputs.join("\n")}>
      {inputs.length === 1 ? t("itemsToCompress", { name: firstName }) : t("itemsToCompressMany", { name: firstName, n: inputs.length - 1 })}
    </h1>
  </header>

  <div class="body">
    <label for="name">{t("fileName")}</label>
    <div class="cell">
      <div class="name"><input id="name" class="field" bind:value={name} aria-invalid={badName} spellcheck="false" /><span>.{format}</span></div>
      {#if badName}<p class="bad" role="alert">{errorText({ code: "badName" })}</p>{/if}
    </div>

    <span>{t("location")}</span>
    <div class="cell location">
      <p class="ellipsis" title={dir}>{dir}</p>
      <button type="button" class="btn" onclick={async () => (dir = (await api.pickFolder(dir)) ?? dir)}>{t("change")}</button>
    </div>

    <span>{t("format")}</span>
    <div class="cell">
      <Segment label={t("format")} bind:value={format} options={[{ value: "zip", label: "ZIP" }, { value: "7z", label: "7Z" }, { value: "tar.gz", label: "TAR.GZ" }]} />
      <p class="note">{t(format === "zip" ? "formatZip" : format === "7z" ? "format7z" : "formatTarGz")}</p>
    </div>

    <span>{t("level")}</span>
    <div class="cell">
      <Segment label={t("level")} bind:value={level} options={[{ value: "fast", label: t("fast") }, { value: "normal", label: t("normal") }, { value: "small", label: t("small") }]} />
    </div>

    <label for="password">{t("password")}</label>
    <div class="cell">
      <div class="password">
        <input id="password" class="field" type={visible ? "text" : "password"} bind:value={password} disabled={format === "tar.gz"} placeholder={t("passwordOptional")} aria-invalid={badPassword} autocomplete="new-password" />
        <button type="button" class="btn quiet icon" disabled={format === "tar.gz"} aria-pressed={visible} aria-label={t("showPassword")} title={t("showPassword")} onclick={() => (visible = !visible)}><Icon name="eye" /></button>
      </div>
      <p class={["note", badPassword && "bad"]} role={badPassword ? "alert" : undefined}>
        {badPassword ? t("zipPasswordAscii") : !password || format === "tar.gz" ? "" : t(format === "zip" ? "zipPasswordNote" : "sevenPasswordNote")}
      </p>
    </div>
  </div>

  <footer><button class="btn primary" disabled={!ready}>{t("compress")}</button></footer>
</form>

<style>
  form { display: flex; flex: 1; flex-direction: column; width: 100%; max-width: 560px; min-height: 0; margin: 0 auto; padding: 4px 24px 24px; }
  header { display: flex; align-items: center; gap: 4px; margin-bottom: 20px; }
  h1 { font-size: 20px; font-weight: 650; letter-spacing: -0.01em; }
  .icon { padding: 0 8px; }
  .body { display: grid; flex: 1; grid-template-columns: 84px minmax(0, 1fr); align-content: start; gap: 18px 12px; overflow-y: auto; }
  .body > label, .body > span { padding-top: 7px; color: var(--muted); font-weight: 550; }
  .name { position: relative; }
  .name .field { padding-right: 70px; }
  .name span { position: absolute; top: 7px; right: 12px; color: var(--muted); }
  .location { display: flex; align-items: center; gap: 8px; }
  .location p { flex: 1; }
  .password { display: flex; gap: 4px; }
  .note { min-height: 20px; margin-top: 6px; color: var(--muted); font-size: 13px; }
  .bad { color: var(--danger); font-size: 13px; }
  footer { display: flex; justify-content: flex-end; }
  footer .btn { min-width: 128px; min-height: 40px; }
</style>
