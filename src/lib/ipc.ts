import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  Account,
  Backup,
  CiAnswer,
  ResolvedAccount,
  Changes,
  CommitDetails,
  Diff,
  DiffSpec,
  FetchAll,
  GitInfo,
  History,
  Identity,
  InitCheck,
  InitOptions,
  InitPlan,
  InitReport,
  MessageCheck,
  PublishPlan,
  PublishReport,
  PublishRequest,
  PushRewritten,
  Repo,
  RewritePlan,
  RewriteRequest,
  Rewritten,
  ScanProgress,
  ScanSummary,
  Settings,
  UpdateInfo,
  SignIn,
} from "../model";

export const api = {
  listRepos: () => invoke<Repo[]>("list_repos"),
  listRoots: () => invoke<string[]>("list_roots"),
  suggestRoots: () => invoke<string[]>("suggest_roots"),
  addRoot: (path: string) => invoke<string[]>("add_root", { path }),
  removeRoot: (path: string) => invoke<string[]>("remove_root", { path }),
  scanRoots: () => invoke<ScanSummary>("scan_roots"),
  refreshRepo: (id: string) => invoke<Repo | null>("refresh_repo", { id }),
  watchRepo: (id: string | null) => invoke<void>("watch_repo", { id }),
  getHistory: (id: string, skip: number, limit: number) =>
    invoke<History>("get_history", { id, skip, limit }),
  getCommit: (id: string, sha: string) => invoke<CommitDetails>("get_commit", { id, sha }),
  getDiff: (id: string, spec: DiffSpec, full: boolean) =>
    invoke<Diff>("get_diff", { id, spec, full }),
  getChanges: (id: string) => invoke<Changes>("get_changes", { id }),
  stage: (id: string, paths: string[]) => invoke<void>("stage", { id, paths }),
  unstage: (id: string, paths: string[]) => invoke<void>("unstage", { id, paths }),
  commit: (id: string, subject: string, body: string, stageAll: boolean) =>
    invoke<string>("commit", { id, subject, body, stageAll }),
  getIdentity: (id: string) => invoke<Identity>("get_identity", { id }),
  setIdentity: (id: string, name: string, email: string, global: boolean) =>
    invoke<void>("set_identity", { id, name, email, global }),
  previewRewrite: (id: string, sha: string) =>
    invoke<RewritePlan>("preview_rewrite", { id, sha }),
  checkMessage: (message: string) => invoke<MessageCheck>("check_message", { message }),
  rewriteMessage: (id: string, request: RewriteRequest) =>
    invoke<Rewritten>("rewrite_message", { id, request }),
  getUndo: (id: string) => invoke<Backup | null>("get_undo", { id }),
  undoRewrite: (id: string, backup: string) => invoke<void>("undo_rewrite", { id, backup }),
  pushRewritten: (id: string, request: PushRewritten) =>
    invoke<void>("push_rewritten", { id, request }),
  initCheck: (path: string) => invoke<InitCheck>("init_check", { path }),
  previewInit: (path: string, options: InitOptions) =>
    invoke<InitPlan>("preview_init", { path, options }),
  initRepo: (path: string, options: InitOptions) =>
    invoke<InitReport>("init_repo", { path, options }),
  removeGit: (path: string) => invoke<void>("remove_git", { path }),
  openFolder: (path: string) => invoke<Repo>("open_folder", { path }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  detectGit: () => invoke<GitInfo>("detect_git"),
  openGitDownload: () => invoke<void>("open_git_download"),
  listAccounts: () => invoke<Account[]>("list_accounts"),
  githubSignInStart: () => invoke<SignIn>("github_sign_in_start"),
  githubSignInCancel: () => invoke<void>("github_sign_in_cancel"),
  githubOpenSignInPage: () => invoke<void>("github_open_sign_in_page"),
  githubSignOut: (id: string) => invoke<Account[]>("github_sign_out", { id }),
  fetchRepo: (id: string) => invoke<void>("fetch_repo", { id }),
  pullRepo: (id: string) => invoke<void>("pull_repo", { id }),
  pushRepo: (id: string) => invoke<void>("push_repo", { id }),
  /** Without an id, stops "Fetch all". */
  cancelSync: (id: string | null) => invoke<void>("cancel_sync", { id }),
  fetchAll: () => invoke<FetchAll>("fetch_all"),
  listRepoAccounts: () => invoke<Record<string, string>>("list_repo_accounts"),
  setRepoAccount: (id: string, account: string | null) =>
    invoke<void>("set_repo_account", { id, account }),
  previewPublish: (id: string, request: PublishRequest) =>
    invoke<PublishPlan>("preview_publish", { id, request }),
  listOrgs: (account: string) => invoke<string[]>("list_orgs", { account }),
  resolveAccounts: () => invoke<Record<string, ResolvedAccount>>("resolve_accounts"),
  listSshAliases: () => invoke<Record<string, string>>("list_ssh_aliases"),
  setSshAlias: (alias: string, account: string | null) =>
    invoke<Record<string, string>>("set_ssh_alias", { alias, account }),
  refreshCi: (id: string) => invoke<CiAnswer>("refresh_ci", { id }),
  ciLog: (id: string, job: string) => invoke<string>("ci_log", { id, job }),
  ciRerun: (id: string, run: string) => invoke<void>("ci_rerun", { id, run }),
  notifyCiFailure: (id: string) => invoke<void>("notify_ci_failure", { id }),
  checkUpdate: (asked: boolean) => invoke<UpdateInfo | null>("check_update", { asked }),
  installUpdate: () => invoke<void>("install_update"),
  openCiPage: (id: string, page: "actions" | "releases") =>
    invoke<void>("open_ci_page", { id, page }),
  publishRepo: (id: string, request: PublishRequest) =>
    invoke<PublishReport>("publish_repo", { id, request }),
};

export const onScanRepo = (handler: (repo: Repo) => void) =>
  listen<Repo>("scan:repo", (event) => handler(event.payload));

export const onScanProgress = (handler: (progress: ScanProgress) => void) =>
  listen<ScanProgress>("scan:progress", (event) => handler(event.payload));

export const onRepoUpdated = (handler: (repo: Repo) => void) =>
  listen<Repo>("repo:updated", (event) => handler(event.payload));

export const onRepoRemoved = (handler: (id: string) => void) =>
  listen<string>("repo:removed", (event) => handler(event.payload));

export const onSignedIn = (handler: (account: Account) => void) =>
  listen<Account>("github:signed-in", (event) => handler(event.payload));

export const onSignInFailed = (handler: (message: string) => void) =>
  listen<string>("github:sign-in-failed", (event) => handler(event.payload));

export const pickFolder = (title = "Choose a folder to watch") =>
  open({ directory: true, title });

export const pickGitExecutable = () =>
  open({ title: "Find git.exe", filters: [{ name: "Git", extensions: ["exe"] }] });

/** Rust errors arrive as `{ kind, message }`. */
export function errorMessage(error: unknown): string {
  if (typeof error === "object" && error && "message" in error) return String(error.message);
  return String(error);
}

export function errorKind(error: unknown): string {
  if (typeof error === "object" && error && "kind" in error) return String(error.kind);
  return "";
}
