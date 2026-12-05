// Types owned by Rust are generated into ./bindings by `pnpm test:rust`.
export type { BranchName } from "./bindings/BranchName";
export type { DirtyCounts } from "./bindings/DirtyCounts";
export type { GitInfo } from "./bindings/GitInfo";
export type { Remote } from "./bindings/Remote";
export type { Repo } from "./bindings/Repo";
export type { RepoStatus } from "./bindings/RepoStatus";
export type { ScanProgress } from "./bindings/ScanProgress";
export type { ScanSummary } from "./bindings/ScanSummary";
export type { Settings } from "./bindings/Settings";

// Hand-written until history and diffs move to Rust.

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
