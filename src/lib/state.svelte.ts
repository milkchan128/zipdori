import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window";
import { api, toFailure, type Failure, type JobStatus, type Settings } from "./api";
import { errorText, t } from "./i18n.svelte";

type Toast = { id: number; text: string; error: boolean; action?: { label: string; run: () => void } };

export const app = $state({
  settings: null as Settings | null,
  isStore: false,
  version: "",
  job: null as JobStatus | null,
  toasts: [] as Toast[],
  update: null as string | null,
  draggingOut: false,
});

export const succeeded = (s: JobStatus) => s.finished && s.items.every((i) => i.state === "done");

let nextToast = 0;
export function toast(text: string, options: Partial<Omit<Toast, "id" | "text">> = {}) {
  const item = { id: ++nextToast, text, error: false, ...options };
  app.toasts = [...app.toasts.filter((x) => x.text !== text).slice(-2), item];
  setTimeout(() => dismiss(item.id), options.error || options.action ? 7000 : 4000);
}
export const dismiss = (id: number) => (app.toasts = app.toasts.filter((x) => x.id !== id));

export function showError(e: unknown) {
  const f: Failure = toFailure(e);
  if (f.code !== "cancelled") toast(errorText(f), { error: true });
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Follows the current job to its end. `after` skips jobs up to that id. */
export async function watchJob(after = 0, stop: () => boolean = () => false): Promise<JobStatus | null> {
  const win = getCurrentWindow();
  let started = false;
  while (!stop()) {
    const s = await api.jobStatus();
    if (s && s.id > after) {
      started = true;
      app.job = s;
      if (s.finished) {
        win.setProgressBar({ status: succeeded(s) || s.cancelled ? ProgressBarStatus.None : ProgressBarStatus.Error, progress: 100 });
        return s;
      }
      win.setProgressBar({ status: ProgressBarStatus.Normal, progress: Math.round(s.percent) });
    }
    await sleep(started ? 60 : 30);
  }
  return null;
}

/** Runs a job inside the main window and reports the result as a toast. */
export async function runJob(start: () => Promise<unknown>, quiet = false): Promise<boolean> {
  const before = app.job?.id ?? 0;
  try {
    await start();
  } catch (e) {
    showError(e);
    return false;
  }
  const s = await watchJob(before);
  if (!s) return false;
  if (!succeeded(s)) return false;
  if (!quiet) {
    api.jobDone();
    toast(t(s.kind === "extract" ? "extracted" : "compressed"), {
      action: { label: t("openFolder"), run: () => api.jobReveal() },
    });
  }
  return true;
}
