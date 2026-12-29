import { invoke } from "@tauri-apps/api/core";

export type Settings = {
  extractOnOpen: boolean;
  openFolderAfter: boolean;
  keepRecent: boolean;
  autoUpdate: boolean;
  language: "auto" | "ko" | "en";
  askedDefaultApp: boolean;
  recent: string[];
};

export type Startup = { settings: Settings; isStore: boolean; isKorean: boolean; version: string } & (
  | { view: "home" | "job" }
  | { view: "browse"; path: string }
  | { view: "compress"; inputs: string[] }
);

export type Failure = { code: string; detail?: string; files?: string[] };

export type Prompt =
  | { kind: "password"; archive: string; wrong: boolean }
  | {
      kind: "conflict";
      name: string;
      folder: string;
      oldSize: number;
      oldModified: number | null;
      newSize: number;
      newModified: number | null;
    };

export type Choice = "overwrite" | "skip" | "keepBoth";
export type Answer = { kind: "password"; password: string } | { kind: "conflict"; choice: Choice; all: boolean };

export type JobItem = {
  name: string;
  state: "waiting" | "running" | "done" | "failed" | "cancelled";
  error: Failure | null;
  output: string | null;
};

export type JobStatus = {
  id: number;
  kind: "extract" | "compress";
  percent: number;
  current: string;
  items: JobItem[];
  finished: boolean;
  cancelled: boolean;
  asked: { id: number; prompt: Prompt } | null;
};

export type Opened = {
  path: string;
  name: string;
  files: number;
  size: number;
  legacyNames: boolean;
  codePage: number | null;
};

export type Row = {
  path: string;
  name: string;
  isDir: boolean;
  size: number;
  modified: number | null;
  encrypted: boolean;
};

export type CompressRequest = {
  inputs: string[];
  dir: string;
  name: string;
  format: "zip" | "7z" | "tar.gz";
  level: "fast" | "normal" | "small";
  password: string | null;
};

type Patch = Partial<Omit<Settings, "recent">> & { clearRecent?: boolean };

export const api = {
  startup: () => invoke<Startup>("startup"),
  painted: () => invoke("painted"),
  jobStatus: () => invoke<JobStatus | null>("job_status"),
  jobCancel: () => invoke("job_cancel"),
  jobAnswer: (id: number, answer: Answer) => invoke("job_answer", { id, answer }),
  jobReveal: () => invoke("job_reveal"),
  jobDone: () => invoke("job_done"),
  openArchive: (path: string, password?: string, codePage?: number) =>
    invoke<Opened>("open_archive", { path, password, codePage }),
  closeArchive: () => invoke("close_archive"),
  listDir: (dir: string) => invoke<Row[]>("list_dir", { dir }),
  search: (text: string) => invoke<Row[]>("search", { text }),
  extractOpen: (paths: string[] | null, dest?: string) => invoke("extract_open", { paths, dest }),
  extractFiles: (files: string[], dest?: string) => invoke("extract_files", { files, dest }),
  unlock: (password: string) => invoke("unlock", { password }),
  openInner: (path: string, confirmed: boolean) => invoke("open_inner", { path, confirmed }),
  dragOut: (paths: string[]) => invoke<boolean>("drag_out", { paths }),
  compressDefaults: (inputs: string[]) => invoke<{ name: string; dir: string }>("compress_defaults", { inputs }),
  compress: (request: CompressRequest) => invoke("compress", { request }),
  classify: (paths: string[]) => invoke<"archive" | "archives" | "files">("classify", { paths }),
  pickFolder: (start?: string) => invoke<string | null>("pick_folder", { start }),
  pickFiles: (archives: boolean) => invoke<string[]>("pick_files", { archives }),
  pickFolders: () => invoke<string[]>("pick_folders"),
  updateSettings: (patch: Patch) => invoke<Settings>("update_settings", { patch }),
  openLink: (kind: "support" | "issues" | "source" | "defaultApps") => invoke("open_link", { kind }),
  installUpdate: () => invoke("install_update"),
};

export function toFailure(e: unknown): Failure {
  return typeof e === "object" && e !== null && "code" in e ? (e as Failure) : { code: "failed", detail: String(e) };
}
