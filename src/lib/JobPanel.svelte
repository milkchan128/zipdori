<script lang="ts">
  import { api, type JobStatus } from "./api";
  import ConflictForm from "./ConflictForm.svelte";
  import { errorText, t } from "./i18n.svelte";
  import PasswordForm from "./PasswordForm.svelte";
  import ProgressHouse from "./ProgressHouse.svelte";
  import { succeeded } from "./state.svelte";

  let { job, onclose }: { job: JobStatus; onclose: () => void } = $props();

  // Answers take one poll to arrive, so hide the question that was just answered.
  let answered = $state(0);
  const asked = $derived(job.asked && job.asked.id !== answered ? job.asked : null);
  const ok = $derived(succeeded(job));
  const single = $derived(job.items.length === 1 ? job.items[0] : null);
  const title = $derived.by(() => {
    if (!job.finished) return t(job.cancelled ? "cancelling" : job.kind === "extract" ? "extracting" : "compressing");
    if (ok) return t(job.kind === "extract" ? "extracted" : "compressed");
    if (job.items.every((i) => i.state === "done" || i.state === "cancelled")) return t("cancelled");
    return t(job.items.some((i) => i.output) ? "someFailed" : "allFailed");
  });
  const detail = $derived(
    single?.error ? errorText(single.error) : job.finished ? (single?.name ?? "") : job.current.split(/[\\/]/).pop() || t("preparing"),
  );
  const canReveal = $derived(job.finished && job.items.some((i) => i.output));
</script>

{#if asked?.prompt.kind === "password"}
  {#key asked.id}
    <PasswordForm
      name={asked.prompt.archive}
      wrong={asked.prompt.wrong}
      onsubmit={(password) => { api.jobAnswer(asked.id, { kind: "password", password }); answered = asked.id; }}
      oncancel={() => api.jobCancel()}
    />
  {/key}
{:else if asked?.prompt.kind === "conflict"}
  {#key asked.id}
    <ConflictForm
      prompt={asked.prompt}
      onchoose={(choice, all) => { api.jobAnswer(asked.id, { kind: "conflict", choice, all }); answered = asked.id; }}
    />
  {/key}
{:else}
  <section>
    <div class="top">
      <ProgressHouse percent={job.percent} state={ok ? "done" : job.finished ? "stopped" : "running"} />
      <div class="info">
        <h2 aria-live="polite">{title}</h2>
        <p class={["detail", (!!single?.error) && "error"]} title={detail}>{detail}</p>
        {#if single?.error?.files?.length}
          <ul class="files">{#each single.error.files as f}<li class="ellipsis" title={f}>{f}</li>{/each}</ul>
        {/if}
        {#if !job.finished}
          <div class="bar" role="progressbar" aria-valuenow={Math.round(job.percent)} aria-valuemin="0" aria-valuemax="100">
            <span style:scale="{job.percent / 100} 1"></span>
          </div>
          <p class="percent">{Math.floor(job.percent)}%</p>
        {/if}
      </div>
    </div>
    {#if job.items.length > 1}
      <ol>
        {#each job.items as item}
          <li class={item.state}>
            <span class="ellipsis" title={item.name}>{item.name}</span>
            <small title={item.error ? errorText(item.error) : undefined}>
              {item.error ? errorText(item.error) : item.state === "failed" ? t("allFailed") : t(item.state)}
            </small>
          </li>
        {/each}
      </ol>
    {/if}
    <footer>
      {#if !job.finished}
        <button class="btn" disabled={job.cancelled} onclick={() => api.jobCancel()}>{t("cancel")}</button>
      {:else if !ok}
        {#if canReveal}<button class="btn" onclick={() => api.jobReveal()}>{t("openFolder")}</button>{/if}
        <button class="btn primary" onclick={onclose}>{t("close")}</button>
      {/if}
    </footer>
  </section>
{/if}

<style>
  .top { display: flex; align-items: center; gap: 24px; min-height: 140px; }
  .info { flex: 1; min-width: 0; }
  h2 { margin-bottom: 4px; font-size: 18px; font-weight: 650; }
  .detail { overflow: hidden; color: var(--muted); font-size: 13px; text-overflow: ellipsis; white-space: nowrap; }
  .detail.error { color: var(--danger); white-space: normal; }
  .files { max-height: 60px; margin: 6px 0 0; padding: 0; overflow-y: auto; color: var(--muted); font-size: 12px; list-style: none; }
  .bar { height: 8px; margin-top: 16px; overflow: hidden; border-radius: 4px; background: var(--window-off); }
  .bar span { display: block; height: 100%; background: var(--roof); transform-origin: left; transition: scale 0.15s linear; }
  .percent { margin-top: 4px; font-size: 13px; font-variant-numeric: tabular-nums; font-weight: 600; }
  ol { max-height: 118px; margin: 8px 0 0; padding: 0; overflow-y: auto; border-top: 1px solid var(--line); list-style: none; }
  ol li { display: flex; justify-content: space-between; gap: 16px; padding: 4px 4px 4px 0; font-size: 13px; }
  ol small { max-width: 60%; overflow: hidden; color: var(--muted); font-size: 12px; text-overflow: ellipsis; white-space: nowrap; }
  ol .running { font-weight: 600; }
  ol .failed small { color: var(--danger); }
  footer { display: flex; justify-content: flex-end; gap: 8px; min-height: 36px; margin-top: 12px; }
</style>
