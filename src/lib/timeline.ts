import type { TimelineItem } from "../components/Timeline";
import type { Commit } from "../model";
import { plural, relativeTime } from "./format";

export const UNCOMMITTED = "uncommitted";

export function historyItems(
  commits: Commit[],
  headSha: string | null,
  changedFiles: number,
): TimelineItem[] {
  const items: TimelineItem[] = commits.map((commit) => ({
    id: commit.sha,
    title: commit.subject || "(no message)",
    meta: `${commit.short} · ${relativeTime(commit.authoredAt)}`,
    kind: commit.sha === headSha ? "head" : "commit",
  }));
  if (changedFiles > 0) {
    items.unshift({
      id: UNCOMMITTED,
      title: "Uncommitted changes",
      meta: `${plural(changedFiles, "file")} changed`,
      kind: "uncommitted",
    });
  }
  return items;
}
