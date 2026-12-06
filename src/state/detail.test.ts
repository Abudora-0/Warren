import { beforeEach, expect, test, vi } from "vitest";
import type { Changes, Repo } from "../model";
import { useDetail } from "./detail";

/** Reads of the working tree wait here until a test answers them. */
const reads = vi.hoisted(() => [] as ((changes: unknown) => void)[]);

vi.mock("../lib/ipc", () => ({
  api: {
    stage: async () => {},
    getChanges: () => new Promise((resolve) => reads.push(resolve)),
    getHistory: async () => ({ commits: [], hasMore: false }),
    getUndo: async () => null,
  },
  errorKind: () => null,
  errorMessage: String,
}));

const changes = (path: string): Changes => ({
  files: [{ path, oldPath: null, staged: "A", unstaged: null }],
  inProgress: null,
});
const repo = { id: "r" } as Repo;
const settle = () => new Promise((resolve) => setTimeout(resolve));

beforeEach(() => {
  reads.length = 0;
  useDetail.setState({ repoId: "r", changes: null, busy: false });
});

test("shows its own read when the watcher asks again before it is answered", async () => {
  const staging = useDetail.getState().setStaged(["a"], true);
  await settle();
  useDetail.getState().repoChanged(repo);

  reads[0](changes("after"));
  await staging;

  expect(useDetail.getState().busy).toBe(false);
  expect(useDetail.getState().changes).toEqual(changes("after"));
});

test("ignores an older read that answers after a newer one", async () => {
  useDetail.getState().repoChanged(repo);
  useDetail.getState().repoChanged(repo);

  reads[1](changes("newer"));
  await settle();
  reads[0](changes("older"));
  await settle();

  expect(useDetail.getState().changes).toEqual(changes("newer"));
});
