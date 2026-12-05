import type { TimelineItem } from "../components/Timeline";
import type { Commit } from "../model";
import { relativeTime } from "./format";

export function commitItems(commits: Commit[], headSha: string | null): TimelineItem[] {
  return commits.map((commit) => ({
    id: commit.sha,
    title: commit.subject,
    meta: `${commit.short} · ${relativeTime(commit.authoredAt)}`,
    kind: headSha && commit.sha.startsWith(headSha) ? "head" : "commit",
  }));
}
