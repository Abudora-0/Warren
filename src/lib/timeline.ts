import type { TimelineItem } from "../components/Timeline";
import type { CiReport, Commit } from "../model";
import { commitCi } from "./ci";
import { plural, relativeTime } from "./format";

export const UNCOMMITTED = "uncommitted";

export function historyItems(
  commits: Commit[],
  headSha: string | null,
  changedFiles: number,
  report?: CiReport,
): TimelineItem[] {
  const items: TimelineItem[] = commits.map((commit) => ({
    id: commit.sha,
    title: commit.subject || "(no message)",
    meta: `${commit.short} · ${relativeTime(commit.authoredAt)}`,
    kind: commit.sha === headSha ? "head" : "commit",
    ci: commitCi(report, commit.sha),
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
