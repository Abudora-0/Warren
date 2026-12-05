import type { Repo } from "../model";

const HOUR = 3600;
const DAY = 24 * HOUR;

export const nowSeconds = () => Math.floor(Date.now() / 1000);

export function relativeTime(at: number, now = nowSeconds()): string {
  const age = now - at;
  if (age < 60) return "just now";
  if (age < HOUR) return `${Math.floor(age / 60)} min ago`;
  if (age < DAY) return `${Math.floor(age / HOUR)} h ago`;
  if (age < 2 * DAY) return "yesterday";
  if (age < 7 * DAY) return `${Math.floor(age / DAY)} days ago`;
  return new Date(at * 1000).toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
  });
}

export function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

export function dirtyCount(repo: Repo): number {
  const { staged, unstaged, untracked, conflicted } = repo.dirty;
  return staged + unstaged + untracked + conflicted;
}

export function repoNote(repo: Repo): string {
  if (repo.status === "failed") return "Release failed";
  const dirty = dirtyCount(repo);
  if (dirty > 0) return `${dirty} uncommitted`;
  if (repo.ahead) return `${repo.ahead} unpushed`;
  if (repo.behind) return `${repo.behind} behind`;
  return repo.status === "localOnly" ? "No remote" : "In sync";
}

export function isActive(repo: Repo, now = nowSeconds()): boolean {
  return dirtyCount(repo) > 0 || (repo.lastCommitAt !== null && now - repo.lastCommitAt < DAY);
}
