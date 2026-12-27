import type { CiReport, Repo } from "../model";
import { plural } from "./format";

export type StepGroup = "todo" | "done" | "local";

export interface NextStep {
  group: StepGroup;
  /** Where the repo stands, in a whole sentence. */
  what: string;
  /** What opening it is for. */
  action: string;
}

const step = (group: StepGroup, what: string, action = "Open"): NextStep => ({ group, what, action });

/** The most pressing thing about a repo, in words for someone new to git. */
export function nextStep(repo: Repo, ci?: CiReport): NextStep {
  const { dirty, ahead, behind, remote } = repo;
  if (repo.problem) return step("todo", "Warren cannot read this folder", "See why");
  if (ci?.state === "failing") return step("todo", "Checks failed on GitHub", "See what failed");
  if (dirty.files > 0) {
    return step("todo", `${plural(dirty.files, "file")} not committed yet`, "Review and commit");
  }
  if (repo.headSha === null) return step(remote ? "done" : "local", "No commits yet");
  if (ahead && behind) {
    return step("todo", `${ahead} to push and ${behind} to pull`, "Pull, then push");
  }
  if (ahead) return step("todo", `${plural(ahead, "commit")} not pushed yet`, "Push");
  if (behind) return step("todo", `${plural(behind, "new commit")} to get`, "Pull");
  if (!remote) return step("local", "Saved, but only on this PC", "Publish to GitHub");
  if (repo.detached) return step("done", "Not on any branch");
  if (ahead === null) return step("todo", "This branch was never pushed", "Push");
  if (ci?.state === "running") return step("done", "Checks are running");
  return step("done", "Everything is committed and pushed");
}
