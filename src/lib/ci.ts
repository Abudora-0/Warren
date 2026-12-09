import type { CiReport, CiState, Repo, RepoStatus } from "../model";

export const CI_LABEL: Record<CiState, string> = {
  passing: "Passing",
  failing: "Failing",
  running: "Running",
  none: "No checks",
  unavailable: "Unavailable",
};

/**
 * What the dot and the filters show: CI can only make a repo look worse, never better.
 * A failing run is Failed, and a running one needs a look unless something else already does.
 */
export function shownStatus(repo: Repo, report?: CiReport): RepoStatus {
  if (repo.status === "localOnly" || repo.problem) return repo.status;
  if (report?.state === "failing") return "failed";
  if (report?.state === "running" && repo.status === "inSync") return "needsAttention";
  return repo.status;
}

/** The result to badge a commit with, if GitHub has said anything about it. */
export function commitCi(report: CiReport | undefined, sha: string): CiState | null {
  if (!report) return null;
  // The tip has the full answer, which covers more than workflow runs do.
  if (report.sha === sha) {
    return report.state === "none" || report.state === "unavailable" ? null : report.state;
  }
  return report.commits.find((commit) => commit.sha === sha)?.state ?? null;
}

/** Seconds since the epoch as a clock time, for "try again at". */
export function clock(at: number): string {
  return new Date(at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}
