// Hand-written for the mock phase. Will be generated from src-tauri/src/model.rs.

export type RepoStatus = "inSync" | "needsAttention" | "failed" | "localOnly";

export interface DirtyCounts {
  staged: number;
  unstaged: number;
  untracked: number;
  conflicted: number;
}

export interface Remote {
  name: string;
  url: string;
  host: string;
  owner: string;
  repo: string;
}

export interface Repo {
  id: string;
  path: string;
  name: string;
  branch: string | null;
  headSha: string | null;
  detached: boolean;
  dirty: DirtyCounts;
  ahead: number | null;
  behind: number | null;
  remote: Remote | null;
  status: RepoStatus;
  lastCommitAt: number | null;
  scannedAt: number;
}

export interface Commit {
  sha: string;
  short: string;
  subject: string;
  body: string;
  authorName: string;
  authorEmail: string;
  authoredAt: number;
  parents: string[];
  pushed: boolean;
}

export type FileStatus = "M" | "A" | "D" | "R" | "U" | "?";

export interface FileChange {
  path: string;
  oldPath?: string;
  status: FileStatus;
  staged: boolean;
}

export interface DiffLine {
  kind: "add" | "del" | "ctx";
  oldNo: number | null;
  newNo: number | null;
  text: string;
}

export interface Hunk {
  header: string;
  lines: DiffLine[];
}

export type BranchName = "main" | "master";

export interface Settings {
  gitPath: string;
  gitVersion: string;
  defaultBranch: BranchName;
  trailerPatterns: string[];
  liveWatch: boolean;
  startWithWindows: boolean;
  warnBeforeRewrite: boolean;
}
