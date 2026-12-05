import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type { GitInfo, Repo, ScanProgress, ScanSummary, Settings } from "../model";

export const api = {
  listRepos: () => invoke<Repo[]>("list_repos"),
  listRoots: () => invoke<string[]>("list_roots"),
  suggestRoots: () => invoke<string[]>("suggest_roots"),
  addRoot: (path: string) => invoke<string[]>("add_root", { path }),
  removeRoot: (path: string) => invoke<string[]>("remove_root", { path }),
  scanRoots: () => invoke<ScanSummary>("scan_roots"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  detectGit: () => invoke<GitInfo>("detect_git"),
  openGitDownload: () => invoke<void>("open_git_download"),
};

export const onScanRepo = (handler: (repo: Repo) => void) =>
  listen<Repo>("scan:repo", (event) => handler(event.payload));

export const onScanProgress = (handler: (progress: ScanProgress) => void) =>
  listen<ScanProgress>("scan:progress", (event) => handler(event.payload));

export const pickFolder = () => open({ directory: true, title: "Choose a folder to watch" });

export const pickGitExecutable = () =>
  open({ title: "Find git.exe", filters: [{ name: "Git", extensions: ["exe"] }] });

/** Rust errors arrive as `{ kind, message }`. */
export function errorMessage(error: unknown): string {
  if (typeof error === "object" && error && "message" in error) return String(error.message);
  return String(error);
}
