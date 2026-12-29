<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Status = {
    active: boolean;
    percent: number;
    current: string;
    finished: boolean;
    error: string | null;
  };

  let status = $state<Status | null>(null);

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      status = await invoke<Status>("job_status");
      if (status.active && !status.finished) timer = setTimeout(poll, 80);
    };
    // Report the first frame that is really on screen.
    poll().then(() => requestAnimationFrame(() => requestAnimationFrame(() => invoke("painted"))));
    return () => clearTimeout(timer);
  });
</script>

<main>
  {#if status?.active}
    <h1>{status.error ? "문제가 생겼어요" : status.finished ? "다 풀었어요" : "압축을 푸는 중"}</h1>
    <p>{status.error ?? status.current}</p>
    <progress max="100" value={status.percent}></progress>
    {#if !status.finished}
      <button onclick={() => invoke("cancel_job")}>취소</button>
    {/if}
  {:else}
    <h1>집도리</h1>
  {/if}
</main>

<style>
  main { padding: 24px; }
  h1 { margin: 0 0 8px; font-size: 18px; }
  p {
    margin: 0 0 16px;
    height: 1.5em;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  progress {
    display: block;
    width: 100%;
    height: 8px;
    margin-bottom: 16px;
    border: 0;
    border-radius: 4px;
    overflow: hidden;
    appearance: none;
  }
  progress::-webkit-progress-bar { background: var(--track); }
  progress::-webkit-progress-value { background: var(--accent); }
  button {
    padding: 6px 16px;
    border: 0;
    border-radius: 8px;
    background: var(--track);
    color: inherit;
    font: inherit;
    font-size: 13px;
  }
</style>
