import type { CiReport, Repo } from "../model";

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
  const date = new Date(at * 1000);
  const thisYear = date.getFullYear() === new Date(now * 1000).getFullYear();
  return date.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: thisYear ? undefined : "numeric",
  });
}

export function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

export function fileSize(bytes: number): string {
  const units = ["bytes", "KB", "MB", "GB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit++;
  }
  if (unit === 0) return plural(bytes, "byte");
  return `${size < 10 ? size.toFixed(1) : Math.round(size)} ${units[unit]}`;
}

/** The one-line state shown next to every status dot. */
export function repoNote(repo: Repo, ci?: CiReport): string {
  if (repo.problem) return "Can't read";
  if (ci?.state === "failing") return "CI failing";
  if (repo.dirty.files > 0) return `${repo.dirty.files} uncommitted`;
  if (repo.headSha === null) return "No commits yet";
  if (repo.ahead && repo.behind) return `${repo.ahead} unpushed, ${repo.behind} behind`;
  if (repo.ahead) return `${repo.ahead} unpushed`;
  if (repo.behind) return `${repo.behind} behind`;
  if (repo.detached) return "Detached HEAD";
  if (ci?.state === "running") return "CI running";
  if (!repo.remote) return "No remote";
  return repo.ahead === null ? "No upstream" : "In sync";
}

export function isActive(repo: Repo, now = nowSeconds()): boolean {
  return repo.dirty.files > 0 || (repo.lastCommitAt !== null && now - repo.lastCommitAt < DAY);
}
