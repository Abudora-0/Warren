// Static data for the scaffold phase. Delete once the git layer is wired up.
import { nowSeconds } from "../lib/format";
import type { Commit, FileChange, Hunk, Repo, RepoStatus } from "../model";

const now = nowSeconds();
const hours = (n: number) => now - n * 3600;
const days = (n: number) => now - n * 86400;
const date = (month: number, day: number) => Date.UTC(2026, month - 1, day, 12) / 1000;

export const SELF_OWNER = "your-handle";

interface Seed {
  name: string;
  root: string;
  owner: string | null;
  dirty?: number;
  ahead?: number;
  status?: RepoStatus;
  lastCommitAt?: number;
}

function repo(seed: Seed): Repo {
  const { name, root, owner, dirty = 0, ahead = 0 } = seed;
  const status =
    seed.status ?? (dirty || ahead ? "needsAttention" : owner ? "inSync" : "localOnly");

  return {
    id: name,
    name,
    path: `${root}\\${name}`,
    branch: "main",
    headSha: "a41f9c2",
    detached: false,
    dirty: { staged: 0, unstaged: dirty, untracked: 0, conflicted: 0 },
    ahead: owner ? ahead : null,
    behind: owner ? 0 : null,
    remote: owner
      ? {
          name: "origin",
          url: `https://github.com/${owner}/${name}.git`,
          host: "github.com",
          owner,
          repo: name,
        }
      : null,
    status,
    lastCommitAt: seed.lastCommitAt ?? days(9),
    scannedAt: now,
  };
}

const PROJECTS = "D:\\Projects";
const UNI = "D:\\University";
const SOURCE = "C:\\Users\\you\\source";

export const repos: Repo[] = [
  repo({ name: "ledger-app", root: PROJECTS, owner: SELF_OWNER, dirty: 3, lastCommitAt: hours(2) }),
  repo({ name: "portfolio", root: PROJECTS, owner: SELF_OWNER }),
  repo({ name: "thesis", root: UNI, owner: SELF_OWNER, ahead: 2, lastCommitAt: hours(5) }),
  repo({ name: "chatbot-demo", root: PROJECTS, owner: SELF_OWNER, status: "failed" }),
  repo({ name: "dotfiles", root: SOURCE, owner: SELF_OWNER }),
  repo({ name: "recipe-api", root: PROJECTS, owner: SELF_OWNER }),
  repo({ name: "game-jam", root: PROJECTS, owner: SELF_OWNER }),
  repo({ name: "notes-cli", root: PROJECTS, owner: SELF_OWNER, dirty: 1 }),
  repo({ name: "forum-module", root: UNI, owner: "study-group", lastCommitAt: hours(8) }),
  repo({ name: "ui-kit", root: UNI, owner: "study-group", dirty: 5 }),
  repo({ name: "docs-site", root: UNI, owner: "study-group" }),
  repo({ name: "api-gateway", root: PROJECTS, owner: "study-group" }),
  repo({ name: "scratchpad", root: PROJECTS, owner: null }),
  repo({ name: "experiments", root: PROJECTS, owner: null }),
];

function commit(
  short: string,
  subject: string,
  authoredAt: number,
  body = "",
  pushed = true,
): Commit {
  return {
    sha: short.padEnd(40, "0"),
    short,
    subject,
    body,
    authorName: "You",
    authorEmail: "you@example.com",
    authoredAt,
    parents: [],
    pushed,
  };
}

export const commits: Commit[] = [
  commit(
    "a41f9c2",
    "Add repo scanner worker",
    hours(2),
    "Walks the chosen folders and caches repo metadata.\n\nGenerated with an AI coding tool\nCo-Authored-By: AI assistant",
    false,
  ),
  commit("7be03d1", "Wire up file watcher", days(1)),
  commit("c92e5a8", "Fix path handling on Windows", days(3)),
  commit("5d1c7e0", "Set up Tauri shell", date(11, 24)),
  commit("0d6f1b4", "Initial commit", date(11, 20)),
];

export const changedFiles: FileChange[] = [
  { path: "src/scan.rs", status: "M", staged: false },
  { path: "src/watch.rs", status: "A", staged: false },
  { path: "README.md", status: "M", staged: false },
  { path: "src/store.rs", status: "M", staged: false },
  { path: "Cargo.toml", status: "M", staged: false },
];

export const commitFiles = changedFiles.slice(0, 3);

const ctx = (no: number, text: string) => ({ kind: "ctx" as const, oldNo: no, newNo: no, text });
const add = (no: number, text: string) => ({ kind: "add" as const, oldNo: null, newNo: no, text });
const del = (no: number, text: string) => ({ kind: "del" as const, oldNo: no, newNo: null, text });

export const diffs: Record<string, Hunk[]> = {
  "src/scan.rs": [
    {
      header: "@@ -12,3 +12,6 @@",
      lines: [
        ctx(12, "pub fn scan(root: &Path) -> Vec<Repo> {"),
        del(13, "    let mut repos = vec![];"),
        add(13, "    let mut repos = Vec::new();"),
        add(14, "    for entry in walk(root).skip_dirs(IGNORED) {"),
        add(15, '        if entry.join(".git").exists() {'),
        add(16, "            repos.push(Repo::open(entry));"),
        ctx(17, "}"),
      ],
    },
  ],
  "src/watch.rs": [
    {
      header: "@@ -0,0 +1,3 @@",
      lines: [
        add(1, "pub fn watch(repo: &Repo) -> Result<Watcher> {"),
        add(2, "    Watcher::new(&repo.path)"),
        add(3, "}"),
      ],
    },
  ],
  "README.md": [
    {
      header: "@@ -1,2 +1,3 @@",
      lines: [
        ctx(1, "# ledger-app"),
        del(2, "A ledger."),
        add(2, "A small ledger that stays on your PC."),
      ],
    },
  ],
};

export const suggestedRoots = [PROJECTS, UNI, SOURCE];

export const folderChecks = [
  { title: "Not a git repo yet", note: "Safe to initialise.", warn: false },
  { title: "Not inside another repo", note: "No parent .git folder found.", warn: false },
  { title: "38 files, 2.1 MB", note: "Small enough for a first commit.", warn: false },
  {
    title: "node_modules found (412 MB)",
    note: "Warren will exclude it with a .gitignore.",
    warn: true,
  },
];

export const initTarget = {
  name: "recipe-api",
  path: `${PROJECTS}\\recipe-api`,
  firstCommit: "e19a4c7",
};
