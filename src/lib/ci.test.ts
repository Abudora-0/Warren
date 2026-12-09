import { expect, test } from "vitest";
import type { CiReport, CiState, Repo } from "../model";
import { commitCi, shownStatus } from "./ci";
import { repoNote } from "./format";

const repo = (patch: Partial<Repo> = {}): Repo =>
  ({
    id: "r",
    status: "inSync",
    problem: null,
    dirty: { files: 0 },
    headSha: "abc",
    ahead: 0,
    behind: 0,
    detached: false,
    remote: { name: "origin", url: "https://github.com/a/b.git", host: "github.com" },
    ...patch,
  }) as Repo;

const report = (state: CiState, patch: Partial<CiReport> = {}): CiReport => ({
  state,
  sha: "tip",
  summary: "",
  failing: [],
  commits: [],
  release: null,
  checkedAt: 0,
  ...patch,
});

test("a failing run turns any repo Failed, with the reason in words", () => {
  expect(shownStatus(repo(), report("failing"))).toBe("failed");
  expect(shownStatus(repo({ status: "needsAttention" }), report("failing"))).toBe("failed");
  expect(repoNote(repo(), report("failing"))).toBe("CI failing");
});

test("a run still going asks for attention only when nothing else already does", () => {
  expect(shownStatus(repo(), report("running"))).toBe("needsAttention");
  expect(repoNote(repo(), report("running"))).toBe("CI running");
  // Local work is the more useful thing to say.
  const dirty = repo({ status: "needsAttention", dirty: { files: 2 } as Repo["dirty"] });
  expect(repoNote(dirty, report("running"))).toBe("2 uncommitted");
});

test("passing, no checks and unavailable leave the repo as it was", () => {
  for (const state of ["passing", "none", "unavailable"] as const) {
    expect(shownStatus(repo(), report(state))).toBe("inSync");
    expect(shownStatus(repo({ status: "needsAttention" }), report(state))).toBe("needsAttention");
  }
  expect(repoNote(repo(), report("passing"))).toBe("In sync");
  expect(shownStatus(repo(), undefined)).toBe("inSync");
});

test("CI never changes a local-only repo or one git cannot read", () => {
  expect(shownStatus(repo({ status: "localOnly" }), report("failing"))).toBe("localOnly");
  expect(shownStatus(repo({ problem: "broken" }), report("failing"))).toBe("inSync");
  expect(repoNote(repo({ problem: "broken" }), report("failing"))).toBe("Can't read");
});

test("badges a commit from the tip's full answer, or from its workflow run", () => {
  const found = report("failing", {
    commits: [
      { sha: "older", state: "passing" },
      { sha: "tip", state: "passing" },
    ],
  });

  expect(commitCi(found, "tip")).toBe("failing");
  expect(commitCi(found, "older")).toBe("passing");
  expect(commitCi(found, "unknown")).toBeNull();
  expect(commitCi(undefined, "tip")).toBeNull();
  expect(commitCi(report("none"), "tip")).toBeNull();
  expect(commitCi(report("unavailable"), "tip")).toBeNull();
});
